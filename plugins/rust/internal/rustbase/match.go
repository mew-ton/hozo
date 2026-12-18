package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 配線の match コード生成（RUST_REQ8。受けた例外の match は try.go）。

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

// match は match 分岐の行を生成する（全アーム非復帰時は文として出力。対象状態は呼び出し側で既読前提）。
func (w *wiringBody) match(m *ir.Match, valued bool, to ir.Type, head, tail string) (lines []string, never bool) {
	e := w.e
	if s, caught := m.Subject.(ir.CaughtSubject); caught {
		return w.caughtMatch(m, s.Name, valued, to, head, tail)
	}
	var c *ir.Classify
	if !m.Builtin() {
		found, ok := ir.As[ir.Classify](e.lookup(m.Classify))
		if !ok {
			w.internal("match の分類 %s の宣言がない", m.Classify)
			return nil, false
		}
		c = found
	}
	predicate := c != nil && c.DecidedBy == ir.DecidedPredicate
	atom, hasSubject := e.matchSubject(m)
	_, owned := m.Subject.(ir.ClassifyOwnedSubject)
	if !hasSubject && !(predicate && owned) {
		w.internal("match（分類 %s）の対象がない", m.Classify)
		return nil, false
	}
	if x, isCaught := atom.(ir.CaughtAtom); isCaught {
		// 受けた例外の値（e.code）を対象にした match は前段（WIRE_REQ16 / MATCH_REQ7）で拒否済み
		w.internal("match（分類 %s）の対象が、受けた例外 %s の値", m.Classify, x.Name)
		return nil, false
	}
	if owned {
		lines = append(lines, "// match (by "+m.Classify+")")
	} else {
		lines = append(lines, "// match ("+subjectText(atom)+" by "+m.Classify+")")
	}

	w.where = "match の対象"
	var key *narrowing // 絞り込みが掛かる相手（名前でもパスでもない対象は、なし）
	var outside value  // 仕様に書いた対象の、アームの外での式と型
	var subject value  // Rust の match の対象
	var want ir.Type   // 分類の対象の型（標準の分類と、状態の分類は、なし）
	if c != nil {
		want = c.SubjectType()
	}
	switch a := atom.(type) {
	case ir.NameAtom:
		key = &narrowing{name: a.Path[0], path: a.Path[1:]}
	case ir.StateAtom:
		key = &narrowing{state: a.State, path: a.Path}
	}
	switch {
	case !hasSubject:
	case key != nil:
		mark := w.nextTemp
		outside = w.atom(atom, nil)
		if outside.typ == nil {
			return nil, false
		}
		if outside.through {
			// optional 経由パスは式中の番号より前の番号で先に一時変数へ受ける
			w.nextTemp = mark
			name, _ := w.temp()
			again := w.atom(atom, nil)
			lines = append(lines, "let "+name+": "+w.position(again.typ, again.boxed)+" = "+again.code+";")
			outside = value{code: name, typ: again.typ, place: true, boxed: again.boxed}
		}
		subject = outside
		// 型ベース分類は Box のみの差を無視するが、述語分類は対象型への参照を取るため Box 差も変換対象とする
		differs := want != nil && w.rtype(outside.typ) != w.rtype(want)
		if predicate {
			differs = w.position(outside.typ, outside.boxed) != w.rtype(want)
		}
		if differs {
			name, _ := w.temp()
			lines = append(lines, "let "+name+": "+w.rtype(want)+" = "+w.align(outside, want, false)+";")
			subject = value{code: name, typ: want, place: true}
		}
	default:
		t := want
		if t == nil {
			switch a := atom.(type) {
			case ir.ListAtom:
				t = a.Type
			case ir.CoalesceAtom:
				t = a.Type
			}
		}
		if t == nil {
			w.internal("match（分類 %s）の、名前でもパスでもない対象の型が、決まらない", m.Classify)
			return nil, false
		}
		name, _ := w.temp()
		lines = append(lines, "let "+name+": "+w.rtype(t)+" = "+w.value(atom, t, false, nil)+";")
		subject = value{code: name, typ: t, place: true}
	}
	var subjectHead string
	var pats []pattern
	if predicate {
		var ok bool
		if subjectHead, ok = w.classifyCall(c, subject, hasSubject); !ok {
			return nil, false
		}
		enum := e.typePath(c.Name, w.o.Name)
		for _, cs := range c.Cases {
			pats = append(pats, pattern{text: fixed(enum + "::" + rustlang.TypeForm(cs.Name)), caseName: cs.Name})
		}
	} else {
		var ok bool
		if subjectHead, pats, ok = w.patterns(m, c, subject); !ok {
			return nil, false
		}
	}

	type planned struct {
		arm  *ir.MatchArm
		pats []pattern
	}
	var arms []planned
	var unmatched []pattern
	for i := range m.Arms {
		arms = append(arms, planned{arm: &m.Arms[i]})
	}
	first := map[*ir.MatchArm]int{}
	for i, p := range pats {
		placed := false
		for j := range arms {
			for _, name := range arms[j].arm.Cases {
				if p.caseName != "" && name == p.caseName {
					if len(arms[j].pats) == 0 {
						first[arms[j].arm] = i
					}
					arms[j].pats = append(arms[j].pats, p)
					placed = true
				}
			}
		}
		if p.caseName == "" {
			unmatched = append(unmatched, p)
		} else if !placed {
			w.internal("match（分類 %s）のケース %s を受けるアームがない", m.Classify, p.caseName)
			return nil, false
		}
	}
	for _, a := range arms {
		if len(a.pats) == 0 {
			w.internal("match（分類 %s）のアーム %s が受けるパターンがない", m.Classify, strings.Join(a.arm.Cases, ", "))
			return nil, false
		}
	}
	sort.SliceStable(arms, func(i, j int) bool { return first[arms[i].arm] < first[arms[j].arm] })

	never = true
	for _, a := range arms {
		never = never && e.armNever(a.arm)
	}
	if never {
		valued, head, tail = false, "", ""
	}

	pinned := w.pinned
	if key != nil && key.state != "" {
		w.pinned = map[string]string{}
		for state, name := range pinned {
			w.pinned[state] = name
		}
		if name, read := w.states[key.state]; read {
			w.pinned[key.state] = name
		}
	}
	body := []string{head + "match " + subjectHead + " {"}
	for _, a := range arms {
		id := w.nextID
		w.nextID++
		comment := "// " + strings.Join(a.arm.Cases, ", ")
		var texts []string
		bind := "_"
		kept := len(w.narrowings)
		armPinned := w.pinned
		var prefix []string
		if predicate {
			var ok bool
			if texts, prefix, ok = w.predicateArm(m, a.arm, key, atom, outside, hasSubject); !ok {
				return nil, false
			}
		}
		for _, n := range a.arm.Narrowed {
			if predicate || key == nil || (n.State != nil && *n.State != key.state) {
				continue
			}
			if typeDisplay(n.Type) != typeDisplay(outside.typ) {
				texts = append(texts, subjectText(atom)+" は "+typeDisplay(n.Type))
			}
			if w.rtype(n.Type) == w.rtype(outside.typ) {
				continue // アームの中の対象の型が、外と、Rust で同じ型（Box の有無は、見ない）: 置き換えない
			}
			nw := *key
			if lt, isLiteral := stripCase(n.Type).(ir.LiteralType); isLiteral {
				nw.v, nw.id = value{code: literal(lt.Literal, false), typ: literalType(lt.Literal)}, -1
				w.narrowings = append(w.narrowings, nw)
				continue
			}
			for _, p := range a.pats {
				if p.payload == nil || w.rtype(p.payload) != w.rtype(n.Type) || p.boxref != a.pats[0].boxref {
					w.internal("match（分類 %s）のアーム %s の対象の型 %s を、パターンが束ねない", m.Classify, strings.Join(a.arm.Cases, ", "), typeDisplay(n.Type))
					return nil, false
				}
			}
			// アーム本体が参照する場合のみパターンで変数を束縛する
			if w.known == nil || w.known[id] > 0 {
				bind, _ = w.temp()
			}
			nw.v, nw.id = value{code: bind, typ: n.Type, place: true, boxref: a.pats[0].boxref}, id
			w.narrowings = append(w.narrowings, nw)
		}
		if len(texts) > 0 {
			comment += ": " + strings.Join(texts, "、")
		}
		texts = texts[:0]
		for _, p := range a.pats {
			texts = append(texts, p.text(bind))
		}
		expr, block, isBlock := w.armBody(a.arm, valued, to, prefix)
		w.narrowings = w.narrowings[:kept]
		w.pinned = armPinned
		body = append(body, "    "+comment)
		switch {
		case !isBlock:
			body = append(body, indent([]string{strings.Join(texts, " | ") + " => " + expr + ","}, "    ")...)
		case len(block) == 0:
			body = append(body, "    "+strings.Join(texts, " | ")+" => {}")
		default:
			body = append(body, "    "+strings.Join(texts, " | ")+" => {")
			body = append(body, indent(block, "        ")...)
			body = append(body, "    }")
		}
	}
	w.pinned = pinned
	if len(unmatched) > 0 {
		var texts []string
		for _, p := range unmatched {
			texts = append(texts, p.text("_"))
		}
		body = append(body, "    "+strings.Join(texts, " | ")+" => return Err(hozo_runtime::ClassificationError { classify: "+rustlang.RustString(m.Classify)+", hits: Vec::new() }.into()),")
	}
	body = append(body, "}"+tail)
	return append(lines, body...), never
}

