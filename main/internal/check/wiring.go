package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkWiring は WIRE_REQ6（main/spec/check.hozo「配線」）と WIRE_REQ18（同「入れ子の深さ」）。WIRE_REQ7 は計算の循環の検出で出る（checkWire7）。
func checkWiring(ix *index, cfg *config.Config, r *reporter) {
	max, maxNesting := config.DefaultMaxBindings, config.DefaultMaxNesting
	if cfg != nil {
		max, maxNesting = cfg.Hozo.MaxBindings, cfg.Hozo.MaxNesting
	}
	for _, o := range ix.ops {
		checkWire6(o, max, r)
		if o.Body != nil {
			checkWire17(o.Name, "op", o.Span, o.Body, maxNesting, r)
		}
	}
	if ix.p == nil {
		return
	}
	for _, ns := range ix.p.Namespaces {
		for _, decl := range ns.Decls {
			if d, ok := ir.As[ir.Decorator](decl); ok && d.Body != nil {
				checkWire17(d.Name, "デコレータ", d.Span, d.Body, maxNesting, r)
			}
		}
	}
}

// checkWire17 は WIRE_REQ18（main/spec/check.hozo「入れ子の深さ」。warning）: 本体の入れ子の点数が、[hozo].max_nesting を超える。
// 位置は、op（か、デコレータ）。
func checkWire17(name, what string, at ir.Span, body *ir.Wiring, max int, r *reporter) {
	score, path := nestingScore(body.Statements)
	if score <= max {
		return
	}
	r.warnAt("WIRE_REQ18", at, sprintf("%s %s の本体の入れ子が %d 点で、上限 %d を超えている（いちばん深い道筋: %s）。"+
		"入れ子の match は、条件を一つの分類にまとめるか、内側の分かれ道を、名前を持つ関数に分ける。disjoint のアームの中の try と match は、"+
		"アームを、名前を持つ関数に分ける（spec/requirements.hozo「書き方の指針」）", what, name, score, max, strings.Join(path, " → ")))
}

// nestingScore は、文の並びの入れ子の点数（main/spec/check.hozo「入れ子の深さ」）と、その道筋（外から内へ）。点は、for が 1、
// disjoint for と disjoint が 2、try が 2、match が 2。catch のブロックが、受けた例外の match 一つだけなら（catch (e by 分類) と同じ）、
// その match は、try の点に含める。
func nestingScore(stmts []ir.Statement) (int, []string) {
	best, bestPath := 0, []string(nil)
	take := func(score int, path []string) {
		if score > best {
			best, bestPath = score, path
		}
	}
	prefix := func(head string, path []string) []string {
		return append([]string{head}, path...)
	}
	for _, st := range stmts {
		switch s := st.(type) {
		case ir.ForStmt:
			w, head := 1, "for"
			if s.Disjoint {
				w, head = 2, "disjoint for"
			}
			sub, path := nestingScore(s.Body)
			take(w+sub, prefix(head, path))
		case ir.DisjointStmt:
			for _, arm := range s.Arms {
				sub, path := nestingScore(arm.Statements)
				take(2+sub, prefix("disjoint", path))
			}
		case ir.TryStmt:
			sub, path := nestingScore(s.Body)
			take(2+sub, prefix("try", path))
			if m, ok := caughtMatchOnly(s.Catch.Body); ok {
				sub, path = armsScore(m)
			} else {
				sub, path = nestingScore(s.Catch.Body)
			}
			take(2+sub, prefix("try", path))
		default:
			if e, _, ok := stmtExpr(st); ok {
				take(exprNestingScore(e))
			}
		}
	}
	return best, bestPath
}

// exprNestingScore は、式の入れ子の点数と道筋: match なら 2 と、アームのブロックの点数の最大。ほかは 0。
func exprNestingScore(e ir.Expr) (int, []string) {
	m, ok := e.(ir.MatchExpr)
	if !ok {
		return 0, nil
	}
	sub, path := armsScore(m.Match)
	return 2 + sub, append([]string{"match"}, path...)
}

// armsScore は、match のアームのブロック（と、その値の式）の点数の最大と、その道筋。
func armsScore(m ir.Match) (int, []string) {
	best, bestPath := 0, []string(nil)
	for _, arm := range m.Arms {
		b, ok := arm.Body.(ir.BlockBody)
		if !ok {
			continue
		}
		if sub, path := nestingScore(b.Statements); sub > best {
			best, bestPath = sub, path
		}
		if b.Value != nil {
			if sub, path := exprNestingScore(b.Value); sub > best {
				best, bestPath = sub, path
			}
		}
	}
	return best, bestPath
}

// caughtMatchOnly は、catch のブロックが、受けた例外の match の文一つだけなら、その match。
func caughtMatchOnly(stmts []ir.Statement) (ir.Match, bool) {
	if len(stmts) != 1 {
		return ir.Match{}, false
	}
	ms, ok := stmts[0].(ir.MatchStmt)
	if !ok {
		return ir.Match{}, false
	}
	if _, caught := ms.Match.Subject.(ir.CaughtSubject); !caught {
		return ir.Match{}, false
	}
	return ms.Match, true
}

// checkWire6 は WIRE_REQ6: 本体の val の名前の数（for のブロックと、disjoint のアームの中も数える。for の変数は、数えない）が
// [hozo].max_bindings を超える（op に切り出す候補）。
func checkWire6(o *ir.Op, max int, r *reporter) {
	if o.Body == nil {
		return
	}
	n := 0
	walkStmts(o.Body.Statements, func(st ir.Statement, _ []int) {
		if _, ok := st.(ir.ValStmt); ok {
			n++
		}
	})
	if n > max {
		r.warnAt("WIRE_REQ6", o.Span, sprintf("%s の val が %d 個あり、上限 %d を超えている。op に切り出す候補", o.Name, n, max))
	}
}

// checkWire7 は WIRE_REQ7: 配線の呼び出しが循環している。位置は循環上で出現順に最初の op、Related に循環上のすべての op。
func checkWire7(members []*ir.Op, r *reporter) {
	if len(members) == 0 {
		return
	}
	names := make([]string, 0, len(members))
	rel := make([]related, 0, len(members))
	for _, o := range members {
		names = append(names, o.Name)
		rel = append(rel, related{span: o.Span, msg: sprintf("循環上の op: %s", o.Name)})
	}
	r.report(diag.Error, "WIRE_REQ7", members[0].Span,
		sprintf("配線の呼び出しが循環している（%s）", strings.Join(names, " → ")), rel, nil)
}
