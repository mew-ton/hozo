package rustdesign

import (
	"slices"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkBy は、フローが操作の op を呼ぶときの @prd.by のアクターが、その op の @prd.usecase.of にあるかを検査する（RUSTDESIGN_REQ16）。
func (g *generator) checkBy(flow *ir.Op, callee string, call, decl []ir.Application) {
	var allowed []ir.CaseValue
	for _, a := range decl {
		if a.Decorator == usecaseOf {
			for _, arg := range a.Args {
				allowed = append(allowed, caseValues(arg.Value)...)
			}
		}
	}
	for _, a := range call {
		if a.Decorator != prdBy {
			continue
		}
		for _, arg := range a.Args {
			for _, actor := range caseValues(arg.Value) {
				if !slices.Contains(allowed, actor) {
					g.errorf(codeFlowBy, flow.Name, "フローの op %s が、op %s を、アクター %s.%s で呼ぶが、%s の @%s に、%s.%s がない",
						flow.Name, callee, actor.Classify, actor.Case, callee, usecaseOf, actor.Classify, actor.Case)
				}
			}
		}
	}
}
