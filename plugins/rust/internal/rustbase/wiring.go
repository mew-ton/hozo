package rustbase

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは wiring.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ8）: `impl Impl` 一つに、単位の対象の配線の本体を、
// 宣言順に。実装しているのは、文が、呼び出しの文（`<呼び出し>?;`）と、型をそろえる必要のない `return <呼び出し>;` だけで、呼ぶ先が、
// 同じ名前空間の op、read、宣言した効果で、引数が、その配線の引数の名前だけの本体。ほかの書き方は、まだ実装していない（body が、
// コード RUST-INTERNAL で断る。try と、型を unknown にそろえる式は、RUST_REQ22）。

// genWiring は wiring.rs の本体。単位の対象の配線がなければ ""。
func (e *emitter) genWiring() string {
	var methods []string
	for _, o := range e.ops {
		if o.Body == nil {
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
			if got, want := e.opReturn(o), returns; got != want {
				w.align(want, got, o.Returns, "return の呼び出しの結果")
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

// align は、型をそろえる必要がある位置（Rust の型 from の値を、Rust の型 to の位置に渡す）の診断: 当てはめる型 target が unknown を含めば、
// RUST_REQ22（型を unknown にそろえる式）。そうでなければ、まだ実装していない。
func (w *wiringBody) align(from, to string, target ir.Type, where string) {
	if strings.Contains(to, coreTypes[ir.CoreUnknown]) && !strings.Contains(from, coreTypes[ir.CoreUnknown]) {
		w.e.errorf(codeNoForm, w.o.Name, "op %s の配線の本体が、型を unknown にそろえる式を持つ（%s: %s）。トランスパイラ rust は、まだ、その Rust の形を持たない", w.o.Name, where, typeDisplay(target))
		return
	}
	w.unimplemented("型をそろえる式（" + where + ": Rust の型 " + from + " を " + to + " に）")
}

// call は、呼び出し c の式（`?` を付ける前。Requirement.RUST_REQ8 の「呼び出し」）と、その結果の Rust の型。書けなければ、診断を足して、
// ok は偽。
func (w *wiringBody) call(c *ir.Call) (expr, returns string, ok bool) {
	e := w.e
	if len(c.Bound) > 0 {
		w.unimplemented("bind で埋まる位置を持つ呼び出し")
		return "", "", false
	}
	var target string
	var params []ir.OpParam
	switch callee := c.Callee.(type) {
	case ir.OpCallee:
		if e.declNS[callee.Op] != e.view.Viewer {
			w.unimplemented("別の名前空間の op " + callee.Op + " の呼び出し（<M>Ops）")
			return "", "", false
		}
		op, isOp := ir.As[ir.Op](e.lookup(callee.Op))
		if !isOp {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s の宣言がない（検査を通った IR には来ないはずの形）", w.o.Name, callee.Op)
			return "", "", false
		}
		if ir.IsNever(op.Returns) {
			w.unimplemented("「返らない」呼び出し（never を返す op " + callee.Op + "）")
			return "", "", false
		}
		target, params, returns = "self."+ident(short(op.Name)), op.Params, e.opReturn(op)
	case ir.ReadCallee:
		r, isRead := ir.As[ir.Read](e.lookup(callee.Read))
		u := e.unitOf[callee.Read]
		if !isRead || u == nil {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ read %s の、状態の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", w.o.Name, callee.Read, e.view.Viewer)
			return "", "", false
		}
		target, params, returns = "self."+u.param+"."+ident(short(r.Name)), r.Params, e.rustType(r.Returns, r.Name)
	case ir.EffectCallee:
		named, isNamed := callee.Effect.(ir.NamedEffect)
		if !isNamed {
			w.unimplemented("直に呼ぶ組み込みの効果 " + ir.Text(callee.Effect) + "（形で決まる命令）")
			return "", "", false
		}
		x, isEffect := ir.As[ir.Effect](e.lookup(named.Effect))
		u := e.unitOf[named.Effect]
		if !isEffect || u == nil {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ効果 %s の、宛先の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", w.o.Name, named.Effect, e.view.Viewer)
			return "", "", false
		}
		target, params, returns = "self."+u.param+"."+ident(short(x.Name)), x.Params, "()"
	default:
		w.unimplemented("本体のあるデコレータの中の、包んだ関数の呼び出し")
		return "", "", false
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
			e.errorf(codeInternal, w.o.Name, "op %s の配線の本体が読む名前 %s が、引数にない（検査を通った IR には来ないはずの形）", w.o.Name, name.Path[0])
			ok = false
			continue
		}
		w.read[name.Path[0]] = true
		if got, want := e.rustType(from, w.o.Name), e.rustType(p.Type, w.o.Name); got != want {
			w.align(got, want, p.Type, "引数 "+p.Name)
			ok = false
			continue
		}
		args = append(args, "&"+ident(name.Path[0]))
	}
	return target + "(" + strings.Join(args, ", ") + ")", returns, ok
}
