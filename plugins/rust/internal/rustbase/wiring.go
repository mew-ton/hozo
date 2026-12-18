package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは wiring.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ8）: `impl Impl` 一つに、単位の対象の配線の本体を、
// 宣言順に。文は、このファイル。値と、型をそろえる式は、values.go。match は、match.go。まだ実装していない書き方（一覧の持ち主は
// unimplemented.go）は、コード RUST-INTERNAL で断る。例外を受ける文（try … catch、受けた例外の match と値）は、try.go。形を持たない try と、
// 型を unknown にそろえる式は、RUST_REQ22。

// genWiring は wiring.rs の本体。単位の対象の配線がなければ ""。
func (e *emitter) genWiring() string {
	var methods []string
	for _, o := range e.ops {
		if e.place(o) != placeWiring {
			continue
		}
		if len(e.seamsOf(o)) > 0 {
			// 継ぎ目を持つ配線は、中身のメソッド `<op>_body`（Requirement.RUST_REQ10 の「中身」）。外側は、ops.rs
			methods = append(methods, doc(bodyMethod(o)+" は op "+o.Name+" の中身（配線の本体）。外側の "+rustlang.Ident(short(o.Name))+" が、継ぎ目を通して呼ぶ。", "    ")+
				"    pub(super) "+e.bodySignature(o)+" {\n"+e.body(o)+"    }\n")
			continue
		}
		vis := "pub(crate)"
		if o.Exported {
			vis = "pub"
		}
		methods = append(methods, doc(opComment(o), "    ")+"    "+vis+" "+e.opSignature(o)+" {\n"+e.body(o)+"    }\n")
	}
	if len(methods) == 0 {
		return ""
	}
	return "impl Impl {\n" + strings.Join(methods, "\n") + "}\n"
}

// local は、配線の本体の中の名前一つ: 引数、val、for の変数、受けた例外の名前。
type local struct {
	name string  // 仕様の名前
	rust string  // Rust の名前
	typ  ir.Type // 仕様の型（受けた例外の名前は、値でないので nil）
	id   int     // 本体の中で、宣言した順の番号（引数が先）
	// closures は、宣言した位置を囲む、try のブロックのクロージャの数（wiringBody.closures）。
	closures int
}

// wiringBody は、配線の本体一つを書く間の状態。本体は、二度書く（body）: 一度目は、どの名前が読まれるかを知るためで、二度目が、出力。
type wiringBody struct {
	e *emitter
	o *ir.Op
	// read は、本体が読んだ名前（local.id）ごとの、最後に読んだ位置（reads の値。1 から）。reads は、ここまでに、名前を読んだ回数。
	// known は、一度目に分かった read（一度目の間は nil: どの名前も、読まれるものとして書く）。
	read  map[int]int
	reads int
	known map[int]int
	// scopes は、見えている名前（内側のブロックが、後ろ）。nextID は、次の local.id。
	scopes []map[string]*local
	nextID int
	// taken は、途中の値の名前 v<n> が避ける名前（Requirement.RUST_REQ8 の「名前」）。nextTemp は、次の n。
	taken    map[string]bool
	nextTemp int
	// states は、いまの文の前で読んだ状態（状態の FQN → 読んだ値の Rust の名前。同「状態の参照」）。pinned は、外側の match が、対象として
	// 読んだ状態: そのアームの中では、読み直さず、その値を使う。
	states map[string]string
	pinned map[string]string
	// avoid は、いま読む状態の値を使う、match のアームの中の、val と for の変数と、受けた例外の名前の Rust の名前（同「状態の参照」:
	// 読んだ値の名前は、これも避ける）。
	avoid map[string]bool
	// narrowings は、いま書いている match のアームの中での、対象の置き換え（外側のアームが、先。同「絞り込んだ値」）。
	narrowings []narrowing
	// where は、いま書いている値の位置（診断に書く）。
	where string
	// closures は、いま書いている位置を囲む、try のブロックのクロージャの数（Requirement.RUST_REQ8 の「例外を受ける文」）。
	closures int
	// hoisted は、いま書いている文（か、アームの本体の式）の、すぐ前に置く行: 受けた例外の値を受ける let（同「受けた例外の値」）。
	hoisted []string
}

