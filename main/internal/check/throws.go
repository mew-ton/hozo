package check

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkRel4 は REL_REQ3（配線の Op.throws に書いた prevents / keeps と計算した rel の矛盾）。
// throws の過不足は検査しない（配線の throws 節は追加分の宣言であり上書きではない）。
func checkRel4(o *ir.Op, s *sigState, r *reporter) {
	for _, cl := range o.Throws {
		for _, x := range cl.Exceptions {
			for _, rel := range cl.Relations {
				want := ir.Prevented
				if rel.Kind == ir.Keeps {
					want = ir.Kept
				}
				for _, e := range s.F {
					if got := s.relOf(x, e); got != want {
						r.errorAt("REL_REQ3", o.Span,
							sprintf("%s の throws は %s が %s を %s と書いているが、計算した状態は %s", o.Name, x, e, rel.Kind, got))
					}
				}
			}
		}
	}
}

func checkThrows(ix *index, c *computer, r *reporter) {
	for _, o := range ix.ops {
		checkRel2(o, r)
	}
}

func hasRelations(clauses []ir.ThrowsClause) bool {
	for _, cl := range clauses {
		if len(cl.Relations) > 0 {
			return true
		}
	}
	return false
}

// checkRel2 は REL_REQ2（効果を持たない op の Op.throws に relations がある）。デコレータの throws は対象外。
func checkRel2(o *ir.Op, r *reporter) {
	if len(o.Signature.Effects) == 0 && hasRelations(o.Throws) {
		r.warnAt("REL_REQ2", o.Span, sprintf("%s は効果を持たないので、throws の prevents / keeps に意味がない", o.Name))
	}
}