// armBody はアーム本体を生成する（状態読み出しや prefix がある場合はブロック化する）。
func (w *wiringBody) armBody(a *ir.MatchArm, valued bool, to ir.Type, prefix []string) (expr string, block []string, isBlock bool) {
	switch b := a.Body.(type) {
	case ir.BlockBody:
		w.push()
		var ends bool
		block, ends = w.block(b.Statements)
		if b.Never && b.Value == nil && !ends {
			w.internal("「返らない」アームのブロックが、「返らない」文でも、「返らない」式の value でも終わらない")
		}
		if b.Value != nil {
			block = append(block, w.blockValue(b.Value, to, a.Arm)...)
		}
		w.pop()
		return "", append(prefix, block...), true
	case ir.NoneBody:
		switch {
		case valued && len(prefix) > 0:
			return "", append(prefix, "None"), true
		case valued:
			return "None", nil, false
		}
		return "", prefix, true
	}
	reads := append(prefix, w.readAtoms(armBodyAtoms(a.Body))...)
	statement := false // 式ではなく、文（後ろに `;`）: ブロックの中にしか、書けない
	failed := false
	lets := w.hoisting(func() {
		switch b := a.Body.(type) {
		case ir.CallExpr:
			call, returns, never, ok := w.call(&b.Call)
			switch {
			case !ok:
				failed = true
			case never:
				expr = "match " + call + "? {}"
			case !valued:
				expr, statement = call+"?;", true
			case returns == nil:
				w.internal("値を返す match のアームが、値を返さない呼び出し")
				failed = true
			default:
				w.where = "match のアームの呼び出しの結果"
				expr = w.from(value{code: call + "?", typ: returns}, to, false, a.Arm)
			}
		case ir.AtomExpr:
			if !valued {
				w.internal("文の match のアームが、値")
				failed = true
				return
			}
			w.where = "match のアームの値"
			expr = w.value(b.Atom, to, false, a.Arm)
		case ir.ThrowBody:
			expr = w.throw(&b)
		default:
			w.internal("match のアームの本体 %T", a.Body)
			failed = true
		}
	})
	if failed {
		return "()", nil, false
	}
	reads = append(reads, lets...)
	if _, throws := a.Body.(ir.ThrowBody); throws && len(reads) > 0 {
		expr += ";"
	}
	if len(reads) > 0 || statement {
		return "", append(reads, expr), true
	}
	return expr, nil, false
}

