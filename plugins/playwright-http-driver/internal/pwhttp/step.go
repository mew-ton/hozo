package pwhttp

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// methods は、経路のデコレータと、その HTTP のメソッド。
var methods = []struct{ decorator, method string }{
	{httpGet, "GET"}, {httpPost, "POST"}, {httpPut, "PUT"}, {httpPatch, "PATCH"}, {httpDelete, "DELETE"},
}

// step は、経路のデコレータを持つ op の一歩（PLAYWRIGHTHTTP_REQ2）。持たなければ false。
func (g *generator) step(op *ir.Op) (step, bool) {
	s := step{op: op.Name, namespace: namespaceOf(op.Name), body: "undefined"}
	for _, m := range methods {
		if a := applications(op.Decorators, m.decorator); len(a) > 0 {
			s.method = m.method
			s.path, _ = stringArg(a[0], "path")
		}
	}
	if s.method == "" {
		return step{}, false
	}
	ok := true
	if op.Returns != nil {
		s.returns = g.codec(op.Returns)
		if s.returns == "" {
			g.errorf(op.Name, "まだ実装していない: op %s の、model・union・scalar の名前でない戻り値", op.Name)
			ok = false
		} else {
			s.types = append(s.types, namespaceOf(op.Returns.(ir.RefType).Target))
		}
	}
	if len(op.Params) > 0 {
		p := op.Params[0]
		if p.Name == "connection" || p.Name == "actor" || p.Name == "step" {
			g.errorf(op.Name, "まだ実装していない: op %s の、名前が %s の引数", op.Name, p.Name)
			return step{}, false
		}
		s.param = tslang.ParamName(p.Name)
		s.input = g.codec(p.Type)
		s.types = append(s.types, namespaceOf(p.Type.(ir.RefType).Target))
		g.inputs(&s, p)
	}
	return s, ok
}

// inputs は、入力の model のフィールドを、request の場所に分ける。引数の数と型は、語彙 http が確かめている。
func (g *generator) inputs(s *step, p ir.OpParam) {
	model, _ := ir.As[ir.Model](g.p.Lookup(p.Type.(ir.RefType).Target))
	if model == nil {
		return
	}
	var body []string
	for _, f := range model.Fields {
		value := "$j[" + jsString(f.Name) + "]"
		switch {
		case has(f.Decorators, httpPath):
			s.values = append(s.values, jsString(nameOf(applications(f.Decorators, httpPath)[0], f.Name))+": "+value)
		case has(f.Decorators, httpQuery):
			s.query = append(s.query, jsString(nameOf(applications(f.Decorators, httpQuery)[0], f.Name))+": "+value)
		case has(f.Decorators, httpHeader):
			s.header = append(s.header, jsString(nameOf(applications(f.Decorators, httpHeader)[0], f.Name))+": "+value)
		case has(f.Decorators, httpBody):
			body = append(body, jsString(nameOf(applications(f.Decorators, httpBody)[0], f.Name))+": "+value)
		case has(f.Decorators, queryObj):
			s.query = append(s.query, "..."+value)
		case has(f.Decorators, headerObj):
			s.header = append(s.header, "..."+value)
		case has(f.Decorators, bodyObj):
			s.body = value
		}
	}
	if len(body) > 0 {
		s.body = object(body)
	}
}

func nameOf(a ir.Application, field string) string {
	if n, ok := stringArg(a, "name"); ok {
		return n
	}
	return field
}

// codec は、型の定数（`$api.Echo`）。model・union・scalar の名前でなければ空。
func (g *generator) codec(t ir.Type) string {
	r, ok := t.(ir.RefType)
	if !ok {
		return ""
	}
	switch g.p.Lookup(r.Target).(type) {
	case ir.Model, ir.Union, ir.Scalar:
	default:
		return ""
	}
	ns := namespaceOf(r.Target)
	return tslang.Alias(ns) + "." + tslang.DeclName(r.Target, ns)
}