// unimplemented は、まだ実装していない書き方の診断（位置は、その op）。
func (w *wiringBody) unimplemented(what string) {
	w.e.errorf(codeInternal, w.o.Name, "まだ実装していない: %s（op %s の配線の本体）", what, w.o.Name)
}

// internal は、検査を通った IR には来ないはずの形の診断。
func (w *wiringBody) internal(format string, args ...any) {
	w.e.errorf(codeInternal, w.o.Name, "op %s の配線の本体: %s（検査を通った IR には来ないはずの形）", w.o.Name, fmt.Sprintf(format, args...))
}

// body は、配線 o の本体（字下げは空白八つ。Requirement.RUST_REQ8 の「文」）。
func (e *emitter) body(o *ir.Op) string {
	first := &wiringBody{e: e, o: o}
	first.run()
	second := &wiringBody{e: e, o: o, known: first.read}
	return second.run()
}

// run は、本体を一度書く。本体が読まない引数は、頭に、引数の順に `let _ = &<引数>;`（同「名前」）。戻り値のない配線は、最後に `Ok(())`。
func (w *wiringBody) run() string {
	w.read = map[int]int{}
	w.taken = map[string]bool{}
	w.push()
	params := make([]*local, len(w.o.Params))
	for i, p := range w.o.Params {
		params[i] = w.declare(p.Name, p.Type)
	}
	ir.WalkStatements(w.o.Body.Statements, func(st ir.Statement) {
		switch s := st.(type) {
		case ir.ValStmt:
			w.taken[rustlang.Ident(s.Name)] = true
		case ir.ForStmt:
			w.taken[rustlang.Ident(s.Var)] = true
		case ir.TryStmt:
			w.taken[rustlang.Ident(s.Catch.Name)] = true
		}
		atoms := w.e.ownAtoms(st)
		if x, ok := ir.StatementExpr(st); ok {
			if mx, isMatch := x.(ir.MatchExpr); isMatch {
				for i := range mx.Match.Arms {
					atoms = append(atoms, armBodyAtoms(mx.Match.Arms[i].Body)...)
				}
			}
		}
		for _, state := range w.e.atomStates(atoms) {
			w.taken[rustlang.Ident(short(state))] = true
		}
	})
	lines, ends := w.block(w.o.Body.Statements)
	if !ends {
		if w.o.Returns != nil {
			w.unimplemented("return で終わらない、値を返す配線")
		}
		lines = append(lines, "Ok(())")
	}
	var head []string
	for _, p := range params {
		if !w.isRead(p) {
			head = append(head, "let _ = &"+p.rust+";")
		}
	}
	var b strings.Builder
	for _, line := range indent(append(head, lines...), "        ") {
		b.WriteString(line + "\n")
	}
	return b.String()
}

// indent は、行（中に改行を持つものを含む）の、すべての行の頭に、prefix を足す。
func indent(lines []string, prefix string) []string {
	out := make([]string, len(lines))
	for i, line := range lines {
		out[i] = prefix + strings.ReplaceAll(line, "\n", "\n"+prefix)
	}
	return out
}

func (w *wiringBody) push() { w.scopes = append(w.scopes, map[string]*local{}) }
func (w *wiringBody) pop()  { w.scopes = w.scopes[:len(w.scopes)-1] }

// declare は、名前 name（型 typ）を、いちばん内側のブロックに足す。
func (w *wiringBody) declare(name string, typ ir.Type) *local {
	l := &local{name: name, rust: rustlang.Ident(name), typ: typ, id: w.nextID, closures: w.closures}
	w.nextID++
	w.taken[l.rust] = true
	w.scopes[len(w.scopes)-1][name] = l
	return l
}

// findLocal は、見えている名前 name。なければ nil。
func (w *wiringBody) findLocal(name string) *local {
	for i := len(w.scopes) - 1; i >= 0; i-- {
		if l := w.scopes[i][name]; l != nil {
			return l
		}
	}
	return nil
}