func (w *wiringBody) blockValue(x ir.Expr, to ir.Type, arm *ir.ArmRef) []string {
	lines := w.readStates(ir.ArmValueStmt{Expr: x})
	var out []string
	lets := w.hoisting(func() { out = w.blockValueLines(x, to, arm) })
	return append(append(lines, lets...), out...)
}

func (w *wiringBody) blockValueLines(x ir.Expr, to ir.Type, arm *ir.ArmRef) []string {
	switch x := x.(type) {
	case ir.MatchExpr:
		out, _ := w.match(&x.Match, true, to, "", "")
		return out
	case ir.CallExpr:
		if call, _, never, ok := w.call(&x.Call); ok && never {
			return []string{"match " + call + "? {}"}
		}
	}
	w.where = "アームのブロックの値"
	return []string{w.expr(x, to, arm)}
}

// throw は throw 式（または `throw e` の再送出）を生成する。
func (w *wiringBody) throw(t *ir.ThrowBody) string {
	if t.Caught != nil {
		return "return Err(" + w.caught(*t.Caught) + ")"
	}
	x, ok := ir.As[ir.Exception](w.e.lookup(t.Exception))
	if !ok {
		w.internal("throw する例外 %s の宣言がない", t.Exception)
		return "()"
	}
	var fields []string
	for _, p := range x.Params {
		code := "None"
		for i := range t.Args {
			if t.Args[i].Param == p.Name {
				w.where = "例外 " + short(x.Name) + " の引数 " + p.Name
				code = w.value(t.Args[i].Value, p.Type, false, t.Args[i].Arm)
			}
		}
		fields = append(fields, rustlang.Ident(p.Name)+": "+code)
	}
	lit := w.e.typePath(x.Name, w.o.Name) + " {}"
	if len(fields) > 0 {
		lit = w.e.typePath(x.Name, w.o.Name) + " { " + strings.Join(fields, ", ") + " }"
	}
	return "return Err(" + lit + ".into())"
}

