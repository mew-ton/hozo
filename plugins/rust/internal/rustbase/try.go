package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"slices"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 配線の try / catch・受けた例外の match・受けた例外フィールド参照の生成（RUST_REQ8 / RUST_REQ22）。

// RUST_REQ22 の形を持たない try の条件種別（op × 条件ごとに 1 件報告）。
const (
	tryUnassigned = "unassigned" // 返す val が、try のブロックの終わりで、代入が済んでいない
	tryOuterCatch = "outer"      // try のブロックの中で、その try を囲む catch が受けた例外の名前を使う
)

func (w *wiringBody) noFormTry(condition, format string, args ...any) {
	key := w.o.Name + "\x00" + condition
	if w.e.noFormTries == nil {
		w.e.noFormTries = map[string]bool{}
	}
	if !w.e.noFormTries[key] {
		w.e.noFormTries[key] = true
		w.e.errorf(codeNoForm, w.o.Name, format+noFormTail, args...)
	}
}

// try は try ブロックを即時クロージャ化した match として出力する。
func (w *wiringBody) try(s *ir.TryStmt) []string {
	returned := w.returnedVals(s.Body)
	done := w.e.assigned(s.Body)
	for _, l := range returned {
		if !done[l.name] {
			w.noFormTry(tryUnassigned, "op %s の配線の本体の try のブロックが、その外の val %s に値を入れるが、ブロックの終わりで、代入が済んでいない", w.o.Name, l.name)
			break
		}
	}

	kept, cut := w.keptLengths(s)

	w.closures++
	w.push()
	var inner, types, names []string
	shadows := make([]*local, len(returned))
	for i, l := range returned {
		shadows[i] = w.declare(l.name, l.typ)
		types = append(types, w.rtype(l.typ))
		names = append(names, l.rust)
		inner = append(inner, "let "+l.rust+": "+w.rtype(l.typ)+";")
	}
	body, _ := w.block(s.Body)
	inner = append(inner, body...)
	for _, l := range shadows {
		w.use(l.id) // Ok(…) が読む
	}
	inner = append(inner, "Ok("+tuple(names)+")")
	w.pop()
	w.closures--

	lines := append(kept, "// try", "match (|| -> Result<"+tuple(types)+", hozo_runtime::Error> {")
	lines = append(lines, indent(inner, "    ")...)
	lines = append(lines, "})() {")

	// 返却値を受ける v<n> は catch ブロック内の番号より先に採番する
	temps := make([]string, len(returned))
	for i := range returned {
		temps[i], _ = w.temp()
	}

	w.push()
	e := w.declare(s.Catch.Name, nil)
	caught, _ := w.block(s.Catch.Body)
	w.pop()

	// Ok アームで後続未読変数に `let _ = &x;` を補う（catch 内の参照は後続読み出しに含めない）
	if len(returned) == 0 {
		lines = append(lines, "    Ok(()) => {}")
	} else {
		after := w.reads // ここより後ろの読みが、その try の文より後ろの読み
		lines = append(lines, "    Ok("+tuple(temps)+") => {")
		for i, l := range returned {
			lines = append(lines, "        "+l.rust+" = "+temps[i]+";")
			if !w.isReadAfter(l, after) {
				lines = append(lines, "        let _ = &"+l.rust+";")
			}
		}
		lines = append(lines, "    }")
	}

	lines = append(lines, "    // catch ("+e.rust+")", "    Err("+e.rust+") => {",
		"        if "+e.rust+".fqn().is_none() {", "            return Err("+e.rust+");", "        }")
	lines = append(lines, indent(cut, "        ")...)
	lines = append(lines, indent(caught, "        ")...)
	return append(lines, "    }", "}")
}

// keptLengths は、try の前の長さを取る文と、catch の頭でその長さに切り詰める文を返す（集める先はクロージャが直に足すので、失敗しても残る）。
func (w *wiringBody) keptLengths(s *ir.TryStmt) (kept, cut []string) {
	if s.Catch.Never {
		return nil, nil
	}
	var collected []*local
	ir.WalkStatements(s.Body, func(st ir.Statement) {
		c, isCollect := st.(ir.CollectStmt)
		if !isCollect {
			return
		}
		if l := w.findLocal(c.Name); l != nil && !slices.Contains(collected, l) {
			collected = append(collected, l)
		}
	})
	sort.Slice(collected, func(i, j int) bool { return collected[i].id < collected[j].id })
	for _, l := range collected {
		v, _ := w.temp()
		kept = append(kept, "let "+v+" = "+l.rust+".len();")
		cut = append(cut, l.rust+".truncate("+v+");")
	}
	return kept, cut
}