// lookupLocal は、見えている名前 name。なければ、診断を足して nil。
func (w *wiringBody) lookupLocal(name string) *local {
	l := w.findLocal(name)
	if l == nil {
		w.internal("名前 %s が、見えていない", name)
	}
	return l
}

// isRead は、名前 l が、本体のどこかで読まれるか（一度目の間は、いつも真）。
func (w *wiringBody) isRead(l *local) bool { return w.known == nil || w.known[l.id] > 0 }

// use は、名前（local.id か、narrowing.id）id を、いまの位置で読んだことを、覚える。
func (w *wiringBody) use(id int) {
	w.reads++
	w.read[id] = w.reads
}

// isReadAfter は、名前 l が、位置 mark（そのときの wiringBody.reads）より後ろで読まれるか（一度目の間は、いつも真）。
func (w *wiringBody) isReadAfter(l *local, mark int) bool {
	return w.known == nil || w.known[l.id] > mark
}

// temp は、次の、途中の値の名前 v<n>（Requirement.RUST_REQ8 の「名前」: 本体に現れる順に、0 から。引数、val、for の変数、受けた例外の
// 名前、状態を読んだ値の名前は、飛ばす）。release は、使わなかった名前を返す関数。
func (w *wiringBody) temp() (name string, release func()) {
	before := w.nextTemp
	for {
		name = fmt.Sprintf("v%d", w.nextTemp)
		w.nextTemp++
		if !w.taken[name] {
			break
		}
	}
	return name, func() { w.nextTemp = before }
}

// block は、文の並び stmts の行（字下げなし。中のブロックは、空白四つずつ）。ends は、最後の文が、メソッドを終える文（return か、
// 「返らない」呼び出し）か。
func (w *wiringBody) block(stmts []ir.Statement) (lines []string, ends bool) {
	for _, st := range stmts {
		var out []string
		out, ends = w.statement(st)
		lines = append(lines, out...)
	}
	return lines, ends
}

// nested は、中のブロックの文の並び stmts の行（空白四つ、字下げする）。中で宣言した名前は、外から見えない。
func (w *wiringBody) nested(stmts []ir.Statement) []string {
	w.push()
	lines, _ := w.block(stmts)
	w.pop()
	return indent(lines, "    ")
}

// statement は、文 st の行（Requirement.RUST_REQ8 の「文」の表）。使う状態は、文の前で読む（同「状態の参照」）。文が読む、受けた例外の
// 値の let は、その後ろで、文の前（同「受けた例外の値」）。
func (w *wiringBody) statement(st ir.Statement) (lines []string, ends bool) {
	reads := w.readStates(st)
	var own []string
	lets := w.hoisting(func() { own, ends = w.statementLines(st) })
	return append(append(reads, lets...), own...), ends
}

// hoisting は、fn が書く間に、すぐ前に置くことになった行（wiringBody.hoisted）。
func (w *wiringBody) hoisting(fn func()) []string {
	held := w.hoisted
	w.hoisted = nil
	fn()
	lines := w.hoisted
	w.hoisted = held
	return lines
}

// statementLines は、文 st そのものの行（使う状態を読む行と、受けた例外の値の let は、statement が、前に置く）。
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

// expr は、式 x（呼び出しか、値）を、型 to の位置に置く式。arm は、その位置が、union に入れる位置なら、そのアーム。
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

// ownAtoms は、文 st そのものが持つ値（中のブロックの文の値と、match のアームの本体の値は、含まない）。match を持つ文は、その対象
// （matchSubject）。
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

// atomStates は、値 atoms が読む状態の FQN（現れる順。同じ状態は、一度）。値を使わない式（detachedPath）の状態は、読まない。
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

// readStates は、文 st が使う状態を読む行（readAtoms）。
// 文が match を持つなら、読んだ値は、アームの中でも使う: 名前は、アームの中の val と for の変数と、受けた例外の名前も避ける。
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

// declaredNames は、文の並び stmts（中のブロックを含む）が宣言する、val と for の変数と、受けた例外の名前（catch (e) の e）の
// Rust の名前を、into に足す。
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

