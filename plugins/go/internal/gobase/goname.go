package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkGoNames は plugins/go/spec/go.hozo の Requirement.GO_REQ24: 名前空間 N の仕様が、Go の名前を作る位置に、Go の名前にならない名前を
// 持てば、断る。
//
//   - 公開の名前を作る位置（同じ要求の表）の名前が、英字で始まらない（`_` で始まる）: 先頭を大文字にしても、Go が、パッケージの外に
//     見せる名前にならない（決定 GO_ADR86）。
//   - 単位の対象の配線の、val か for の変数の名前が `_` だけ: Go では、値を束ねない名前（決定 GO_ADR87）。
//
// 診断は、宣言順。配線が呼ぶ、別の名前空間と、その op は、最初に呼ぶ op に、一度だけ。
func (e *emitter) checkGoNames() {
	public := func(d ir.Decl, what, name string) {
		if strings.HasPrefix(name, "_") {
			e.errorf(codeNoGoName, ir.Base(d).Name, "%s %s の%sは、英字で始まらない（Go の公開の名前を作れない）", ir.KindOf(d), ir.Base(d).Name, what)
		}
	}
	declName := func(d ir.Decl) { public(d, "名前", short(ir.Base(d).Name)) }
	params := func(d ir.Decl, ps []ir.OpParam) {
		for _, p := range ps {
			public(d, "引数 "+p.Name+" ", p.Name)
		}
	}
	seams := map[string][]string{} // op の FQN → 継ぎ目を持つデコレータ（付けた順）
	for _, sm := range e.shape.Seams {
		seams[sm.Op] = append(seams[sm.Op], sm.Decorator)
	}
	called := map[string]bool{} // もう見た、呼ぶ先の名前空間と op
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if x.SynthesizedFrom != nil {
				continue // その場で書いた model は、持ち主の宣言の名前で見る。見る側のために合成した model は、出さない
			}
			declName(d)
			for _, fd := range x.Fields {
				if isLiteralType(fd.Type) {
					continue // リテラルの型のフィールドは、構造体に項目を持たない
				}
				public(d, "フィールド "+fd.Name+" ", fd.Name)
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
				public(d, "ケース "+cs.Name+" ", cs.Name)
			}
		case ir.Op:
			declName(d)
			params(d, x.Params)
			if !e.inUnit(&x) {
				continue
			}
			if x.Body != nil {
				e.checkWiringNames(d, &x, called, public)
			}
			for _, dec := range seams[x.Name] {
				public(d, "継ぎ目のデコレータ "+dec+" の名前", dec)
			}
		}
	}
}

// checkWiringNames は checkGoNames のうち、単位の対象の配線 o の中: 呼ぶ、別の名前空間の名前（口のインターフェース <M>Ops を作る。
// 見るのは、先頭のセグメント）と、その op の名前（口のメソッド）、val と for の変数。
func (e *emitter) checkWiringNames(d ir.Decl, o *ir.Op, called map[string]bool, public func(d ir.Decl, what, name string)) {
	blank := func(what, name string) {
		if name == "_" {
			e.errorf(codeNoGoName, o.Name, "op %s の %s _ は、Go では、値を束ねない名前（後ろから読めない）", o.Name, what)
		}
	}
	var all []ir.Statement
	ir.WalkStatements(o.Body.Statements, func(st ir.Statement) { all = append(all, st) })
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
				public(d, "配線が呼ぶ名前空間 "+m+" の名前", m)
			}
			if !called[callee.Name] {
				called[callee.Name] = true
				public(d, "配線が呼ぶ op "+callee.Name+" の名前", short(callee.Name))
			}
		})
		switch s := st.(type) {
		case ir.ValStmt:
			blank("val", s.Name)
		case ir.ForStmt:
			blank("for の変数", s.Var)
		}
	}
}
