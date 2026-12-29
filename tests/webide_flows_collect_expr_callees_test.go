package tests

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func collectExprCallees(expr ir.Expr) []ir.Callee {
	switch e := expr.(type) {
	case ir.CallExpr:
		return []ir.Callee{e.Call.Callee}
	case ir.MatchExpr:
		var out []ir.Callee
		for _, arm := range e.Match.Arms {
			if blk, ok := arm.Body.(ir.BlockBody); ok {
				out = append(out, collectCallees(blk.Statements)...)
				if blk.Value != nil {
					out = append(out, collectExprCallees(blk.Value)...)
				}
			} else if sub, ok := arm.Body.(ir.Expr); ok {
				out = append(out, collectExprCallees(sub)...)
			}
		}
		return out
	}
	return nil
}