// readAtoms は、値 atoms が使う状態を読む行（Requirement.RUST_REQ8 の「状態の参照」）: 状態ごとに `let <名前> = self.<状態の引数名>.get()?;`。
// 名前は、状態の名前の、関数の形（予約語なら末尾に _）。引数か、見えている val・for の変数・受けた例外の名前と当たれば、当たらなくなるまで、
// 末尾に _ を足す。読んだ値を使うアームの中の名前（avoid）も、同じに避ける。外側の match が、対象として読んだ状態（pinned）は、
// 読み直さない。
func (w *wiringBody) readAtoms(atoms []ir.Atom) []string {
	w.states = map[string]string{}
	for state, name := range w.pinned {
		w.states[state] = name
	}
	var lines []string
	for _, state := range w.e.atomStates(atoms) {
		if _, read := w.states[state]; read {
			continue
		}
		var u *unit
		for _, x := range w.e.units {
			if x.state != nil && x.state.Name == state {
				u = x
			}
		}
		if u == nil {
			w.internal("状態 %s の単位が、名前空間 %s にない", state, w.e.view.Viewer)
			continue
		}
		name := rustlang.Ident(short(state))
		for w.visible(name) || w.avoid[name] {
			name += "_"
		}
		w.states[state] = name
		lines = append(lines, "let "+name+" = self."+u.param+".get()?;")
	}
	return lines
}

// visible は、Rust の名前 name の、引数か val か for の変数か、受けた例外の名前が、見えているか。
func (w *wiringBody) visible(name string) bool {
	for _, scope := range w.scopes {
		for _, l := range scope {
			if l.rust == name {
				return true
			}
		}
	}
	return false
}

// emitted は、op fqn が、この出力の op（N の op）か。
func (e *emitter) emitted(fqn string) bool {
	for _, o := range e.ops {
		if o.Name == fqn {
			return true
		}
	}
	return false
}

// noForm は、型を unknown にそろえる式（alignsToUnknown）の診断（RUST_REQ22）。
func (w *wiringBody) noForm(from, to ir.Type) {
	w.e.errorf(codeNoForm, w.o.Name, "op %s の配線の本体が、型を unknown にそろえる式を持つ（%s: %s を %s に）。トランスパイラ rust は、まだ、その Rust の形を持たない", w.o.Name, w.where, displayOrVoid(from), displayOrVoid(to))
}

func displayOrVoid(t ir.Type) string {
	if t == nil {
		return "（値なし）"
	}
	return typeDisplay(t)
}

// alignsToUnknown は、型 from の値を、型 to の位置に渡すことが、型を unknown にそろえる式か（Requirement.RUST_REQ22。`T[]` → `unknown[]`、
// `T?` → `unknown?` を含む）: 当てはめる型 to から、optional と array を外した先が unknown で、値の型 from から、同じに外した先（to の
// optional は、from が optional のときだけ、一緒に外す。to の array は、from も array のときだけ、外せる）が unknown でない。
func alignsToUnknown(from, to ir.Type) bool {
	if from == nil || to == nil {
		return false
	}
	for {
		from, to = stripCase(from), stripCase(to)
		if o, ok := to.(ir.OptionalType); ok {
			to = o.Of
			if fo, ok := from.(ir.OptionalType); ok {
				from = fo.Of
			}
			continue
		}
		ta, toArray := to.(ir.ArrayType)
		fa, fromArray := from.(ir.ArrayType)
		if toArray && fromArray {
			from, to = fa.Of, ta.Of
			continue
		}
		break
	}
	return isUnknown(to) && !isUnknown(from)
}

func isUnknown(t ir.Type) bool {
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreUnknown
}

// returnType は、呼び出しの結果の型 t（なければ、戻り値のないこと）の Rust の型。
func (e *emitter) returnType(t ir.Type, at string) string {
	if t == nil {
		return "()"
	}
	return e.rustType(t, at)
}

