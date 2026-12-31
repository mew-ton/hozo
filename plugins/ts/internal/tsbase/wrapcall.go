package tsbase

import (
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// checkCallLayers は、TS_REQ1 の、呼び出しに付けた、継ぎ目を持つ decorator fn を断る。
func (e *emitter) checkCallLayers() {
	bodied := map[string]bool{}
	for _, d := range e.ns.Decls {
		o, ok := d.(ir.Op)
		if !ok || !e.view.InUnit(o.Name) {
			continue
		}
		if o.Body != nil {
			e.callLayers(o.Name, o.Body, bodied)
		}
		for _, l := range e.layers(&o) {
			if l.dec != nil && !bodied[l.dec.Name] {
				bodied[l.dec.Name] = true
				e.callLayers(l.dec.Name, l.dec.Body, bodied)
			}
		}
	}
}

// callLayers は、宣言 at の本体 w の呼び出しの層を見る。本体のある層の本体も見る。bodied は、見た本体のデコレータ。
func (e *emitter) callLayers(at string, w *ir.Wiring, bodied map[string]bool) {
	tslang.EachCall(w, func(c *ir.Call) {
		for _, a := range c.Decorators {
			d := e.decoratorFn(a.Decorator)
			switch {
			case d == nil:
			case e.view.Config.Seams[a.Decorator] != "":
				e.notYet(at, "呼び出しに付けた、継ぎ目を持つデコレータ @"+a.Decorator)
			case d.Body != nil && !bodied[d.Name]:
				bodied[d.Name] = true
				e.callLayers(d.Name, d.Body, bodied)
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

// layerBody は、decorator fn の本体（本体がなければ nil）。
func (e *emitter) layerBody(name string) *ir.Wiring {
	if d := e.decoratorFn(name); d != nil {
		return d.Body
	}
	return nil
}

// wrapCall は、op callee への呼び出し c の、本体のある層の $bodies のメソッドを g に積み、c の代わりに呼ぶ式を返す（TS_REQ24 の
// 「呼び出しに付けたとき」）。層がなければ、呼び出し先を呼ぶ式。method は、呼び出し先のメソッドを引く式、args は、引数。
func (g *body) wrapCall(c *ir.Call, callee *ir.Op, method string, args string) string {
	e := g.e
	var apps []ir.Application
	var decs []*ir.Decorator
	for _, a := range c.Decorators {
		if d := e.decoratorFn(a.Decorator); d != nil && d.Body != nil {
			apps, decs = append(apps, a), append(decs, d)
		}
	}
	if len(decs) == 0 {
		return awaited(method+"("+args+")", e.async[callee.Name])
	}
	g.layered++
	names := make([]string, len(decs))
	for i, a := range apps {
		names[i] = g.owner + "Call" + strconv.Itoa(g.layered) + upperFirst(tslang.SeamMethod(callee.Name, a.Decorator))
	}
	params := strings.Join(e.opMethod(callee).args, ", ")
	inner, async := method, e.async[callee.Name]
	texts := make([][]string, len(decs))
	for i := len(decs) - 1; i >= 0; i-- {
		syn := *callee
		syn.Body = &ir.Wiring{Statements: wrapStatements(decs[i].Body.Statements, callee)}
		w := e.newBody(&syn)
		w.owner = names[i]
		w.proceed = awaited(inner+"("+params+")", async)
		for _, p := range callee.Params {
			w.read[p.Name] = true
		}
		w.decoratorArgs(decs[i], apps[i], callee.Name)
		async = async || e.async.Reaches(decs[i].Body, e.layerBody)
		m := e.opMethod(callee)
		m.name, m.async = names[i], async
		texts[i] = append([]string{"    " + m.head() + " {\n" + w.write() + "    },\n"}, w.wraps...)
		inner = "$bodies." + names[i]
	}
	for _, t := range texts {
		g.wraps = append(g.wraps, t...)
	}
	return awaited(inner+"("+args+")", async)
}

func awaited(call string, async bool) string {
	if async {
		return "await " + call
	}
	return call
}

func upperFirst(s string) string {
	r, n := utf8.DecodeRuneInString(s)
	return string(unicode.ToUpper(r)) + s[n:]
}