func tuple(items []string) string {
	if len(items) == 1 {
		return items[0]
	}
	return "(" + strings.Join(items, ", ") + ")"
}

// returnedVals は try ブロック内で代入される外側 val を宣言順で返す。
func (w *wiringBody) returnedVals(body []ir.Statement) []*local {
	var out []*local
	ir.WalkStatements(body, func(st ir.Statement) {
		s, isAssign := st.(ir.AssignStmt)
		if !isAssign {
			return
		}
		if l := w.findLocal(s.Name); l != nil && !slices.Contains(out, l) {
			out = append(out, l)
		}
	})
	sort.Slice(out, func(i, j int) bool { return out[i].id < out[j].id })
	return out
}

// assigned は文列通過後に代入確定となる val 名集合を返す（collect 先は除く）。
func (e *emitter) assigned(stmts []ir.Statement) map[string]bool {
	out := map[string]bool{}
	for _, st := range stmts {
		for name := range e.assignedBy(st) {
			out[name] = true
		}
	}
	return out
}

func (e *emitter) assignedBy(st ir.Statement) map[string]bool {
	out := map[string]bool{}
	switch s := st.(type) {
	case ir.DisjointStmt:
		for _, arm := range s.Arms {
			for name := range e.assigned(arm.Statements) {
				out[name] = true
			}
		}
		return out
	case ir.TryStmt:
		tried := e.assigned(s.Body)
		if s.Catch.Never {
			return tried
		}
		caught := e.assigned(s.Catch.Body)
		for name := range tried {
			if caught[name] {
				out[name] = true
			}
		}
		return out
	}
	if x, hasExpr := ir.StatementExpr(st); hasExpr {
		if mx, isMatch := x.(ir.MatchExpr); isMatch {
			out = e.assignedByMatch(&mx.Match)
		}
	}
	switch s := st.(type) {
	case ir.ValStmt:
		if s.Expr != nil {
			out[s.Name] = true
		}
	case ir.AssignStmt:
		out[s.Name] = true
	}
	return out
}

// assignedByMatch は非復帰アームを除く全アームが代入する val 名集合を返す。
func (e *emitter) assignedByMatch(m *ir.Match) map[string]bool {
	var out map[string]bool
	for i := range m.Arms {
		a := &m.Arms[i]
		if e.armNever(a) {
			continue
		}
		in := map[string]bool{}
		if b, isBlock := a.Body.(ir.BlockBody); isBlock {
			in = e.assigned(b.Statements)
			if b.Value != nil {
				for name := range e.assignedBy(ir.ArmValueStmt{Expr: b.Value}) {
					in[name] = true
				}
			}
		}
		if out == nil {
			out = in
			continue
		}
		for name := range out {
			if !in[name] {
				delete(out, name)
			}
		}
	}
	if out == nil {
		return map[string]bool{}
	}
	return out
}

// caught は受けた例外変数の Rust 名を返す（内側 try 内での参照は RUST_REQ22）。
func (w *wiringBody) caught(name string) string {
	l := w.lookupLocal(name)
	if l == nil {
		return "()"
	}
	if l.closures < w.closures {
		w.noFormTry(tryOuterCatch, "op %s の配線の本体の try のブロックが、その外の catch が受けた例外 %s を使う", w.o.Name, name)
	}
	return l.rust
}

