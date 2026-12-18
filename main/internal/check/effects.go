package check

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkStates は STATE_REQ2 / EFF_REQ2 / READS_REQ2 を検査する。
func checkStates(ix *index, c *computer, r *reporter) {
	for i, o := range ix.ops {
		checkState2(ix, o, ix.opsNS[i], r)
		checkUnperformed(ix, c, o, ix.opsNS[i], r)
	}
}

// checkUnperformed は EFF_REQ2 / READS_REQ2（warning: 配線や calls の op が effects / reads 節に書いたものが
// 節なしの計算結果に含まれない）。葉（STATE_REQ5）と循環 op（WIRE_REQ7）は対象外。
func checkUnperformed(ix *index, c *computer, o *ir.Op, ns string, r *reporter) {
	if o.Body == nil && len(o.Calls) == 0 || c.cyclic[o.Name] {
		return
	}
	if len(o.Effects) > 0 {
		computed := c.effectsWithoutClause(o, ns)
		var seen []ir.EffectRef
		for _, e := range o.Effects {
			if contains(seen, e) || contains(computed, e) {
				continue
			}
			seen = append(seen, e)
			r.warnAt("EFF_REQ2", o.Span, sprintf("%s は effects の節に %s を書いているが、本体も、呼ぶ先も、デコレータも、それを行わない（作られる本体は、節に書いただけの効果を、行わない）。本体に、呼び出しを書くか、節から外す", o.Name, e))
		}
	}
	if len(o.Reads) > 0 {
		computed := c.readsWithoutClause(o)
		var seen []string
		for _, state := range ix.readStates(o.Reads) {
			if contains(seen, state) || contains(computed, state) {
				continue
			}
			seen = append(seen, state)
			r.warnAt("READS_REQ2", o.Span, sprintf("%s は reads の節に状態 %s を書いているが、本体も、呼ぶ先も、デコレータも、それを読まない（作られる本体は、節に書いただけの状態を、読まない）。本体で読むか、節から外す", o.Name, state))
		}
	}
}

// checkState2 は STATE_REQ2（デコレータの halts の効果が op と別の名前空間のもの）。
func checkState2(ix *index, o *ir.Op, ns string, r *reporter) {
	for ai := range o.Decorators {
		app := &o.Decorators[ai]
		d, args := ix.decorator(app.Decorator)
		if d == nil {
			continue
		}
		if len(app.Args) > 0 || args == nil {
			args = app.Args
		}
		subst := substituter(args)
		for _, cl := range d.Catches {
			if cl.Mode != ir.Halts {
				continue
			}
			for _, h := range subst(ir.Val(cl.Halts)) {
				if ix.effect(h) != nil && ix.namespaceOf(h) != ns {
					r.errorAt("STATE_REQ2", app.Span, sprintf("@%s は効果 %s を起こすが、%s は名前空間 %s の持ち主ではない", shortName(app.Decorator), h, o.Name, ix.namespaceOf(h)))
				}
			}
		}
	}
}
