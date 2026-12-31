package tsbase

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// checkCallLayers は、単位の対象の配線と、op を包むデコレータの本体の呼び出しに付けた decorator fn のうち、本体か継ぎ目を持つものを
// 断る（TS_REQ1）。
func (e *emitter) checkCallLayers() {
	bodied := map[string]bool{}
	for _, d := range e.ns.Decls {
		o, ok := d.(ir.Op)
		if !ok || !e.view.InUnit(o.Name) {
			continue
		}
		if o.Body != nil {
			e.callLayers(o.Name, o.Body)
		}
		for _, l := range e.layers(&o) {
			if l.dec != nil && !bodied[l.dec.Name] {
				bodied[l.dec.Name] = true
				e.callLayers(l.dec.Name, l.dec.Body)
			}
		}
	}
}

// callLayers は、宣言 at の本体 w の呼び出しの層を見る。
func (e *emitter) callLayers(at string, w *ir.Wiring) {
	tslang.EachCall(w, func(c *ir.Call) {
		for _, a := range c.Decorators {
			d := e.decoratorFn(a.Decorator)
			if d == nil {
				continue
			}
			if _, seam := e.view.Config.Seams[a.Decorator]; seam || d.Body != nil {
				e.notYet(at, "呼び出しに付けた、本体か継ぎ目を持つデコレータ @"+a.Decorator)
			}
		}
	})
}

// decoratorFn は、名前 name の decorator fn の宣言（なければ nil）。同じ名前の、ほかの付け先の宣言は、見ない。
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
