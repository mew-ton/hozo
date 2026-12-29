package tests

import (
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func assertHasDecorator(t *testing.T, op *ir.Op, decName string) {
	t.Helper()
	if op == nil {
		t.Fatalf("op が nil（期待デコレータ: %s）", decName)
	}
	for _, d := range op.Decorators {
		if d.Decorator == decName || (d.Via != nil && *d.Via == decName) {
			return
		}
	}
	t.Errorf("%s にデコレータ %s が付いていない", op.Name, decName)
}

func assertHasThrowsDoc(t *testing.T, op *ir.Op, wantNames ...string) {
	t.Helper()
	if op == nil {
		t.Fatal("op が nil")
	}
	if op.Description == nil {
		t.Fatalf("%s に doc コメントがない", op.Name)
	}
	got := map[string]bool{}
	for _, th := range op.Description.Throws {
		if strings.TrimSpace(th.Text) != "" {
			got[th.Exception] = true
		}
	}
	for _, name := range wantNames {
		if !got[name] {
			t.Errorf("%s の @throws doc コメントに %s の方針記述がない（got=%v）", op.Name, name, got)
		}
	}
}

func countUserStates(prog *ir.Program) int {
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			if _, ok := d.(ir.State); ok {
				n++
			}
		}
	}
	return n
}

func countRowTransitions(prog *ir.Program) int {
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			if eff, ok := d.(ir.Effect); ok && eff.Row != nil {
				n++
			}
		}
	}
	return n
}

func hasTryStmt(op *ir.Op) bool {
	if op == nil || op.Body == nil {
		return false
	}
	return stmtsContainTry(op.Body.Statements)
}

func stmtsContainTry(stmts []ir.Statement) bool {
	for _, st := range stmts {
		switch s := st.(type) {
		case ir.TryStmt:
			return true
		case ir.ForStmt:
			if stmtsContainTry(s.Body) {
				return true
			}
		case ir.MatchStmt:
			for _, arm := range s.Match.Arms {
				if blk, ok := arm.Body.(ir.BlockBody); ok && stmtsContainTry(blk.Statements) {
					return true
				}
			}
		}
	}
	return false
}

type harnessSummary struct {
	level1                      int
	level2                      int
	level3                      int
	level4Domain                int
	unhandledBoundaryExceptions int
}

// measureHarness は仕様 IR の各要素をハーネス段 1〜4 へ分類して集計する。
// 業務フロー名前空間（flows）は段 4 の進捗比較から除き、プロダクト本体の設計成熟度を測る。
func measureHarness(prog *ir.Program) harnessSummary {
	var h harnessSummary
	boundaryTargets := map[string]bool{
		"notice.accepted":         true,
		"payment.prepayExpiring":  true,
		"storefront.openCheckout": true,
		"storefront.onPlaceOrder": true,
	}
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			switch decl := d.(type) {
			case ir.Classify:
				switch decl.DecidedBy.(type) {
				case ir.DecidedByNone:
					h.level1++
				case ir.DecidedByPredicate:
					h.level3++
				case ir.DecidedByType:
					if ns.Name != "flows" {
						h.level4Domain++
					}
				}
			case ir.Scalar:
				if hasDecoratorPrefix(decl.Decorators, "valid.") {
					h.level4Domain++
				} else {
					h.level2++
				}
			case ir.Model:
				h.level2++
				for _, f := range decl.Fields {
					if hasDecoratorPrefix(f.Decorators, "valid.") || hasDecoratorPrefix(f.Decorators, "db.") {
						h.level4Domain++
					}
				}
			case ir.Union, ir.State, ir.Exception:
				h.level2++
			case ir.Read:
				if hasDecoratorPrefix(decl.Decorators, "db.") {
					h.level4Domain++
				} else {
					h.level3++
				}
			case ir.Effect:
				if hasDecoratorPrefix(decl.Decorators, "db.") {
					h.level4Domain++
				} else {
					h.level3++
				}
			case ir.Decorator:
				if decl.Body != nil {
					h.level4Domain++
				} else {
					h.level3++
				}
			case ir.Op:
				if boundaryTargets[decl.Name] {
					h.unhandledBoundaryExceptions += len(decl.Signature.Exceptions)
				}
				if ns.Name == "flows" {
					continue
				}
				if decl.Body != nil || hasDecoratorPrefix(decl.Decorators, "http.") || hasDecoratorPrefix(decl.Decorators, "db.") {
					h.level4Domain++
				} else if len(decl.Params) == 0 && decl.Returns == nil && len(decl.Throws) == 0 && len(decl.Reads) == 0 && len(decl.Effects) == 0 {
					h.level1++
				} else {
					h.level3++
				}
			}
		}
	}
	return h
}

func hasDecoratorPrefix(decs []ir.Application, prefix string) bool {
	for _, d := range decs {
		if strings.HasPrefix(d.Decorator, prefix) {
			return true
		}
	}
	return false
}

// countHTTPDirectEffectCalls は @http.* 入口 op の配線が直接 effect fn を呼んでいる件数を数える。
func countHTTPDirectEffectCalls(prog *ir.Program) int {
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			op, ok := d.(ir.Op)
			if !ok || op.Body == nil || !hasDecoratorPrefix(op.Decorators, "http.") {
				continue
			}
			for _, callee := range collectCallees(op.Body.Statements) {
				if _, isEff := callee.(ir.EffectCallee); isEff {
					n++
				}
			}
		}
	}
	return n
}

// countSameNamespaceHTTPLoopbacks は同一名前空間内の @http.* 入口同士を直接呼び出している件数を数える。
func countSameNamespaceHTTPLoopbacks(prog *ir.Program) int {
	httpOps := map[string]string{}
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			if op, ok := d.(ir.Op); ok && hasDecoratorPrefix(op.Decorators, "http.") {
				httpOps[op.Name] = ns.Name
			}
		}
	}
	n := 0
	for i := range prog.Namespaces {
		ns := &prog.Namespaces[i]
		if isVocabNamespace(ns) {
			continue
		}
		for _, d := range ns.Decls {
			op, ok := d.(ir.Op)
			if !ok || op.Body == nil || !hasDecoratorPrefix(op.Decorators, "http.") {
				continue
			}
			for _, callee := range collectCallees(op.Body.Statements) {
				if oc, isOp := callee.(ir.OpCallee); isOp {
					if targetNS, ok := httpOps[oc.Op]; ok && targetNS == ns.Name {
						n++
					}
				}
			}
		}
	}
	return n
}

func collectCallees(stmts []ir.Statement) []ir.Callee {
	var out []ir.Callee
	for _, st := range stmts {
		switch s := st.(type) {
		case ir.CallStmt:
			out = append(out, s.Call.Callee)
		case ir.ValStmt:
			if s.Expr != nil {
				out = append(out, collectExprCallees(s.Expr)...)
			}
		case ir.ReturnStmt:
			if s.Expr != nil {
				out = append(out, collectExprCallees(s.Expr)...)
			}
		case ir.MatchStmt:
			for _, arm := range s.Match.Arms {
				if blk, ok := arm.Body.(ir.BlockBody); ok {
					out = append(out, collectCallees(blk.Statements)...)
					if blk.Value != nil {
						out = append(out, collectExprCallees(blk.Value)...)
					}
				} else if expr, ok := arm.Body.(ir.Expr); ok {
					out = append(out, collectExprCallees(expr)...)
				}
			}
		case ir.ForStmt:
			out = append(out, collectCallees(s.Body)...)
		case ir.TryStmt:
			out = append(out, collectCallees(s.Body)...)
			out = append(out, collectCallees(s.Catch.Body)...)
		}
	}
	return out
}
