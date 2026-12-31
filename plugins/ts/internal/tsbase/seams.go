package tsbase

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// seams は、単位の対象の op o に付いた、単位のシームにあるデコレータ（Op.decorators の順。TS_REQ23）。
func (e *emitter) seams(o *ir.Op) []string {
	if !e.view.InUnit(o.Name) {
		return nil
	}
	var out []string
	for _, a := range o.Decorators {
		if _, ok := e.view.Config.Seams[a.Decorator]; ok {
			out = append(out, a.Decorator)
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
		for _, d := range e.seams(o) {
			methods = append(methods, e.seamMethod(o, d))
		}
	}
	if len(methods) == 0 {
		return ""
	}
	return iface(tslang.SeamsIface, methods)
}

// outer は、シームを持つ op o の、$ops のメソッド: シームを、先に書いたものほど外に入れ子にして、いちばん内側で $bodies の中身を呼ぶ。
func (e *emitter) outer(o *ir.Op, seams []string) string {
	m := e.opMethod(o)
	args := strings.Join(m.args, ", ")
	call := "$bodies." + m.name
	for i := len(seams) - 1; i >= 0; i-- {
		inner := call
		if i < len(seams)-1 {
			inner = "(" + args + ") => " + call
		}
		call = "$deps." + tslang.SeamsKey + "." + tslang.SeamMethod(o.Name, seams[i]) + "(" + strings.TrimPrefix(args+", "+inner, ", ") + ")"
	}
	return "    " + m.head() + " {\n      return " + call + ";\n    },\n"
}