func (w *wiringBody) classifyCall(c *ir.Classify, subject value, hasSubject bool) (string, bool) {
	e := w.e
	fn := "super::" + rustlang.ClassifyFunc(c.Name)
	if m := e.declNS[c.Name]; m != e.view.Viewer {
		fn = e.declHome(c.Name, w.o.Name) + "::" + rustlang.ClassifyFunc(c.Name)
	}
	if !hasSubject {
		for _, u := range e.units {
			if u.classify != nil && u.classify.Name == c.Name {
				return fn + "(&*self." + u.param + ")?", true
			}
		}
		w.internal("状態の分類 %s の単位が、名前空間 %s にない", c.Name, e.view.Viewer)
		return "", false
	}
	for _, pr := range e.predicates {
		if pr.classify.Name == c.Name {
			return fn + "(&*self." + pr.param + ", " + subject.subject() + ")?", true
		}
	}
	w.internal("分類 %s の述語が、Impl の引数にない", c.Name)
	return "", false
}

func (w *wiringBody) stateType(state string) ir.Type {
	for i := len(w.narrowings) - 1; i >= 0; i-- {
		if n := w.narrowings[i]; n.state == state && len(n.path) == 0 {
			return n.v.typ
		}
	}
	if st, isState := ir.As[ir.State](w.e.lookup(state)); isState {
		return st.Type
	}
	return nil
}

