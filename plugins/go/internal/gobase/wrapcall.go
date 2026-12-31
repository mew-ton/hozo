package gobase

import (
	"strconv"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkWrappedCalls は GO_REQ26（呼び出しに付けた decorator fn が、継ぎ目を持つ）を検査する。
func (e *emitter) checkWrappedCalls() {
	bodied := map[string]bool{}
	for _, d := range e.ns.Decls {
		x, ok := d.(ir.Op)
		if !ok || !e.inUnit(&x) {
			continue
		}
		if x.Body != nil {
			e.checkCallLayers(x.Name, x.Body.Statements, bodied)
		}
		for _, app := range x.Decorators {
			dec := e.decoratorFn(app.Decorator)
			if dec == nil || dec.Body == nil || bodied[dec.Name] {
				continue
			}
			bodied[dec.Name] = true
			e.checkCallLayers(dec.Name, dec.Body.Statements, bodied)
		}
	}
}

// checkCallLayers は、文 stmts の呼び出しの層を見る。at は、診断の位置の宣言。本体のある層の本体も見る。bodied は、見た本体のデコレータ。
func (e *emitter) checkCallLayers(at string, stmts []ir.Statement, bodied map[string]bool) {
	ir.WalkStatements(stmts, func(st ir.Statement) {
		eachCallIn(st, func(c *ir.Call) {
			for _, app := range c.Decorators {
				dec := e.decoratorFn(app.Decorator)
				switch {
				case dec == nil:
				case dec.Body != nil:
					if !bodied[dec.Name] {
						bodied[dec.Name] = true
						e.checkCallLayers(dec.Name, dec.Body.Statements, bodied)
					}
				case e.view.Config.Seams[dec.Name] != "":
					e.errorf(codeWrappedCall, at, "%s の呼び出しに付けたデコレータ %s に、トランスパイラ %s が、継ぎ目を宣言している。呼び出しを継ぎ目で包む Go の形は、まだない", at, dec.Name, e.view.Config.Seams[dec.Name])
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

// callWrap は、呼び出しに付けた、本体のある層一つの外側のメソッド（GO_REQ11 の「呼び出しに付けたとき」）。
type callWrap struct {
	method string
	owner  string
	callee *ir.Op
	app    ir.Application
	dec    *ir.Decorator
	// inner は、包んだ関数の呼び出しの式。innerName は、コメントに書く内側の名前
	inner, innerName string
}

// wrapCall は、呼び出し c の本体のある層の外側のメソッドを b に積み、c の代わりに呼ぶ式を返す。層がなければ、呼び出し先を呼ぶ式。
// call は、呼び出し先の関数の部分（`o.Lookup` など）、args は、引数の並び。
func (b *bodyGen) wrapCall(c *ir.Call, callee *ir.Op, call, args string) string {
	e := b.e
	var layers []ir.Application
	for _, app := range c.Decorators {
		if dec := e.decoratorFn(app.Decorator); dec != nil && dec.Body != nil {
			layers = append(layers, app)
		}
	}
	if len(layers) == 0 || callee == nil {
		return call + "(" + args + ")"
	}
	b.layered++
	base := lowerFirst(b.owner) + "Call" + strconv.Itoa(b.layered)
	names := make([]string, len(layers))
	for i, app := range layers {
		names[i] = base + golang.SeamMethod(callee.Name, app.Decorator)
	}
	params := e.args(callee)
	for i, app := range layers {
		w := callWrap{method: names[i], owner: b.owner, callee: callee, app: app, dec: e.decoratorFn(app.Decorator)}
		if i+1 < len(layers) {
			w.inner, w.innerName = "o."+names[i+1]+"("+params+")", "@"+layers[i+1].Decorator
		} else {
			w.inner, w.innerName = call+"("+params+")", "op "+callee.Name
		}
		b.wraps = append(b.wraps, w)
	}
	return "o." + names[0] + "(" + args + ")"
}

// genCallWraps は、本体 b が積んだ外側のメソッドを、積んだ順に出す。
func (e *emitter) genCallWraps(f *fileGen, b *bodyGen) {
	for _, w := range b.wraps {
		e.genCallWrap(f, w)
	}
}

func (e *emitter) genCallWrap(f *fileGen, w callWrap) {
	o := w.callee
	syn := *o
	syn.Body = &ir.Wiring{Statements: wrapStatements(w.dec.Body.Statements, o)}
	b := newBodyOf(e, f, golang.OpShape{FQN: o.Name, Method: w.method}, &syn)
	b.owner = w.method
	b.proceed = w.inner
	b.decoratorArgs(w.dec, w.app.Args, o.Name, w.app.Decorator)
	b.block(syn.Body.Statements)
	if !b.terminated && b.ret == nil {
		b.line("return nil")
	}
	f.print(comment(w.method + " は " + w.owner + " の中の、op " + o.Name + " の呼び出しに付けた @" + w.app.Decorator + " の外側（デコレータの本体）。包んだ関数の呼び出しが、内側（" + w.innerName + "）を呼ぶ。"))
	params, results := golang.Signature(o, f.im, e.reserved)
	f.printf("func (o *ops) %s {\n%s}\n\n", method(w.method, params, results), b.buf.String())
	e.genCallWraps(f, b)
}
