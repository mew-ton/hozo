package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// narrowing は match アーム内での対象置換情報。
type narrowing struct {
	name, state string
	path        []string
	v           value
	// id は対象の使用追跡用キー（リテラル置換時は -1 で追跡しない）。
	id int
}

func (w *wiringBody) narrowed(name, state string, path []string, hint ir.Type) (value, bool) {
	for i := len(w.narrowings) - 1; i >= 0; i-- {
		n := w.narrowings[i]
		if n.name != name || n.state != state || len(path) < len(n.path) || !equalPath(n.path, path[:len(n.path)]) {
			continue
		}
		rest := path[len(n.path):]
		base := n.v
		base.detached = true
		v := w.path(base, rest, isFloat(innermost(hint)))
		if n.id >= 0 && (!v.detached || len(rest) == 0) {
			w.use(n.id)
		}
		v.detached = false
		return v, true
	}
	return value{}, false
}

func equalPath(a, b []string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

// matchSubject は値を対象とする match（および型ベース状態分類 match）の対象 Atom を返す。
func (e *emitter) matchSubject(m *ir.Match) (ir.Atom, bool) {
	switch s := m.Subject.(type) {
	case ir.ValueSubject:
		return s.Atom, true
	case ir.ClassifyOwnedSubject:
		c, ok := ir.As[ir.Classify](e.lookup(m.Classify))
		if !ok || c.DecidedBy != ir.DecidedType {
			return nil, false
		}
		if states, _ := c.SubjectStates(); len(states) == 1 {
			return ir.StateAtom{State: states[0]}, true
		}
	}
	return nil, false
}

func subjectText(a ir.Atom) string {
	switch x := a.(type) {
	case ir.NameAtom:
		return strings.Join(x.Path, ".")
	case ir.StateAtom:
		return strings.Join(append([]string{short(x.State)}, x.Path...), ".")
	case ir.LiteralAtom:
		return ir.LiteralString(x.Literal)
	case ir.NoneAtom:
		return "none"
	case ir.ListAtom:
		return "[…]"
	case ir.CoalesceAtom:
		return "… ?? …"
	}
	return "{…}"
}

func armBodyAtoms(b ir.ArmBody) []ir.Atom {
	var out []ir.Atom
	switch x := b.(type) {
	case ir.CallExpr:
		for _, a := range x.Call.Args {
			out = append(out, a.Value)
		}
	case ir.AtomExpr:
		out = append(out, x.Atom)
	case ir.ThrowBody:
		for _, a := range x.Args {
			out = append(out, a.Value)
		}
	}
	return out
}

func (e *emitter) armNever(a *ir.MatchArm) bool {
	switch b := a.Body.(type) {
	case ir.ThrowBody:
		return true
	case ir.BlockBody:
		return b.Never
	case ir.CallExpr:
		if callee, isOp := b.Call.Callee.(ir.OpCallee); isOp {
			op, ok := ir.As[ir.Op](e.lookup(callee.Op))
			return ok && ir.IsNever(op.Returns)
		}
	}
	return false
}

type pattern struct {
	text     func(bind string) string
	caseName string
	payload  ir.Type
	boxref   bool
}

func fixed(text string) func(string) string { return func(string) string { return text } }

func typedCase(c *ir.Classify, by ir.NarrowBy, accepts func(t ir.Type) bool) string {
	for _, cs := range c.Cases {
		for _, as := range cs.As {
			if as.By == by && accepts(as.Type) {
				return cs.Name
			}
		}
	}
	return ""
}

func elseCase(c *ir.Classify) string {
	if cs := c.ElseCase(); cs != nil {
		return cs.Name
	}
	return ""
}

func orElse(name string, c *ir.Classify) string {
	if name != "" {
		return name
	}
	return elseCase(c)
}

func classifyKind(c *ir.Classify) ir.NarrowBy {
	for _, cs := range c.Cases {
		for _, as := range cs.As {
			switch as.By {
			case ir.NarrowPresence, ir.NarrowVariant, ir.NarrowLiteral:
				return as.By
			}
		}
	}
	return nil
}

// patterns は型ベース分類（および標準分類）の Rust match パターン列と対象式を組み立てる。
func (w *wiringBody) patterns(m *ir.Match, c *ir.Classify, subject value) (head string, pats []pattern, ok bool) {
	t := stripCase(subject.typ)
	optional, isOptional := t.(ir.OptionalType)
	if m.Classify == ir.ClassifyList {
		return subject.receiver() + ".is_empty()", []pattern{{text: fixed("true"), caseName: "Empty"}, {text: fixed("false"), caseName: "HasItems"}}, true
	}
	kind := ir.NarrowBy(ir.NarrowPresence)
	if c != nil {
		kind = classifyKind(c)
	}
	some := func(inner string) string { return "Some(" + inner + ")" }
	absent := func() string {
		if c.Absent != nil {
			return *c.Absent
		}
		return elseCase(c)
	}
	switch kind {
	case ir.NarrowPresence:
		if !isOptional {
			break
		}
		hit, miss := "Some", "None"
		if c != nil {
			hit, miss = typedCase(c, ir.NarrowPresence, func(ir.Type) bool { return true }), absent()
		}
		return subject.subject(), []pattern{
			{text: some, caseName: hit, payload: optional.Of, boxref: subject.boxed},
			{text: fixed("None"), caseName: miss},
		}, true
	case ir.NarrowVariant:
		ref, isRef := t.(ir.RefType)
		u, isUnion := ir.As[ir.Union](w.e.lookup(ref.Target))
		if !isRef || !isUnion {
			break
		}
		path := w.e.typePath(u.Name, w.o.Name)
		for i := range u.Arms {
			arm := &u.Arms[i]
			p := pattern{caseName: orElse(typedCase(c, ir.NarrowVariant, func(t ir.Type) bool { return ir.TypeEqual(t, arm.Type) }), c)}
			variant := path + "::" + rustlang.TypeForm(arm.Name)
			if isLiteralType(arm.Type) {
				p.text = fixed(variant)
			} else {
				p.text = func(bind string) string { return variant + "(" + bind + ")" }
				p.payload, p.boxref = arm.Type, w.e.reaches(arm.Type, u.Name, map[string]bool{})
			}
			pats = append(pats, p)
		}
		return subject.subject(), pats, true
	case ir.NarrowLiteral:
		inner := t
		if isOptional {
			inner = stripCase(optional.Of)
		}
		if core, isCore := inner.(ir.CoreType); !isCore || core.Name != ir.CoreBoolean {
			break
		}
		for _, b := range []bool{true, false} {
			name := orElse(typedCase(c, ir.NarrowLiteral, func(t ir.Type) bool {
				lt, isLiteral := t.(ir.LiteralType)
				return isLiteral && ir.LiteralEqual(lt.Literal, ir.BooleanLiteral{Value: b})
			}), c)
			text := literal(ir.BooleanLiteral{Value: b}, false)
			if isOptional {
				text = some(text)
			}
			pats = append(pats, pattern{text: fixed(text), caseName: name})
		}
		if isOptional {
			pats = append(pats, pattern{text: fixed("None"), caseName: absent()})
		}
		return subject.subject(), pats, true
	}
	w.internal("match（分類 %s）の対象の型 %s を、分けるパターンがない", m.Classify, displayOrVoid(subject.typ))
	return "", nil, false
}