// predicateArm は述語分類アームの絞り込みを登録し、アーム冒頭に置く let 行とコメント文を返す。
func (w *wiringBody) predicateArm(m *ir.Match, a *ir.MatchArm, key *narrowing, atom ir.Atom, outside value, hasSubject bool) (texts, prefix []string, ok bool) {
	for _, n := range a.Narrowed {
		id := w.nextID
		w.nextID++
		var nw narrowing
		var outer ir.Type
		var label, state string
		switch {
		case hasSubject && key != nil && (n.State == nil || *n.State == key.state):
			nw, outer, label = *key, outside.typ, subjectText(atom)
		case !hasSubject && n.State != nil:
			state = *n.State
			nw, outer, label = narrowing{state: state}, w.stateType(state), short(state)
		default:
			continue
		}
		if outer == nil {
			w.internal("match（分類 %s）のアーム %s が絞り込む対象の型が、決まらない", m.Classify, strings.Join(a.Cases, ", "))
			return nil, nil, false
		}
		if typeDisplay(n.Type) != typeDisplay(outer) {
			texts = append(texts, label+" は "+typeDisplay(n.Type))
		}
		if w.rtype(n.Type) == w.rtype(outer) {
			continue // アームの中の対象の型が、外と、Rust で同じ型: 置き換えない
		}
		if lt, isLiteral := stripCase(n.Type).(ir.LiteralType); isLiteral {
			nw.v, nw.id = value{code: literal(lt.Literal, false), typ: literalType(lt.Literal)}, -1
			w.narrowings = append(w.narrowings, nw)
			continue
		}
		used := w.known == nil || w.known[id] > 0
		from := outside
		if state != "" {
			if !used {
				continue // 絞り込んだ状態を使わないアームは、状態を読まない
			}
			// アーム内でも参照するためアーム内 val / for 変数名も避けて状態変数名を採る
			w.avoid = map[string]bool{}
			if b, isBlock := a.Body.(ir.BlockBody); isBlock {
				declaredNames(b.Statements, w.avoid)
			}
			prefix = append(prefix, w.readAtoms([]ir.Atom{ir.StateAtom{State: state}})...)
			w.avoid = nil
			w.where = "match のアームが絞り込む状態"
			from = w.atom(ir.StateAtom{State: state}, nil)
			pinned := map[string]string{}
			for s, name := range w.pinned {
				pinned[s] = name
			}
			if name, read := w.states[state]; read {
				pinned[state] = name
			}
			w.pinned = pinned
		}
		pat, refutable, deref, bound := w.letPattern(from, n.Type)
		if pat == nil {
			v, wrapped := w.wrapScalar(from, n.Type)
			if !wrapped {
				w.internal("match（分類 %s）のアーム %s の対象を、型 %s に絞り込む書き方がない", m.Classify, strings.Join(a.Cases, ", "), typeDisplay(n.Type))
				return nil, nil, false
			}
			nw.v, nw.id = v, id
			w.narrowings = append(w.narrowings, nw)
			continue
		}
		if !used {
			continue // 絞り込んだ対象を使わないアームは、let を置かない
		}
		bound.code, _ = w.temp()
		v, wrapped := w.wrapScalar(bound, n.Type)
		if !wrapped {
			w.internal("match（分類 %s）のアーム %s の対象を、型 %s に絞り込む書き方がない", m.Classify, strings.Join(a.Cases, ", "), typeDisplay(n.Type))
			return nil, nil, false
		}
		right := from.subject()
		if deref {
			right = from.receiver() + ".as_deref()"
		}
		if refutable {
			prefix = append(prefix,
				"let "+pat(bound.code)+" = "+right+" else {",
				"    return Err(hozo_runtime::ClassificationError { classify: "+rustlang.RustString(m.Classify)+", hits: Vec::new() }.into());",
				"};")
		} else {
			prefix = append(prefix, "let "+pat(bound.code)+" = "+right+";")
		}
		nw.v, nw.id = v, id
		w.narrowings = append(w.narrowings, nw)
	}
	return texts, prefix, true
}

func (w *wiringBody) scalarChain(t ir.Type) []ir.Type {
	out := []ir.Type{stripCase(t)}
	for sc := w.scalar(t); sc != nil && sc.Base != nil && len(out) < 16; sc = w.scalar(sc.Base) {
		out = append(out, stripCase(sc.Base))
	}
	return out
}

