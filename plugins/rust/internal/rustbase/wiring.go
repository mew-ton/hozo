package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// wiring.rs の生成（配線の文と制御フロー: RUST_REQ8 / RUST_REQ22）。

func (e *emitter) genWiring() string {
	var methods []string
	for _, o := range e.ops {
		if e.place(o) != placeWiring {
			continue
		}
		if len(e.seamsOf(o)) > 0 {
			// 継ぎ目付き配線は `<op>_body` として出し、外側は ops.rs 側で出す（RUST_REQ10）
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

type local struct {
	name string  // 仕様の名前
	rust string  // Rust の名前
	typ  ir.Type // 仕様の型（受けた例外の名前は、値でないので nil）
	id   int     // 本体の中で、宣言した順の番号（引数が先）
	// closures は宣言位置を囲む try クロージャ数。
	closures int
}

// wiringBody は配線本体の 2 パス生成器（1 パス目で変数参照位置を集め、2 パス目で未使用抑制等を確定して出力する）。
type wiringBody struct {
	e *emitter
	o *ir.Op
	// read は local.id → 最終参照位置、known は 1 パス目の結果（1 パス目中は nil で全変数既読扱い）。
	read   map[int]int
	reads  int
	known  map[int]int
	scopes []map[string]*local
	nextID int
	// taken は一時変数 `v<n>` が避ける識別子集合（RUST_REQ8）。
	taken    map[string]bool
	nextTemp int
	// states は現在の文の直前で読んだ状態、pinned は外側 match で既読のため再読しない状態。
	states map[string]string
	pinned map[string]string
	// avoid は状態読み出し変数名が衝突を避けるべき match アーム内の宣言名。
	avoid      map[string]bool
	narrowings []narrowing
	where      string
	closures   int
	// hoisted は現在の文・式の直前へ巻き上げる行（受けた例外フィールド参照の let）。
	hoisted []string
}

func (w *wiringBody) unimplemented(what string) {
	w.e.errorf(codeInternal, w.o.Name, "まだ実装していない: %s（op %s の配線の本体）", what, w.o.Name)
}

func (w *wiringBody) internal(format string, args ...any) {
	w.e.errorf(codeInternal, w.o.Name, "op %s の配線の本体: %s（検査を通った IR には来ないはずの形）", w.o.Name, fmt.Sprintf(format, args...))
}

func (e *emitter) body(o *ir.Op) string {
	first := &wiringBody{e: e, o: o}
	first.run()
	second := &wiringBody{e: e, o: o, known: first.read}
	return second.run()
}

// run は本体を 1 パス出力する（未使用引数に `let _ = &arg;`、void 配線末尾に `Ok(())`）。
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

func indent(lines []string, prefix string) []string {
	out := make([]string, len(lines))
	for i, line := range lines {
		out[i] = prefix + strings.ReplaceAll(line, "\n", "\n"+prefix)
	}
	return out
}

func (w *wiringBody) push() { w.scopes = append(w.scopes, map[string]*local{}) }
func (w *wiringBody) pop()  { w.scopes = w.scopes[:len(w.scopes)-1] }

func (w *wiringBody) declare(name string, typ ir.Type) *local {
	l := &local{name: name, rust: rustlang.Ident(name), typ: typ, id: w.nextID, closures: w.closures}
	w.nextID++
	w.taken[l.rust] = true
	w.scopes[len(w.scopes)-1][name] = l
	return l
}

func (w *wiringBody) findLocal(name string) *local {
	for i := len(w.scopes) - 1; i >= 0; i-- {
		if l := w.scopes[i][name]; l != nil {
			return l
		}
	}
	return nil
}

func (w *wiringBody) lookupLocal(name string) *local {
	l := w.findLocal(name)
	if l == nil {
		w.internal("名前 %s が、見えていない", name)
	}
	return l
}

func (w *wiringBody) isRead(l *local) bool { return w.known == nil || w.known[l.id] > 0 }

func (w *wiringBody) use(id int) {
	w.reads++
	w.read[id] = w.reads
}

func (w *wiringBody) isReadAfter(l *local, mark int) bool {
	return w.known == nil || w.known[l.id] > mark
}

// temp は未使用の一時変数名 `v<n>` と返却用 release 関数を返す（RUST_REQ8）。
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

func (w *wiringBody) block(stmts []ir.Statement) (lines []string, ends bool) {
	for _, st := range stmts {
		var out []string
		out, ends = w.statement(st)
		lines = append(lines, out...)
	}
	return lines, ends
}

func (w *wiringBody) nested(stmts []ir.Statement) []string {
	w.push()
	lines, _ := w.block(stmts)
	w.pop()
	return indent(lines, "    ")
}

// statement は状態読み出し・巻き上げ let・文本体を順に出力する（RUST_REQ8）。
func (w *wiringBody) statement(st ir.Statement) (lines []string, ends bool) {
	reads := w.readStates(st)
	var own []string
	lets := w.hoisting(func() { own, ends = w.statementLines(st) })
	return append(append(reads, lets...), own...), ends
}

func (w *wiringBody) hoisting(fn func()) []string {
	held := w.hoisted
	w.hoisted = nil
	fn()
	lines := w.hoisted
	w.hoisted = held
	return lines
}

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

// readAtoms は未読・非 pinned の状態を `let <name> = self.<state>.get()?;` で読み出す（RUST_REQ8）。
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

func (e *emitter) emitted(fqn string) bool {
	for _, o := range e.ops {
		if o.Name == fqn {
			return true
		}
	}
	return false
}

func (w *wiringBody) noForm(from, to ir.Type) {
	w.e.errorf(codeNoForm, w.o.Name, "op %s の配線の本体が、型を unknown にそろえる式を持つ（%s: %s を %s に）。トランスパイラ rust は、まだ、その Rust の形を持たない", w.o.Name, w.where, displayOrVoid(from), displayOrVoid(to))
}

func displayOrVoid(t ir.Type) string {
	if t == nil {
		return "（値なし）"
	}
	return typeDisplay(t)
}

// alignsToUnknown は非 unknown 型を unknown（およびその optional / array）へ渡す式か判定する（RUST_REQ22）。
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

func (e *emitter) returnType(t ir.Type, at string) string {
	if t == nil {
		return "()"
	}
	return e.rustType(t, at)
}

// call は `?` 付与前の呼び出し式と戻り型・非復帰フラグを返す（RUST_REQ8）。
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

func (e *emitter) stateUnit(fqn string) *unit {
	for _, u := range e.units {
		if u.state != nil && u.state.Name == fqn {
			return u
		}
	}
	return nil
}

func directParams(st *ir.State, op ir.Operation) []ir.OpParam {
	if op == ir.OpDelete && st.Shape == ir.StateNullable {
		return nil
	}
	return []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
}
