package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkGoNames は GO_REQ24（`_` 始まりの公開識別子、または `_` のみの val / for / catch 変数）を検査する。
func (e *emitter) checkGoNames() {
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
				// 先頭セグメントが公開名先頭になるためそこを検査する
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

// checkBodyNames は配線・デコレータ本体内の他名前空間呼び出し名と val / for / catch 変数名を検査する。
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
			// 呼び出しに付けた本体のある層の本体も、名前を作る。called の "@<デコレータ>" は、見た本体
			for _, app := range c.Decorators {
				if dec := e.decoratorFn(app.Decorator); dec != nil && dec.Body != nil && !called["@"+dec.Name] {
					called["@"+dec.Name] = true
					e.checkBodyNames(d, " の呼び出しに付けたデコレータ "+dec.Name+" の", "本体", dec.Body.Statements, called, public)
				}
			}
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
