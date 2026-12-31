package tsbase

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// layer は、op を包む層一つ: シームか、本体のあるデコレータ（TS_REQ23、TS_REQ24）。
type layer struct {
	app ir.Application
	// dec は、本体のあるデコレータの宣言。シームなら nil。
	dec *ir.Decorator
}

// layers は、単位の対象の op o を包む層（Op.decorators の順。先のものほど外）。
func (e *emitter) layers(o *ir.Op) []layer {
	if !e.view.InUnit(o.Name) {
		return nil
	}
	var out []layer
	for _, a := range o.Decorators {
		if _, ok := e.view.Config.Seams[a.Decorator]; ok {
			out = append(out, layer{app: a})
		} else if d, ok := ir.As[ir.Decorator](e.p.Lookup(a.Decorator)); ok && d.Body != nil {
			out = append(out, layer{app: a, dec: d})
		}
	}
	return out
}

// seamMethod は、op o に付いたデコレータ decorator の、Seams のメソッド（TS_REQ23）。
func (e *emitter) seamMethod(o *ir.Op, decorator string) method {
	m := e.opMethod(o)
	body := "body"
	for slices.Contains(m.args, body) {
		body += "_"
	}
	m.params = append(slices.Clone(m.params), body+": ("+strings.Join(m.params, ", ")+") => "+m.returns())
	m.name = tslang.SeamMethod(o.Name, decorator)
	m.async = false
	m.result = e.opMethod(o).returns()
	return m
}

// seamsIface は、interface Seams（シームを持つ op がなければ空。TS_REQ23）。
func (e *emitter) seamsIface(m *opsModel) string {
	var methods []method
	for _, o := range m.ops {
		for _, l := range e.layers(o) {
			if l.dec == nil {
				methods = append(methods, e.seamMethod(o, l.app.Decorator))
			}
		}
	}
	if len(methods) == 0 {
		return ""
	}
	return iface(tslang.SeamsIface, methods)
}

// outer は、層を持つ op o の、$ops のメソッド: いちばん外の層を呼ぶ。
func (e *emitter) outer(o *ir.Op, ls []layer) string {
	return "    " + e.opMethod(o).head() + " {\n      return " + e.layerCall(o, ls, 0) + ";\n    },\n"
}

// layerCall は、o の i 番目の層（i が層の数なら、中身）を、op の引数で呼ぶ式。
func (e *emitter) layerCall(o *ir.Op, ls []layer, i int) string {
	args := e.opMethod(o).args
	if i < len(ls) && ls[i].dec == nil {
		args = append(slices.Clone(args), e.layerFunc(o, ls, i+1))
		return "$deps." + tslang.SeamsKey + "." + tslang.SeamMethod(o.Name, ls[i].app.Decorator) + "(" + strings.Join(args, ", ") + ")"
	}
	return e.layerFunc(o, ls, i) + "(" + strings.Join(args, ", ") + ")"
}

// layerFunc は、o の i 番目の層（i が層の数なら、中身）を、関数として渡す式。
func (e *emitter) layerFunc(o *ir.Op, ls []layer, i int) string {
	switch {
	case i == len(ls):
		return "$bodies." + lastName(o.Name)
	case ls[i].dec != nil:
		return "$bodies." + tslang.SeamMethod(o.Name, ls[i].app.Decorator)
	}
	return "(" + strings.Join(e.opMethod(o).args, ", ") + ") => " + e.layerCall(o, ls, i)
}