// caughtMatch は受けた例外の match を if / else if / else で出力する。
func (w *wiringBody) caughtMatch(m *ir.Match, name string, valued bool, to ir.Type, head, tail string) (lines []string, never bool) {
	c, ok := ir.As[ir.Classify](w.e.lookup(m.Classify))
	if !ok {
		w.internal("match の分類 %s の宣言がない", m.Classify)
		return nil, false
	}
	e := w.caught(name)
	lines = []string{"// match (" + name + " by " + m.Classify + ")"}

	type planned struct {
		arm   *ir.MatchArm
		first int      // アームが受ける最初のケースの、分類の中の番号
		rest  bool     // 残りのケースを受けるアーム
		conds []string // アームが受けるケースの例外ごとの条件（分類の宣言の順）
	}
	var arms []planned
	never = true
	for i := range m.Arms {
		p := planned{arm: &m.Arms[i], first: -1}
		for at, cs := range c.Cases {
			if !slices.Contains(p.arm.Cases, cs.Name) {
				continue
			}
			if p.first < 0 {
				p.first = at
			}
			p.rest = p.rest || (cs.Rest != nil && *cs.Rest)
			for _, x := range cs.Exceptions {
				p.conds = append(p.conds, e+".downcast_ref::<"+w.e.typePath(x, w.o.Name)+">().is_some()")
			}
		}
		if p.first < 0 || (!p.rest && len(p.conds) == 0) {
			w.internal("match（分類 %s）のアーム %s が受ける例外がない", m.Classify, strings.Join(p.arm.Cases, ", "))
			return nil, false
		}
		never = never && w.e.armNever(p.arm)
		arms = append(arms, p)
	}
	sort.SliceStable(arms, func(i, j int) bool {
		if arms[i].rest != arms[j].rest {
			return arms[j].rest
		}
		return arms[i].first < arms[j].first
	})
	if never {
		valued, head, tail = false, "", ""
	}

	rest := false
	for i, p := range arms {
		switch {
		case p.rest && i == 0:
			lines = append(lines, head+"{")
		case p.rest:
			lines = append(lines, "} else {")
		case i == 0:
			lines = append(lines, head+"if "+strings.Join(p.conds, " || ")+" {")
		default:
			lines = append(lines, "} else if "+strings.Join(p.conds, " || ")+" {")
		}
		rest = rest || p.rest
		lines = append(lines, "    // "+strings.Join(p.arm.Cases, ", "))
		lines = append(lines, indent(w.caughtArm(p.arm, valued, to), "    ")...)
	}
	if !rest {
		lines = append(lines, "} else {", "    return Err("+e+");")
	}
	return append(lines, "}"+tail), never
}

func (w *wiringBody) caughtArm(a *ir.MatchArm, valued bool, to ir.Type) []string {
	expr, block, isBlock := w.armBody(a, valued, to, nil)
	if isBlock {
		return block
	}
	if _, throws := a.Body.(ir.ThrowBody); throws {
		expr += ";"
	}
	return []string{expr}
}

// caughtValue は受けた例外フィールド `e.f` を直前へ巻き上げた `let v<n>` として生成する。
func (w *wiringBody) caughtValue(a ir.CaughtAtom, hint ir.Type) value {
	e := w.caught(a.Name)
	if len(a.Path) == 0 || len(a.Exceptions) == 0 {
		w.internal("%s の、受けた例外 %s の値が、パスか、でありうる例外を持たない", w.where, a.Name)
		return value{code: "()"}
	}
	name, _ := w.temp()
	bind, release := w.temp()
	var branches []string
	var got value
	bound := false // 束ねる名前を使う例外がある
	for i, fqn := range a.Exceptions {
		x, isException := ir.As[ir.Exception](w.e.lookup(fqn))
		var field *ir.OpParam
		if isException {
			for j := range x.Params {
				if x.Params[j].Name == a.Path[0] {
					field = &x.Params[j]
				}
			}
		}
		if field == nil {
			w.internal("%s の、受けた例外 %s の値: 例外 %s に、引数 %s がない", w.where, a.Name, fqn, a.Path[0])
			return value{code: "()"}
		}
		v := w.path(value{code: bind + "." + rustlang.Ident(field.Name), typ: field.Type, place: true}, a.Path[1:], isFloat(innermost(hint)))
		if i == 0 {
			got = v
		}
		downcast := e + ".downcast_ref::<" + w.e.typePath(fqn, w.o.Name) + ">()"
		if v.detached {
			branches = append(branches, "if "+downcast+".is_some() { "+w.own(v)+" }")
			continue
		}
		bound = true
		branches = append(branches, "if let Some("+bind+") = "+downcast+" { "+w.own(v)+" }")
	}
	if !bound {
		release()
	}
	w.hoisted = append(w.hoisted, "let "+name+": "+w.position(got.typ, got.boxed)+" = "+strings.Join(branches, " else ")+" else { return Err("+e+") };")
	return value{code: name, typ: got.typ, boxed: got.boxed}
}
