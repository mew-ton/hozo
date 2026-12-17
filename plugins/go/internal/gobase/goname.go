package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkGoNames は plugins/go/spec/go.hozo の Requirement.GO_REQ24: 名前空間 N の仕様が、Go の名前を作る位置に、Go の名前にならない名前を
// 持てば、断る。
//
//   - 公開の名前を作る位置（同じ要求の表）の名前が、英字で始まらない（`_` で始まる）: 先頭を大文字にしても、Go が、パッケージの外に
//     見せる名前にならない（決定 GO_ADR10）。
//   - 単位の対象の配線と、単位の対象の op に付けた、本体のあるデコレータの本体の、val、for、catch の変数の名前が `_` だけ: Go では、
//     値を束ねない名前（決定 GO_ADR10）。
//
// 診断は、宣言順。配線とデコレータの本体が呼ぶ、別の名前空間と、その op は、最初に呼ぶ op に、一度だけ。本体のあるデコレータの本体の
// 中のものは、そのデコレータを付けた、最初の op に、一度だけ。
func (e *emitter) checkGoNames() {
	// public は、宣言 d の、位置 what（「の名前」「のフィールド x 」のように、宣言の名前に続ける言い方）の名前 name を見る
	public := func(d ir.Decl, what, name string) {
		if strings.HasPrefix(name, "_") {
			e.errorf(codeNoGoName, ir.Base(d).Name, "%s %s%sは、英字で始まらない（Go の公開の名前を作れない）", ir.KindOf(d), ir.Base(d).Name, what)
		}
	}
	declName := func(d ir.Decl) { public(d, " の名前", short(ir.Base(d).Name)) }
	params := func(d ir.Decl, ps []ir.OpParam) {
		for _, p := range ps {
			public(d, " の引数 "+p.Name+" ", p.Name)
		}
	}
	seams := map[string][]string{} // op の FQN → 継ぎ目を持つデコレータ（付けた順）
	for _, sm := range e.shape.Seams {
		seams[sm.Op] = append(seams[sm.Op], sm.Decorator)
	}
	called := map[string]bool{} // もう見た、呼ぶ先の名前空間と op
	bodied := map[string]bool{} // もう本体を見た、本体のあるデコレータ
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDecl(d) {
				continue // 見る側のために合成した model は、出さない
			}
			if x.SynthesizedFrom == nil {
				declName(d) // その場で書いた model の名前は、持ち主の宣言の名前で見る
			}
			for _, fd := range x.Fields {
				if isLiteralType(fd.Type) {
					continue // リテラルの型のフィールドは、構造体に項目を持たない
				}
				public(d, " のフィールド "+fd.Name+" ", fd.Name)
			}
		case ir.Union:
			if x.Variant == ir.UnionArms {
				declName(d)
			}
		case ir.Scalar, ir.Ambient, ir.State:
			declName(d)
		case ir.Exception:
			declName(d)
			params(d, x.Params)
		case ir.Read:
			declName(d)
			params(d, x.Params)
		case ir.Effect:
			declName(d)
			params(d, x.Params)
		case ir.Classify:
			if x.DecidedBy != ir.DecidedPredicate {
				continue // 型で決まる分類と、対象のない分類は、Go の名前にならない
			}
			declName(d)
			for _, cs := range x.Cases {
				if cs.Name == ir.Val(x.Absent) {
					continue // ない側のケースは、述語を持たない
				}
				public(d, " のケース "+cs.Name+" ", cs.Name)
			}
		case ir.Op:
			declName(d)
			params(d, x.Params)
			if !e.inUnit(&x) {
				continue
			}
			if x.Body != nil {
				e.checkBodyNames(d, " の", "配線", x.Body.Statements, called, public)
			}
			for _, dec := range seams[x.Name] {
				// 見るのは、FQN の先頭のセグメント: 名前空間の中のデコレータなら、名前空間の名前。外のデコレータなら、デコレータの名前
				what := " の継ぎ目のデコレータ " + dec + " の名前"
				if strings.Contains(dec, ".") {
					what = " の継ぎ目のデコレータ " + dec + " の名前空間の名前"
				}
				public(d, what, dec)
			}
			for _, app := range x.Decorators {
				dec, ok := golang.OpDecorator(e.p, app.Decorator)
				if !ok || dec.Body == nil || bodied[dec.Name] {
					continue
				}
				bodied[dec.Name] = true
				e.checkBodyNames(d, " に付けたデコレータ "+dec.Name+" の", "本体", dec.Body.Statements, called, public)
			}
		}
	}
}

// checkBodyNames は checkGoNames のうち、単位の対象の op の配線か、その op に付けた、本体のあるデコレータの本体（文の並び stmts）の中:
// 呼ぶ、別の名前空間の名前（口のインターフェース <M>Ops を作る。見るのは、先頭のセグメント）と、その op の名前（口のメソッド）、val、
// for、catch の変数。d は、その op。where は、op の名前に続ける言い方（「 の」「 に付けたデコレータ D の」）、body は「配線」か「本体」。
func (e *emitter) checkBodyNames(d ir.Decl, where, body string, stmts []ir.Statement, called map[string]bool, public func(d ir.Decl, what, name string)) {
	blank := func(what, name string) {
		if name == "_" {
			e.errorf(codeNoGoName, ir.Base(d).Name, "op %s%s%s _ は、Go では、値を束ねない名前（後ろから読めない）", ir.Base(d).Name, where, what)
		}
	}
	var all []ir.Statement
	ir.WalkStatements(stmts, func(st ir.Statement) { all = append(all, st) })
	for _, st := range all {
		eachCallIn(st, func(c *ir.Call) {
			callee := e.op(c.CalledOp())
			if callee == nil {
				return
			}
			m := e.declNS[callee.Name]
			if m == e.view.Viewer {
				return
			}
			if !called[m] {
				called[m] = true
				public(d, where+body+"が呼ぶ名前空間 "+m+" の名前", m)
			}
			if !called[callee.Name] {
				called[callee.Name] = true
				public(d, where+body+"が呼ぶ op "+callee.Name+" の名前", short(callee.Name))
			}
		})
		switch s := st.(type) {
		case ir.ValStmt:
			blank(" val", s.Name)
		case ir.ForStmt:
			blank(" for の変数", s.Var)
		case ir.TryStmt:
			blank(" catch の変数", s.Catch.Name)
		}
	}
}
