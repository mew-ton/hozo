package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"slices"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、配線の本体の、例外を受ける文（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ8 の「例外を受ける文」。決定 RUST_ADR86）:
// try のブロックのクロージャと、返す val、catch のブロック、受けた例外の match、受けた例外の値、形を持たない try（RUST_REQ22）。

// 形を持たない try の条件（Requirement.RUST_REQ22: 診断は、op ごとに、当たる条件ごとに、一つ）。
const (
	tryUnassigned = "unassigned" // 返す val が、try のブロックの終わりで、代入が済んでいない
	tryOuterCatch = "outer"      // try のブロックの中で、その try を囲む catch が受けた例外の名前を使う
)

// noFormTry は、形を持たない try の診断（RUST_REQ22）。同じ op の、同じ条件 condition は、一度だけ。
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

// try は、例外を受ける文 s の行（同「例外を受ける文」）: `// try` と、try のブロックを、その場で呼ぶクロージャにした `match` の頭、
// `Ok` のアーム、`// catch (<名前>)` と `Err(<名前>)` のアーム。
func (w *wiringBody) try(s *ir.TryStmt) []string {
	returned := w.returnedVals(s.Body)
	done := w.e.assigned(s.Body)
	for _, l := range returned {
		if !done[l.name] {
			w.noFormTry(tryUnassigned, "op %s の配線の本体の try のブロックが、その外の val %s に値を入れるが、ブロックの終わりで、代入が済んでいない", w.o.Name, l.name)
			break
		}
	}

	// クロージャの本体: 返す val と同じ let（外の変数を、隠す）、try のブロックの文、Ok(<返す値>)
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

	lines := []string{"// try", "match (|| -> Result<" + tuple(types) + ", hozo_runtime::Error> {"}
	lines = append(lines, indent(inner, "    ")...)
	lines = append(lines, "})() {")

	// 返った値を受ける v<n> の番号は、catch のブロックの中の番号より前
	temps := make([]string, len(returned))
	for i := range returned {
		temps[i], _ = w.temp()
	}

	// catch のブロック
	w.push()
	e := w.declare(s.Catch.Name, nil)
	caught, _ := w.block(s.Catch.Body)
	w.pop()

	// Ok のアーム: 返った値を v<n> で受けて、外の変数に入れる。その try の文より後ろで読まれない変数には `let _ = &x;`（同「読まれて
	// いない外の変数」: catch のブロックの中の読みは、数えない）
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

	// Err のアーム: 受けるのは、仕様の例外だけ
	lines = append(lines, "    // catch ("+e.rust+")", "    Err("+e.rust+") => {",
		"        if "+e.rust+".fqn().is_none() {", "            return Err("+e.rust+");", "        }")
	lines = append(lines, indent(caught, "        ")...)
	return append(lines, "    }", "}")
}

// tuple は、要素 items の、クロージャが返す値（と、その型と、Ok のパターン）の書き方: 一つなら、そのまま。二つ以上なら、タプル。
// なければ `()`。
func tuple(items []string) string {
	if len(items) == 1 {
		return items[0]
	}
	return "(" + strings.Join(items, ", ") + ")"
}

// returnedVals は、try のブロック body が、クロージャの戻り値で返す val（同「外の val に値を入れる try のブロック」）: いま見えている
// val のうち、body の中（中のブロックと、中の try の catch のブロックを含む）の、値を入れる文が入れるもの。並びは、val を宣言した順。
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

// assigned は、文の並び stmts を抜けたとき、その中の文が値を入れて、代入が済んでいる val の名前（main/spec/check.hozo「代入が済んで
// いるか」の表を、上から順に）。集める文は、数えない（集める先は、表が、別に扱う）。
func (e *emitter) assigned(stmts []ir.Statement) map[string]bool {
	out := map[string]bool{}
	for _, st := range stmts {
		for name := range e.assignedBy(st) {
			out[name] = true
		}
	}
	return out
}

// assignedBy は、文 st を抜けたとき、その文が値を入れて、代入が済んでいる val の名前（同じ表の、文ごとの行）。
func (e *emitter) assignedBy(st ir.Statement) map[string]bool {
	out := map[string]bool{}
	switch s := st.(type) {
	case ir.DisjointStmt:
		// どのアームが入れた val も、足す
		for _, arm := range s.Arms {
			for name := range e.assigned(arm.Statements) {
				out[name] = true
			}
		}
		return out
	case ir.TryStmt:
		// try が入れ、catch も入れた val。catch のブロックが「返らない」なら、try が入れた val のすべて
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
	// 式を読んだ後で、入れる val を足す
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

// assignedByMatch は、match m を抜けたとき、アームが値を入れて、代入が済んでいる val の名前（同じ表の match の行）: 「返らない」アームを
// 除く、すべてのアームが入れた val。ブロックでないアームは、何も入れない。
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

// caught は、受けた例外の名前 name の Rust の名前（同「catch のブロック」: 仕様の名前の、関数の形）。その catch のブロックの中の、
// try のブロックの中で使うなら、形を持たない try（RUST_REQ22）。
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

// caughtMatch は、受けた例外 name の match m を書く行（同「受けた例外の match」）: `// match (<名前> by <分類の FQN>)` と、
// `if` … `else if` … `else` の並び。valued、to、head、tail と never は、match と同じ。
func (w *wiringBody) caughtMatch(m *ir.Match, name string, valued bool, to ir.Type, head, tail string) (lines []string, never bool) {
	c, ok := ir.As[ir.Classify](w.e.lookup(m.Classify))
	if !ok {
		w.internal("match の分類 %s の宣言がない", m.Classify)
		return nil, false
	}
	e := w.caught(name)
	lines = []string{"// match (" + name + " by " + m.Classify + ")"}

	// アームの並びは、分類のケースの宣言の順（アームが受ける最初のケースの順）。残りのケースを受けるアームは、最後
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
		// 残りのケースを持たない分類: どのケースにも当たらない、仕様の例外は、そのまま返る
		lines = append(lines, "} else {", "    return Err("+e+");")
	}
	return append(lines, "}"+tail), never
}

// caughtArm は、受けた例外の match のアーム a のブロックの行（同「受けた例外の match」の「アームのブロック」）: 本体を、文として書く。
// 値は、その式（後ろに `;` を付けない）。throw は `return Err(…);`。文の match の none は、何も書かない。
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

// caughtValue は、受けた例外の値 a（`e.code`）の式（同「受けた例外の値」）: 値を、いま書いている文のすぐ前の `let v<n>` に受けて
// （wiringBody.hoisted）、式は、その `v<n>`。`let` の右は、そこで e でありうる例外ごとの `if let Some(v<m>) = <名前>.downcast_ref::<<例外の型>>()`
// の並び。写す式が、束ねる名前 v<m> を使わない例外（読むフィールドが、リテラルの型）は `if <名前>.downcast_ref::<<例外の型>>().is_some()`。
// どの例外も使わなければ、v<m> の番号を取らない。hint は、当てはめる型。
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
