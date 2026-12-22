package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// callsStep0 は calls の op の計算。順序・回数・分岐が未規定のため rel / succ はすべて unknown。
func (c *computer) callsStep0(o *ir.Op, ns string, s *sigState, emit bool) {
	for _, callee := range o.Calls {
		sc := c.calleeSig(callee, ns)
		if sc == nil {
			continue
		}
		for _, x := range sc.E {
			s.addE(x)
		}
		for _, e := range sc.F {
			s.addF(e)
		}
	}
	for _, x := range declared(o) {
		s.addE(x)
	}
	for _, x := range s.E {
		for _, e := range s.F {
			s.setRel(x, e, ir.Unknown)
		}
	}
	for _, e := range s.F {
		s.succ[e] = ir.Unknown
	}
	inferred := append([]ir.EffectRef{}, s.F...)
	c.addWritten(o, s)
	if emit {
		c.keepBefore(o, inferred, s)
	}
	c.addCarried(o, s)
	if emit {
		checkRel4(o, s, c.r)
	}
}

func (c *computer) calleeSig(callee ir.Callee, ns string) *sigState {
	return c.callSig(callRef{call: ir.Call{Callee: callee}}, ns)
}

// addCarriedCalls は Op.carried.calls の例外・効果を末尾に足す（順序不明のため rel / succ は unknown）。
func (c *computer) addCarriedCalls(o *ir.Op, s *sigState) {
	ns := c.ix.namespaceOf(o.Name)
	for _, cc := range o.Carried.Calls {
		sc := c.calleeSig(cc.Callee, ns)
		if sc == nil {
			continue
		}
		for _, x := range sc.E {
			s.addE(x)
			for _, e := range s.F {
				s.setRel(x, e, ir.Unknown)
			}
		}
		for _, e := range sc.F {
			s.addF(e)
			for _, x := range s.E {
				s.setRel(x, e, ir.Unknown)
			}
			s.succ[e] = ir.Unknown
		}
	}
}

// calleeReads は呼び出し先が読む状態を返す（implicit read fn は当てはめた state）。
func (c *computer) calleeReads(callee ir.Callee, state *string) []string {
	switch x := callee.(type) {
	case ir.OpCallee:
		if o := c.ix.op(x.Op); o != nil {
			return c.readsOf(o)
		}
	case ir.ReadCallee:
		if rd, ok := ir.As[ir.Read](c.ix.decls[x.Read]); ok {
			if rd.State != nil {
				return []string{*rd.State}
			}
			if state != nil {
				return []string{*state}
			}
		}
	}
	return nil
}

func (c *computer) carriedCallReads(o *ir.Op) []string {
	var out []string
	for _, cc := range o.Carried.Calls {
		for _, s := range c.calleeReads(cc.Callee, cc.State) {
			out = appendUnique(out, s)
		}
	}
	return out
}

// carryToDecls は Read / Effect の carried.calls を検査（DEC_REQ28）し、効果の例外を Effect.throws に足す。
// 効果呼び出しの計算が Effect.throws を参照するため op の Sig より先に行う。
func (c *computer) carryToDecls() {
	p := c.ix.p
	if p == nil {
		return
	}
	for i := range p.Namespaces {
		ns := &p.Namespaces[i]
		for j, d := range ns.Decls {
			switch x := d.(type) {
			case ir.Read:
				for _, cc := range x.Carried.Calls {
					sc := c.calleeSig(cc.Callee, ns.Name)
					if sc == nil || len(sc.E) == 0 && len(sc.F) == 0 {
						continue
					}
					var what []string
					if len(sc.E) > 0 {
						what = append(what, "例外 "+joinNames(sc.E))
					}
					if len(sc.F) > 0 {
						what = append(what, "効果 "+effectsText(sc.F))
					}
					c.reportDEC28(x.Decorators, x.Params, cc, sprintf("read fn %s に運ばれた呼び出しの相手 %s は、%s を持つ（read fn は、例外も効果も持たない）", x.Name, calleeText(cc.Callee), strings.Join(what, "、")))
				}
			case ir.Effect:
				changed := false
				for _, cc := range x.Carried.Calls {
					sc := c.calleeSig(cc.Callee, ns.Name)
					if sc == nil {
						continue
					}
					var what []string
					if reads := c.calleeReads(cc.Callee, nil); len(reads) > 0 {
						what = append(what, "読む状態 "+joinNames(reads))
					}
					if others := otherEffects(sc.F, cc); len(others) > 0 {
						what = append(what, "効果 "+effectsText(others))
					}
					if len(what) > 0 {
						c.reportDEC28(x.Decorators, x.Params, cc, sprintf("effect fn %s に運ばれた呼び出しの相手 %s は、%s を持つ（effect fn に運べるのは、読む状態も、ほかの効果も持たない相手）", x.Name, calleeText(cc.Callee), strings.Join(what, "、")))
					}
					for _, e := range sc.E {
						if !contains(x.Throws, e) {
							x.Throws = append(x.Throws, e)
							changed = true
						}
					}
				}
				if changed {
					ns.Decls[j] = x
					if prev, ok := c.ix.decls[x.Name].(ir.Effect); ok && prev.Span == x.Span {
						c.ix.decls[x.Name] = x
					}
				}
			}
		}
	}
}

// otherEffects は付けた先の宛先を引き継ぐ implicit effect fn 自身を除いた効果列を返す。
func otherEffects(f []ir.EffectRef, cc ir.CarriedCall) []ir.EffectRef {
	if cc.Target == nil {
		return f
	}
	ec, ok := cc.Callee.(ir.EffectCallee)
	if !ok {
		return f
	}
	var out []ir.EffectRef
	for _, e := range f {
		if e != ec.Effect {
			out = append(out, e)
		}
	}
	return out
}

func (c *computer) reportDEC28(decorators []ir.Application, params []ir.OpParam, cc ir.CarriedCall, msg string) {
	var span *ir.Span
	switch from := cc.From.(type) {
	case ir.DeclOrigin:
		if int(from.Index) < len(decorators) {
			span = &decorators[from.Index].Span
		}
	case ir.ParamOrigin:
		for _, p := range params {
			if p.Name == from.Param && int(from.Index) < len(p.Decorators) {
				span = &p.Decorators[from.Index].Span
			}
		}
	}
	if span == nil {
		return
	}
	c.r.report(diag.Error, "DEC_REQ28", *span, msg, nil, nil)
}

func calleeText(callee ir.Callee) string {
	switch x := callee.(type) {
	case ir.OpCallee:
		return "op " + x.Op
	case ir.ReadCallee:
		return "read " + x.Read
	case ir.EffectCallee:
		return "効果 " + sprintf("%v", x.Effect)
	}
	return "?"
}

func effectsText(f []ir.EffectRef) string {
	var names []string
	for _, e := range f {
		names = append(names, sprintf("%v", e))
	}
	return strings.Join(names, ", ")
}
