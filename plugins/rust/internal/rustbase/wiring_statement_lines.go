package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (w *wiringBody) statementLines(st ir.Statement) (lines []string, ends bool) {
	add := func(more ...string) { lines = append(lines, more...) }
	switch s := st.(type) {
	case ir.ValStmt:
		if mx, isMatch := s.Expr.(ir.MatchExpr); isMatch && s.Type != nil {
			out, never := w.match(&mx.Match, true, s.Type, "let "+rustlang.Ident(s.Name)+": "+w.rtype(s.Type)+" = ", ";")
			add(out...)
			l := w.declare(s.Name, s.Type) // アームは、自分の名前を、まだ見ない
			if never {
				return lines, true
			}
			if !w.isRead(l) {
				add("let _ = &" + l.rust + ";")
			}
			return lines, false
		}
		if s.Type == nil {
			w.unimplemented("型の決まらない val " + s.Name)
			w.declare(s.Name, ir.CoreType{Name: ir.CoreUnknown})
			return lines, false
		}
		typ := w.rtype(s.Type)
		switch x := s.Expr.(type) {
		case nil:
			l := w.declare(s.Name, s.Type)
			if s.Collected {
				add("let mut " + l.rust + ": " + typ + " = Vec::new();")
			} else {
				add("let " + l.rust + ": " + typ + ";")
			}
		default:
			w.where = "val " + s.Name
			code := w.expr(x, s.Type, s.Arm)
			l := w.declare(s.Name, s.Type) // 式は、自分の名前を、まだ見ない
			add("let " + l.rust + ": " + typ + " = " + code + ";")
			if !w.isRead(l) {
				add("let _ = &" + l.rust + ";")
			}
		}
	case ir.AssignStmt:
		l := w.lookupLocal(s.Name)
		if l == nil {
			return lines, false
		}
		if mx, isMatch := s.Expr.(ir.MatchExpr); isMatch {
			out, never := w.match(&mx.Match, true, l.typ, l.rust+" = ", ";")
			add(out...)
			if never {
				return lines, true
			}
			if !w.isRead(l) {
				add("let _ = &" + l.rust + ";")
			}
			return lines, false
		}
		w.where = "値を入れる文 " + s.Name
		add(l.rust + " = " + w.expr(s.Expr, l.typ, s.Arm) + ";")
		if !w.isRead(l) {
			add("let _ = &" + l.rust + ";")
		}
	case ir.CollectStmt:
		l := w.lookupLocal(s.Name)
		if l == nil {
			return lines, false
		}
		of, isArray := stripCase(l.typ).(ir.ArrayType)
		if !isArray {
			w.internal("集める先 %s の型 %s が、並びでない", s.Name, typeDisplay(l.typ))
			return lines, false
		}
		if mx, isMatch := s.Expr.(ir.MatchExpr); isMatch {
			out, never := w.match(&mx.Match, true, of.Of, l.rust+".push(", ");")
			add(out...)
			return lines, never
		}
		w.where = "集める文 " + s.Name
		add(l.rust + ".push(" + w.expr(s.Expr, of.Of, s.Arm) + ");")
	case ir.CallStmt:
		call, _, never, ok := w.call(&s.Call)
		if !ok {
			return lines, false
		}
		if never {
			add("match " + call + "? {}")
			return lines, true
		}
		add(call + "?;")
	case ir.ReturnStmt:
		switch x := s.Expr.(type) {
		case ir.MatchExpr:
			out, never := w.match(&x.Match, true, w.o.Returns, "return Ok(", ");")
			if !never && w.o.Returns == nil {
				w.internal("戻り値のない配線が、match の値を返す")
			}
			add(out...)
		case ir.CallExpr:
			call, returns, never, ok := w.call(&x.Call)
			switch {
			case !ok:
			case never:
				add("match " + call + "? {}")
			case s.Arm == nil && w.e.opReturn(w.o) == w.e.returnType(returns, w.o.Name):
				add("return " + call + ";")
			case returns == nil || w.o.Returns == nil:
				w.internal("return の呼び出しの結果（%s）を、戻り値（%s）にできない", displayOrVoid(returns), displayOrVoid(w.o.Returns))
			default:
				w.where = "return の呼び出しの結果"
				add("return Ok(" + w.from(value{code: call + "?", typ: returns}, w.o.Returns, false, s.Arm) + ");")
			}
		case ir.AtomExpr:
			if w.o.Returns == nil {
				w.internal("戻り値のない配線が、値を返す")
				break
			}
			w.where = "return の値"
			add("return Ok(" + w.value(x.Atom, w.o.Returns, false, s.Arm) + ");")
		}
		return lines, true
	case ir.ForStmt:
		w.where = "for の並び"
		seq := w.atom(s.Of, ir.ArrayType{Of: s.VarType})
		w.push()
		v := w.declare(s.Var, s.VarType)
		body, _ := w.block(s.Body)
		w.pop()
		name := v.rust
		if !w.isRead(v) {
			name = "_"
		}
		if s.Disjoint {
			add("// disjoint")
		}
		add("for " + name + " in " + seq.receiver() + ".iter() {")
		add(indent(body, "    ")...)
		add("}")
	case ir.DisjointStmt:
		add("// disjoint", "{")
		w.push()
		for _, arm := range s.Arms {
			if arm.Block {
				add("    {")
				add(indent(w.nested(arm.Statements), "    ")...)
				add("    }")
				continue
			}
			out, _ := w.block(arm.Statements)
			add(indent(out, "    ")...)
		}
		w.pop()
		add("}")
	case ir.MatchStmt:
		out, never := w.match(&s.Match, false, nil, "", "")
		add(out...)
		return lines, never
	case ir.ThrowStmt:
		add(w.throw(&s.Throw) + ";")
		return lines, true
	case ir.TryStmt:
		add(w.try(&s)...)
	default:
		w.internal("配線の文 %T", st)
	}
	return lines, false
}

