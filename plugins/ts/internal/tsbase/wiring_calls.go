package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// callee は、呼び出し先の、メソッドを引く式と、引数と、返らないか。
type callee struct {
	method string
	params []ir.OpParam
	never  bool
	isOp   bool
}

func (g *body) callee(c ir.Callee) (callee, bool) {
	p := g.e.p
	switch x := c.(type) {
	case ir.OpCallee:
		o, ok := ir.As[ir.Op](p.Lookup(x.Op))
		if !ok {
			break
		}
		recv := "$ops"
		if ns := g.e.declNS[x.Op]; ns != g.e.ns.Name {
			recv = depsAccess(tslang.DepsKey(ns))
		}
		return callee{method: recv + "." + lastName(o.Name), params: o.Params, never: isNever(o), isOp: true}, true
	case ir.ReadCallee:
		r, ok := ir.As[ir.Read](p.Lookup(x.Read))
		if !ok || r.State == nil {
			break
		}
		return callee{method: depsAccess(lastName(*r.State)) + "." + lastName(r.Name), params: r.Params}, true
	case ir.EffectCallee:
		switch r := x.Effect.(type) {
		case ir.NamedEffect:
			f, ok := ir.As[ir.Effect](p.Lookup(r.Effect))
			if !ok {
				break
			}
			if _, ok := g.e.effectStore(f); !ok {
				break
			}
			return callee{method: g.e.effectCall(f), params: f.Params}, true
		case ir.DirectEffect:
			s, ok := ir.As[ir.State](p.Lookup(r.State))
			if !ok {
				break
			}
			op := operationName(r.Operation)
			out := callee{method: depsAccess(lastName(s.Name)) + "." + op}
			if _, nullable := s.Shape.(ir.StateShapeNullable); !nullable || op != "delete" {
				out.params = []ir.OpParam{{Name: ir.DirectEffectParam, Type: s.Element}}
			}
			return out, true
		}
	}
	g.e.errorf(codeInternal, g.op.Name, "op %s の配線が呼ぶ %v が Program にない", g.op.Name, c)
	return callee{}, false
}

// call は、呼び出し c の式（非同期なら await を付ける）と、それが返らないか（TS_REQ14）。
func (g *body) call(c *ir.Call) (string, bool) {
	if c.IsProceed() {
		return g.proceed, false
	}
	t, ok := g.callee(c.Callee)
	if !ok {
		return "undefined", false
	}
	var bounds []bound
	if t.isOp {
		for _, bp := range c.Bound {
			bounds = append(bounds, bound{path: bp.Path, expr: g.stateValue(bp.State)})
		}
	}
	args := make([]string, len(t.params))
	for i, p := range t.params {
		var written *ir.RecordField
		for j := range c.Args {
			if c.Args[j].Param == p.Name {
				written = &ir.RecordField{Name: p.Name, Value: c.Args[j].Value, Arm: c.Args[j].Arm}
			}
		}
		value, ok := g.fill(written, p.Type, []string{p.Name}, bounds)
		if !ok {
			value = "undefined"
		}
		args[i] = value
	}
	if x, ok := c.Callee.(ir.OpCallee); ok && t.isOp {
		if o, ok := ir.As[ir.Op](g.e.p.Lookup(x.Op)); ok {
			return g.wrapCall(c, o, t.method, strings.Join(args, ", ")), t.never
		}
	}
	return awaited(t.method+"("+strings.Join(args, ", ")+")", g.e.async.Callee(c.Callee)), t.never
}

// stateValue は、いまの文で読んだ状態 fqn の値の名前。まだ読んでいなければ、文の前に読む（TS_REQ14 の「状態の参照」）。
func (g *body) stateValue(fqn string) string {
	if n, ok := g.pinned[fqn]; ok {
		return n.expr
	}
	if name, ok := g.states[fqn]; ok {
		return name
	}
	name := "$" + strconv.Itoa(g.temps)
	g.temps++
	get := depsAccess(lastName(fqn)) + ".get()"
	if g.e.async[fqn] {
		get = "await " + get
	}
	g.line("const " + name + " = " + get + ";")
	g.states[fqn] = name
	return name
}
