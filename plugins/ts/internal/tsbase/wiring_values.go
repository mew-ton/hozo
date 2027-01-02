package tsbase

import (
	"math"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// bound は、bind で埋める位置一つと、読んだ値（TS_REQ14 の「bind で埋まる位置」）。
type bound struct {
	path []string
	expr string
}

// placed は、値 a を、型 to の位置に置く式（TS_REQ15）。arm があれば、その選択肢に入れる。at は、a が置かれる位置のパス、
// bounds は、その下で bind が埋める位置。
func (g *body) placed(a ir.Atom, to ir.Type, arm *ir.ArmRef, at []string, bounds []bound) string {
	if arm != nil {
		to = g.armType(arm)
	}
	if unknownInto(g.atomType(a), to) {
		g.e.errorf(codeInternal, g.op.Name, "まだ実装していない: unknown の位置に置く、unknown でない値（%s）", g.op.Name)
	}
	var s string
	if r, ok := a.(ir.RecordAtom); ok {
		s = g.record(&r, to, at, bounds)
	} else {
		s = g.atom(a, to)
	}
	return g.wrap(s, arm)
}

// atom は、値 a の式。to は、当てはめる型（並びの要素と、レコードのフィールドの型を決める）。
func (g *body) atom(a ir.Atom, to ir.Type) string {
	switch x := a.(type) {
	case ir.NameAtom:
		if n, ok := g.names[x.Path[0]]; ok {
			return g.path(n.expr, n.t, x.Path[1:])
		}
		return g.path(tslang.ParamName(x.Path[0]), g.types[x.Path[0]], x.Path[1:])
	case ir.StateAtom:
		if n, ok := g.pinned[x.State]; ok {
			return g.path(n.expr, n.t, x.Path)
		}
		s, _ := ir.As[ir.State](g.e.p.Lookup(x.State))
		return g.path(g.stateValue(x.State), s.Type, x.Path)
	case ir.AmbientAtom:
		a, _ := ir.As[ir.Ambient](g.e.p.Lookup(x.Ambient))
		return g.path(g.e.ambientRef(x.Ambient), a.Type, x.Path)
	case ir.CaughtAtom:
		return g.caughtValue(&x)
	case ir.LiteralAtom:
		return g.literal(x.Literal)
	case ir.NoneAtom:
		return "undefined"
	case ir.RecordAtom:
		return g.record(&x, to, nil, nil)
	case ir.ListAtom:
		var elem ir.Type
		if arr, ok := x.Type.(ir.ArrayType); ok {
			elem = arr.Of
		}
		items := make([]string, len(x.Items))
		for i, it := range x.Items {
			items[i] = g.placed(it.Value, elem, it.Arm, nil, nil)
		}
		return "[" + strings.Join(items, ", ") + "]"
	case ir.CoalesceAtom:
		return g.atom(x.Value, nil) + " ?? " + g.placed(x.Fallback, x.Type, x.Arm, nil, nil)
	}
	g.e.errorf(codeInternal, g.op.Name, "まだ実装していない: 配線の値 %T（%s）", a, g.op.Name)
	return "undefined"
}

// path は、型 t の値 head から、フィールドの並び rest を読む式。省略可能な値の後ろは ?. でつなぐ（その先は、TypeScript が、まとめて飛ばす）。
func (g *body) path(head string, t ir.Type, rest []string) string {
	s := head
	if len(rest) > 0 && !strings.HasPrefix(head, "(") && strings.Contains(head, " as ") {
		s = "(" + head + ")"
	}
	for _, f := range rest {
		sep := "."
		if _, opt := t.(ir.OptionalType); opt {
			sep = "?."
		}
		s += sep + f
		t = g.fieldType(t, f)
	}
	return s
}

// fieldType は、型 t の値のフィールド f の、宣言した型。
func (g *body) fieldType(t ir.Type, f string) ir.Type {
	if ref, ok := strip(t).(ir.RefType); ok {
		if m, ok := ir.As[ir.Model](g.e.p.Lookup(ref.Target)); ok {
			for _, field := range m.Fields {
				if field.Name == f {
					return field.Type
				}
			}
		}
	}
	return nil
}

// atomType は、値 a の型（分からなければ nil）。
func (g *body) atomType(a ir.Atom) ir.Type {
	t := ir.Type(nil)
	var rest []string
	switch x := a.(type) {
	case ir.NameAtom:
		t, rest = g.types[x.Path[0]], x.Path[1:]
	case ir.StateAtom:
		s, _ := ir.As[ir.State](g.e.p.Lookup(x.State))
		t, rest = s.Type, x.Path
	case ir.AmbientAtom:
		amb, _ := ir.As[ir.Ambient](g.e.p.Lookup(x.Ambient))
		t, rest = amb.Type, x.Path
	case ir.ListAtom:
		return x.Type
	case ir.CoalesceAtom:
		return x.Type
	case ir.LiteralAtom:
		return ir.LiteralOf(x.Literal)
	}
	for _, f := range rest {
		t = g.fieldType(t, f)
	}
	return t
}

// unknownInto は、型 from の値を、型 to の位置に置くと、unknown でない値が unknown の位置に入るか（TS_REQ15）。
func unknownInto(from, to ir.Type) bool {
	if from == nil || to == nil {
		return false
	}
	from, to = strip(from), strip(to)
	if c, ok := to.(ir.CoreType); ok && c.Name == ir.CoreUnknown {
		c, isCore := from.(ir.CoreType)
		return !isCore || c.Name != ir.CoreUnknown
	}
	fa, ok1 := from.(ir.ArrayType)
	ta, ok2 := to.(ir.ArrayType)
	return ok1 && ok2 && unknownInto(fa.Of, ta.Of)
}

// strip は、t から、省略可能と、分類の絞り込みを外した型。
func strip(t ir.Type) ir.Type {
	for {
		switch x := t.(type) {
		case ir.OptionalType:
			t = x.Of
		case ir.CaseType:
			t = x.Of
		default:
			return t
		}
	}
}

// record は、レコードリテラル r（nil なら、書いていない引数）を、型 to の位置に置くオブジェクトのリテラル（TS_REQ15）。
func (g *body) record(r *ir.RecordAtom, to ir.Type, at []string, bounds []bound) string {
	ref, _ := strip(to).(ir.RefType)
	m, _ := ir.As[ir.Model](g.e.p.Lookup(ref.Target))
	var fields []string
	for _, f := range m.Fields {
		here := append(append([]string{}, at...), f.Name)
		var written *ir.RecordField
		if r != nil {
			for i := range r.Fields {
				if r.Fields[i].Name == f.Name {
					written = &r.Fields[i]
				}
			}
		}
		value, ok := g.fill(written, f.Type, here, bounds)
		if !ok {
			continue
		}
		if n, bare := writtenName(written); bare && tslang.ParamName(n) == f.Name && value == f.Name {
			fields = append(fields, value)
		} else {
			fields = append(fields, f.Name+": "+value)
		}
	}
	if len(fields) == 0 {
		return "{}"
	}
	return "{ " + strings.Join(fields, ", ") + " }"
}

// fill は、位置 at（型 t）に置く式: bind が位置そのものを埋めるなら読んだ値、書いた値があればそれ、その下を bind が埋めるなら
// その位置だけのリテラル。どれでもなければ、置かない。
func (g *body) fill(written *ir.RecordField, t ir.Type, at []string, bounds []bound) (string, bool) {
	below := false
	for _, b := range bounds {
		if samePath(b.path, at) {
			return b.expr, true
		}
		if len(b.path) > len(at) && samePath(b.path[:len(at)], at) {
			below = true
		}
	}
	switch {
	case written != nil:
		return g.placed(written.Value, t, written.Arm, at, bounds), true
	case below:
		return g.record(nil, t, at, bounds), true
	}
	return "", false
}

// writtenName は、書いた値が、パスのない名前なら、その名前。
func writtenName(f *ir.RecordField) (string, bool) {
	if f == nil {
		return "", false
	}
	n, ok := f.Value.(ir.NameAtom)
	if !ok || len(n.Path) != 1 {
		return "", false
	}
	return n.Path[0], true
}

func samePath(a, b []string) bool {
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

// armType は、arm の選択肢の型。
func (g *body) armType(arm *ir.ArmRef) ir.Type {
	if u, ok := ir.As[ir.Union](g.e.p.Lookup(arm.Union)); ok {
		for _, a := range u.Arms {
			if a.Name == arm.Arm {
				return a.Type
			}
		}
	}
	return nil
}

// wrap は、arm の選択肢に入れた式 s（TS_REQ15 の「union に入れる」）。
func (g *body) wrap(s string, arm *ir.ArmRef) string {
	if arm == nil {
		return s
	}
	u, ok := ir.As[ir.Union](g.e.p.Lookup(arm.Union))
	if !ok || !g.e.boxed(u) {
		return s
	}
	if _, lit := g.armType(arm).(ir.LiteralType); lit {
		return "{ kind: " + tslang.String(arm.Arm) + " }"
	}
	return "{ kind: " + tslang.String(arm.Arm) + ", value: " + s + " }"
}

func (g *body) literal(l ir.Literal) string { return g.e.valueLiteral(l) }

// valueLiteral は、リテラルの値の式（TS_REQ15）。
func (e *emitter) valueLiteral(l ir.Literal) string {
	switch x := l.(type) {
	case ir.FloatLiteral:
		return jsNumber(x.Value)
	case ir.DurationLiteral:
		if e.target == tslang.Browser {
			return "$rt.Temporal.Duration.from({ seconds: " + strconv.FormatInt(x.Value/1e9, 10) + ", nanoseconds: " + strconv.FormatInt(x.Value%1e9, 10) + " })"
		}
		return "new $rt.Duration(" + strconv.FormatInt(x.Value, 10) + "n)"
	}
	return tslang.Literal(l)
}

// jsNumber は、JavaScript の String(v) と同じ字。
func jsNumber(v float64) string {
	if v == 0 {
		return "0"
	}
	if a := math.Abs(v); a >= 1e-7 && a < 1e21 {
		return strconv.FormatFloat(v, 'f', -1, 64)
	}
	s := strconv.FormatFloat(v, 'e', -1, 64)
	mant, exp, _ := strings.Cut(s, "e")
	sign, digits := exp[:1], strings.TrimLeft(exp[1:], "0")
	return mant + "e" + sign + digits
}