func (w *wiringBody) expr(x ir.Expr, to ir.Type, arm *ir.ArmRef) string {
	switch x := x.(type) {
	case ir.CallExpr:
		call, returns, never, ok := w.call(&x.Call)
		if !ok {
			return "()"
		}
		if never || returns == nil {
			w.internal("%s に、値を返さない呼び出しを入れる", w.where)
			return "()"
		}
		return w.from(value{code: call + "?", typ: returns}, to, false, arm)
	case ir.AtomExpr:
		return w.value(x.Atom, to, false, arm)
	}
	w.internal("%s の式 %T", w.where, x)
	return "()"
}

func (e *emitter) ownAtoms(st ir.Statement) []ir.Atom {
	var out []ir.Atom
	if s, isFor := st.(ir.ForStmt); isFor {
		return []ir.Atom{s.Of}
	}
	if s, isThrow := st.(ir.ThrowStmt); isThrow {
		return armBodyAtoms(s.Throw)
	}
	x, ok := ir.StatementExpr(st)
	if !ok {
		return nil
	}
	switch x := x.(type) {
	case ir.CallExpr:
		for _, a := range x.Call.Args {
			out = append(out, a.Value)
		}
	case ir.AtomExpr:
		out = append(out, x.Atom)
	case ir.MatchExpr:
		if a, hasSubject := e.matchSubject(&x.Match); hasSubject {
			out = append(out, a)
		}
	}
	return out
}

// atomStates は Atom 列が実際に読む状態 FQN を初出順で返す（detachedPath は除く）。
func (e *emitter) atomStates(atoms []ir.Atom) []string {
	var out []string
	seen := map[string]bool{}
	var walk func(a ir.Atom)
	walk = func(a ir.Atom) {
		switch x := a.(type) {
		case ir.StateAtom:
			if s, isState := ir.As[ir.State](e.lookup(x.State)); isState && e.detachedPath(s.Type, x.Path) {
				return
			}
			if !seen[x.State] {
				seen[x.State] = true
				out = append(out, x.State)
			}
		case ir.RecordAtom:
			for _, f := range x.Fields {
				walk(f.Value)
			}
		case ir.ListAtom:
			for _, it := range x.Items {
				walk(it.Value)
			}
		case ir.CoalesceAtom:
			walk(x.Value)
			walk(x.Fallback)
		}
	}
	for _, a := range atoms {
		walk(a)
	}
	return out
}

// readStates は文が使う状態を読み出す（match を持つ文はアーム内宣言名も避ける）。
func (w *wiringBody) readStates(st ir.Statement) []string {
	avoid := map[string]bool{}
	for _, b := range ir.StatementArmBlocks(st) {
		declaredNames(b.Body.Statements, avoid)
	}
	w.avoid = avoid
	lines := w.readAtoms(w.e.ownAtoms(st))
	w.avoid = nil
	return lines
}

func declaredNames(stmts []ir.Statement, into map[string]bool) {
	ir.WalkStatements(stmts, func(st ir.Statement) {
		switch s := st.(type) {
		case ir.ValStmt:
			into[rustlang.Ident(s.Name)] = true
		case ir.ForStmt:
			into[rustlang.Ident(s.Var)] = true
		case ir.TryStmt:
			into[rustlang.Ident(s.Catch.Name)] = true
		}
	})
}
