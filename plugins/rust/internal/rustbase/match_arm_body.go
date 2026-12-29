package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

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