// call は、呼び出し c の式（`?` を付ける前。Requirement.RUST_REQ8 の「呼び出し」）と、その結果の型（戻り値がなければ nil）。never は、
// 「返らない」呼び出し（never を返す op）。書けなければ、診断を足して、ok は偽。
func (w *wiringBody) call(c *ir.Call) (expr string, returns ir.Type, never, ok bool) {
	e := w.e
	if len(c.Bound) > 0 {
		w.unimplemented("bind で埋まる位置を持つ呼び出し")
		return "", nil, false, false
	}
	var target string
	var params []ir.OpParam
	switch callee := c.Callee.(type) {
	case ir.OpCallee:
		op, isOp := ir.As[ir.Op](e.lookup(callee.Op))
		if !isOp {
			w.internal("呼ぶ op %s の宣言がない", callee.Op)
			return "", nil, false, false
		}
		target = "self." + rustlang.Ident(short(op.Name))
		if m := e.declNS[callee.Op]; m != e.view.Viewer {
			// 別の名前空間の op は、その口 <M>Ops を通して呼ぶ
			d := e.depOf[m]
			if d == nil {
				e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s の名前空間 %s の口がない（生成器の不具合）", w.o.Name, callee.Op, m)
				return "", nil, false, false
			}
			target = "self." + d.param + "." + rustlang.Ident(short(op.Name))
		} else if !e.emitted(op.Name) {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s が、N の op にない（生成器の不具合）", w.o.Name, callee.Op)
			return "", nil, false, false
		}
		params, returns, never = op.Params, op.Returns, ir.IsNever(op.Returns)
	case ir.ReadCallee:
		r, isRead := ir.As[ir.Read](e.lookup(callee.Read))
		u := e.unitOf[callee.Read]
		if !isRead || u == nil {
			w.internal("呼ぶ read %s の、状態の単位が、名前空間 %s にない", callee.Read, e.view.Viewer)
			return "", nil, false, false
		}
		target, params, returns = "self."+u.param+"."+rustlang.Ident(short(r.Name)), r.Params, r.Returns
	case ir.EffectCallee:
		switch x := callee.Effect.(type) {
		case ir.NamedEffect:
			fx, isEffect := ir.As[ir.Effect](e.lookup(x.Effect))
			u := e.unitOf[x.Effect]
			if !isEffect || u == nil {
				w.internal("呼ぶ効果 %s の、宛先の単位が、名前空間 %s にない", x.Effect, e.view.Viewer)
				return "", nil, false, false
			}
			target, params = "self."+u.param+"."+rustlang.Ident(short(fx.Name)), fx.Params
		case ir.DirectEffect:
			// 直に呼ぶ組み込みの効果は、状態の単位の、形で決まる命令
			u := e.stateUnit(x.State)
			if u == nil {
				w.internal("直に呼ぶ組み込みの効果 %s の、状態の単位が、名前空間 %s にない", ir.Text(callee.Effect), e.view.Viewer)
				return "", nil, false, false
			}
			target, params = "self."+u.param+"."+ir.Text(x.Operation), directParams(u.state, x.Operation)
		}
	default:
		w.unimplemented("本体のあるデコレータの中の、包んだ関数の呼び出し")
		return "", nil, false, false
	}
	// 引数は、呼ぶ先の引数の順に、`&<値>`。渡されていない省略可能な引数は `&None`
	args := make([]string, 0, len(params))
	for _, p := range params {
		var arg *ir.CallArg
		for i := range c.Args {
			if c.Args[i].Param == p.Name {
				arg = &c.Args[i]
			}
		}
		if arg == nil {
			args = append(args, "&None")
			continue
		}
		w.where = "引数 " + p.Name
		args = append(args, w.argument(arg.Value, p.Type, arg.Arm))
	}
	return target + "(" + strings.Join(args, ", ") + ")", returns, never, true
}

// stateUnit は、基底の状態 fqn の単位。N になければ nil。
func (e *emitter) stateUnit(fqn string) *unit {
	for _, u := range e.units {
		if u.state != nil && u.state.Name == fqn {
			return u
		}
	}
	return nil
}

// directParams は、状態 st の、形で決まる命令 op の引数（main/spec/check.hozo「直に呼ぶ組み込みの効果」の表）: 値を取る操作は、状態の
// 要素の型の value 一つ。nullable の delete は、なし。
func directParams(st *ir.State, op ir.Operation) []ir.OpParam {
	if op == ir.OpDelete && st.Shape == ir.StateNullable {
		return nil
	}
	return []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
}
