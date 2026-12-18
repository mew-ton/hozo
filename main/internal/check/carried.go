package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、calls の op（main/spec/check.hozo「`calls` を持つ op」）と、デコレータの implicit calls が運ぶ呼び出し（同「デコレータが運ぶ
// `implicit calls`」）の計算。

// callsStep0 は手順 0（calls の op。main/spec/check.hozo「Sig(O, v)」）: Op.calls の各要素の Sc の効果を calls の順に連結して F に、
// 例外の和に Declared(O) を足して E にする。calls は呼ぶ順、回数、分岐を言わないので、rel と succ は、どの組も unknown。その後、
// 節に書いた効果、運ばれた効果（と、それが投げる例外、運ばれた implicit calls）を足し、書いた relations を REL_REQ3 で比べる。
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
	c.addWritten(o, s)
	c.addCarried(o, s)
	if emit {
		checkRel4(o, s, c.r)
	}
}

// calleeSig は、calls の要素か、運ばれた呼び出しの相手一つの Sc（配線の呼び出しと同じ表。main/spec/check.hozo「Sig(O, v)」）。
// 相手が引けなければ nil。
func (c *computer) calleeSig(callee ir.Callee, ns string) *sigState {
	return c.callSig(callRef{call: ir.Call{Callee: callee}}, ns)
}

// addCarriedCalls は「運ばれた implicit calls」（main/spec/check.hozo「Sig(O, v)」）: Op.carried.calls の各相手が持つ例外・効果を、
// ここまでの E、F の末尾に足す（既にあれば位置はそのまま）。その組の rel と succ は unknown（順は分からない）。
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

// calleeReads は、calls の要素か、運ばれた呼び出しの相手一つが読む状態（main/spec/check.hozo「reads」）: op ならその R、read ならその宛先
// （implicit read fn なら、運ばれた呼び出しに当てはめた state）、効果なら、なし。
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

// carriedCallReads は、Op.carried.calls の相手が読む状態（書いた順。重複は最初の出現に寄せる）。
func (c *computer) carriedCallReads(o *ir.Op) []string {
	var out []string
	for _, cc := range o.Carried.Calls {
		for _, s := range c.calleeReads(cc.Callee, cc.State) {
			out = appendUnique(out, s)
		}
	}
	return out
}

// carryToDecls は、read と効果の宣言に運ばれた呼び出し（Read.carried.calls、Effect.carried.calls）を見る（main/spec/check.hozo
// 「デコレータが運ぶ `implicit calls`」の「計算への伝わり方」）:
//   - 効果: 相手が持つ例外を、Effect.throws の末尾に足す（既にあれば、位置はそのまま）。
//   - DEC_REQ28: read fn に運ばれた相手が、例外か効果を持つ。effect fn に運ばれた相手が、読む状態か、別の効果を持つ。運ばれた呼び出しごとに、
//     一件。位置は、そのデコレータの適用。
//
// op の Sig より先に行う（効果の呼び出しの Sc が Effect.throws を使う）。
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

// otherEffects は、効果に運ばれた呼び出し cc の相手の効果 f のうち、付けた先の効果の宛先を引き継ぐ implicit effect fn そのもの
// （cc.target を持つ相手）を除いたもの。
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

// reportDEC28 は DEC_REQ28 を、運ばれた呼び出し cc の出どころの適用（宣言の decorators か、引数の decorators の、その添字）の位置に出す。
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

// calleeText は、呼び出しの相手の表示（診断のメッセージ）。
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

// effectsText は、効果の列の表示。
func effectsText(f []ir.EffectRef) string {
	var names []string
	for _, e := range f {
		names = append(names, sprintf("%v", e))
	}
	return strings.Join(names, ", ")
}
