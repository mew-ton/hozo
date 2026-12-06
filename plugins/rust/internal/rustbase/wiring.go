package rustbase

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは wiring.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ8）: `impl Impl` 一つに、単位の対象の配線の本体を、
// 宣言順に。実装しているのは、文が、呼び出しの文（`<呼び出し>?;`）と、型をそろえる必要のない `return <呼び出し>;` だけで、呼ぶ先が、
// 同じ名前空間の op（葉でも配線でも。「返らない」呼び出しを除く）、read、宣言した効果で、引数が、その配線の引数の名前だけの本体。ほかの書き方は、まだ実装していない（body が、
// コード RUST-INTERNAL で断る。try と、型を unknown にそろえる式は、RUST_REQ22）。

// genWiring は wiring.rs の本体。単位の対象の配線がなければ ""。
func (e *emitter) genWiring() string {
	var methods []string
	for _, o := range e.ops {
		if e.place(o) != placeWiring {
			continue
		}
		if len(e.seamsOf(o)) > 0 {
			// 継ぎ目を持つ配線は、中身のメソッド `<op>_body`（Requirement.RUST_REQ10 の「中身」）。外側は、ops.rs
			methods = append(methods, doc(bodyMethod(o)+" は op "+o.Name+" の中身（配線の本体）。外側の "+ident(short(o.Name))+" が、継ぎ目を通して呼ぶ。", "    ")+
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

// wiringBody は、配線の本体一つを書く間の状態。
type wiringBody struct {
	e    *emitter
	o    *ir.Op
	read map[string]bool // 本体が読んだ引数（仕様の名前）
}

// unimplemented は、まだ実装していない書き方の診断（位置は、その op）。
func (w *wiringBody) unimplemented(what string) {
	w.e.errorf(codeInternal, w.o.Name, "まだ実装していない: %s（op %s の配線の本体）", what, w.o.Name)
}

// body は、配線 o の本体（字下げは空白八つ。Requirement.RUST_REQ8 の「文」）。本体が読まない引数は、頭に、引数の順に `let _ = &<引数>;`
// （同「名前」）。戻り値のない配線は、最後に `Ok(())`。
func (e *emitter) body(o *ir.Op) string {
	w := &wiringBody{e: e, o: o, read: map[string]bool{}}
	var lines []string
	returned := false
	for _, st := range o.Body.Statements {
		switch s := st.(type) {
		case ir.CallStmt:
			if call, _, ok := w.call(&s.Call); ok {
				lines = append(lines, call+"?;")
			}
		case ir.ReturnStmt:
			returned = true
			x, isCall := s.Expr.(ir.CallExpr)
			if !isCall {
				w.unimplemented("値か match を返す return")
				continue
			}
			if s.Arm != nil {
				w.unimplemented("union に入れる値（return）")
				continue
			}
			call, returns, ok := w.call(&x.Call)
			if !ok {
				continue
			}
			if e.opReturn(o) != e.returnType(returns, o.Name) {
				w.align(returns, o.Returns, "return の呼び出しの結果")
				continue
			}
			lines = append(lines, "return "+call+";")
		case ir.TryStmt:
			e.errorf(codeNoForm, o.Name, "op %s の配線の本体が、try { … } catch を持つ。トランスパイラ rust は、まだ、その Rust の形を持たない", o.Name)
		default:
			w.unimplemented(stmtKind(st))
		}
	}
	if !returned {
		if o.Returns != nil {
			w.unimplemented("return で終わらない、値を返す配線")
		}
		lines = append(lines, "Ok(())")
	}
	var head []string
	for _, p := range o.Params {
		if !w.read[p.Name] {
			head = append(head, "let _ = &"+ident(p.Name)+";")
		}
	}
	var b strings.Builder
	for _, line := range append(head, lines...) {
		b.WriteString("        " + line + "\n")
	}
	return b.String()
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

// stmtKind は、まだ実装していない文 st の、呼び名（Requirement.RUST_REQ8 の「文」の表の言葉）。
func stmtKind(st ir.Statement) string {
	switch st.(type) {
	case ir.ValStmt:
		return "val の文"
	case ir.AssignStmt:
		return "値を入れる文"
	case ir.CollectStmt:
		return "集める文"
	case ir.MatchStmt:
		return "match の文"
	case ir.DisjointStmt:
		return "disjoint の文"
	case ir.ForStmt:
		return "for の文"
	case ir.ThrowStmt:
		return "throw の文"
	}
	return fmt.Sprintf("配線の文 %T", st)
}

// align は、型をそろえる必要がある位置（型 from の値を、型 to の位置に渡す。型がなければ、戻り値のないこと）の診断: 型を unknown に
// そろえる式（alignsToUnknown）なら、RUST_REQ22。そうでなければ、まだ実装していない。
func (w *wiringBody) align(from, to ir.Type, where string) {
	if alignsToUnknown(from, to) {
		w.e.errorf(codeNoForm, w.o.Name, "op %s の配線の本体が、型を unknown にそろえる式を持つ（%s: %s を %s に）。トランスパイラ rust は、まだ、その Rust の形を持たない", w.o.Name, where, displayOrVoid(from), displayOrVoid(to))
		return
	}
	w.unimplemented("型をそろえる式（" + where + ": " + displayOrVoid(from) + " を " + displayOrVoid(to) + " に）")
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

// call は、呼び出し c の式（`?` を付ける前。Requirement.RUST_REQ8 の「呼び出し」）と、その結果の型（戻り値がなければ nil）。書けなければ、
// 診断を足して、ok は偽。
func (w *wiringBody) call(c *ir.Call) (expr string, returns ir.Type, ok bool) {
	e := w.e
	if len(c.Bound) > 0 {
		w.unimplemented("bind で埋まる位置を持つ呼び出し")
		return "", nil, false
	}
	var target string
	var params []ir.OpParam
	switch callee := c.Callee.(type) {
	case ir.OpCallee:
		if e.declNS[callee.Op] != e.view.Viewer {
			w.unimplemented("別の名前空間の op " + callee.Op + " の呼び出し（<M>Ops）")
			return "", nil, false
		}
		op, isOp := ir.As[ir.Op](e.lookup(callee.Op))
		if !isOp {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s の宣言がない（検査を通った IR には来ないはずの形）", w.o.Name, callee.Op)
			return "", nil, false
		}
		if ir.IsNever(op.Returns) {
			w.unimplemented("「返らない」呼び出し（never を返す op " + callee.Op + "）")
			return "", nil, false
		}
		if !e.emitted(op.Name) {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s が、N の op にない（生成器の不具合）", w.o.Name, callee.Op)
			return "", nil, false
		}
		target, params, returns = "self."+ident(short(op.Name)), op.Params, op.Returns
	case ir.ReadCallee:
		r, isRead := ir.As[ir.Read](e.lookup(callee.Read))
		u := e.unitOf[callee.Read]
		if !isRead || u == nil {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ read %s の、状態の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", w.o.Name, callee.Read, e.view.Viewer)
			return "", nil, false
		}
		target, params, returns = "self."+u.param+"."+ident(short(r.Name)), r.Params, r.Returns
	case ir.EffectCallee:
		named, isNamed := callee.Effect.(ir.NamedEffect)
		if !isNamed {
			w.unimplemented("直に呼ぶ組み込みの効果 " + ir.Text(callee.Effect) + "（形で決まる命令）")
			return "", nil, false
		}
		x, isEffect := ir.As[ir.Effect](e.lookup(named.Effect))
		u := e.unitOf[named.Effect]
		if !isEffect || u == nil {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ効果 %s の、宛先の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", w.o.Name, named.Effect, e.view.Viewer)
			return "", nil, false
		}
		target, params, returns = "self."+u.param+"."+ident(short(x.Name)), x.Params, nil
	default:
		w.unimplemented("本体のあるデコレータの中の、包んだ関数の呼び出し")
		return "", nil, false
	}
	// 引数は、呼ぶ先の引数の順に、`&<値>`。渡されていない省略可能な引数は `&None`
	args := make([]string, 0, len(params))
	ok = true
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
		if arg.Arm != nil {
			w.unimplemented("union に入れる値（引数 " + p.Name + "）")
			ok = false
			continue
		}
		name, isName := arg.Value.(ir.NameAtom)
		if !isName || len(name.Path) != 1 {
			w.unimplemented("引数 " + p.Name + " の値（配線の引数の名前そのものでない値）")
			ok = false
			continue
		}
		var from ir.Type
		found := false
		for _, own := range w.o.Params {
			if own.Name == name.Path[0] {
				from, found = own.Type, true
			}
		}
		if !found {
			w.unimplemented("引数 " + p.Name + " の値（配線の引数でない名前 " + name.Path[0] + ": val か for の変数）")
			ok = false
			continue
		}
		w.read[name.Path[0]] = true
		if e.rustType(from, w.o.Name) != e.rustType(p.Type, w.o.Name) {
			w.align(from, p.Type, "引数 "+p.Name)
			ok = false
			continue
		}
		args = append(args, "&"+ident(name.Path[0]))
	}
	return target + "(" + strings.Join(args, ", ") + ")", returns, ok
}
