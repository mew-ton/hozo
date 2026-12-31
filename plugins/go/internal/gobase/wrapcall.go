package gobase

import "github.com/mew-ton/hozo/plugins/language/go/ir"

// checkWrappedCalls は GO_REQ26（呼び出しに付けた decorator fn が、本体か継ぎ目を持つ）を検査する。
func (e *emitter) checkWrappedCalls() {
	bodied := map[string]bool{}
	for _, d := range e.ns.Decls {
		x, ok := d.(ir.Op)
		if !ok || !e.inUnit(&x) {
			continue
		}
		if x.Body != nil {
			e.checkCallLayers(x.Name, x.Body.Statements)
		}
		for _, app := range x.Decorators {
			dec := e.decoratorFn(app.Decorator)
			if dec == nil || dec.Body == nil || bodied[dec.Name] {
				continue
			}
			bodied[dec.Name] = true
			e.checkCallLayers(dec.Name, dec.Body.Statements)
		}
	}
}

// checkCallLayers は、文 stmts の呼び出しの層を見る。at は、診断の位置の宣言。
func (e *emitter) checkCallLayers(at string, stmts []ir.Statement) {
	ir.WalkStatements(stmts, func(st ir.Statement) {
		eachCallIn(st, func(c *ir.Call) {
			for _, app := range c.Decorators {
				dec := e.decoratorFn(app.Decorator)
				switch {
				case dec == nil:
				case dec.Body != nil:
					e.errorf(codeWrappedCall, at, "%s の呼び出しに付けたデコレータ %s は、本体を持つ。呼び出しを包む Go の形は、まだない", at, dec.Name)
				case e.view.Config.Seams[dec.Name] != "":
					e.errorf(codeWrappedCall, at, "%s の呼び出しに付けたデコレータ %s に、トランスパイラ %s が、継ぎ目を宣言している。呼び出しを包む Go の形は、まだない", at, dec.Name, e.view.Config.Seams[dec.Name])
				}
			}
		})
	})
}

// decoratorFn は、名前 name の decorator fn の宣言（なければ nil）。
func (e *emitter) decoratorFn(name string) *ir.Decorator {
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			if dec, ok := ir.As[ir.Decorator](d); ok && dec.Name == name && dec.Fn {
				return dec
			}
		}
	}
	return nil
}