// letPattern は型 from.typ から絞り込み先 to の値を取り出す let パターンを返す。
// deref=true は Some(Box<Union>) からヴァリアントを抜くために `.as_deref()` が必要な場合。
func (w *wiringBody) letPattern(from value, to ir.Type) (pat func(bind string) string, refutable, deref bool, bound value) {
	cur, target := stripCase(from.typ), stripCase(to)
	some := false
	bound = value{place: true}
	if o, optional := cur.(ir.OptionalType); optional {
		if _, targetOptional := target.(ir.OptionalType); !targetOptional {
			some, refutable = true, true
			cur = stripCase(o.Of)
			bound.boxref = from.boxed
		}
	}
	var variants []string
	if ref, isRef := cur.(ir.RefType); isRef && w.rtype(cur) != w.rtype(target) {
		if u, isUnion := ir.As[ir.Union](w.e.lookup(ref.Target)); isUnion {
			path := w.e.typePath(u.Name, w.o.Name)
			for i := range u.Arms {
				arm := &u.Arms[i]
				if !isLiteralType(arm.Type) && w.rtype(arm.Type) == w.rtype(target) {
					variants = append(variants, path+"::"+rustlang.TypeForm(arm.Name))
					cur = stripCase(arm.Type)
					bound.boxref = w.e.reaches(arm.Type, u.Name, map[string]bool{})
				}
			}
			refutable = refutable || len(variants) < len(u.Arms)
		}
	}
	bound.typ = cur
	if !some && len(variants) == 0 {
		return nil, false, false, bound
	}
	deref = some && len(variants) > 0 && from.boxed
	return func(bind string) string {
		text := bind
		if len(variants) > 0 {
			parts := make([]string, len(variants))
			for i, v := range variants {
				parts[i] = v + "(" + bind + ")"
			}
			text = strings.Join(parts, " | ")
			if !some && len(parts) > 1 {
				text = "(" + text + ")"
			}
		}
		if some {
			text = "Some(" + text + ")"
		}
		return text
	}, refutable, deref, bound
}

func (w *wiringBody) wrapScalar(v value, to ir.Type) (value, bool) {
	if v.typ == nil {
		return value{}, false
	}
	if w.rtype(v.typ) == w.rtype(to) {
		v.typ = to
		return v, true
	}
	if suffix, ok := w.narrowSuffix(v.typ, to); ok {
		return value{code: w.own(v) + suffix, typ: to}, true
	}
	chain := w.scalarChain(to)
	for i, t := range chain {
		if w.rtype(t) != w.rtype(v.typ) {
			continue
		}
		code := w.own(v)
		for j := i - 1; j >= 0; j-- {
			code = w.e.typePath(chain[j].(ir.RefType).Target, w.o.Name) + "(" + code + ")"
		}
		return value{code: code, typ: to}, true
	}
	return value{}, false
}

func (w *wiringBody) narrowSuffix(from, to ir.Type) (string, bool) {
	from, to = stripCase(from), stripCase(to)
	switch f := from.(type) {
	case ir.OptionalType:
		if t, ok := to.(ir.OptionalType); ok {
			return w.narrowMaps(f.Of, t.Of)
		}
	case ir.ArrayType:
		if t, ok := to.(ir.ArrayType); ok {
			maps, ok := w.narrowMaps(f.Of, t.Of)
			return ".into_iter()" + maps + ".collect::<" + w.rtype(to) + ">()", ok
		}
	}
	return "", false
}

func (w *wiringBody) narrowMaps(from, to ir.Type) (string, bool) {
	chain := w.scalarChain(to)
	for i, t := range chain {
		if w.rtype(t) != w.rtype(from) {
			continue
		}
		maps := ""
		for j := i - 1; j >= 0; j-- {
			maps += ".map(" + w.e.typePath(chain[j].(ir.RefType).Target, w.o.Name) + ")"
		}
		return maps, true
	}
	name, _ := w.temp()
	suffix, ok := w.narrowSuffix(from, to)
	return ".map(|" + name + "| " + name + suffix + ")", ok
}
