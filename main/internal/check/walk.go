package check

import "github.com/mew-ton/hozo/plugins/language/go/ir"

// walkStmts は配線の文を記述順に走査する（for / disjoint / match の中にも入り、値アームの式は末尾の ir.ArmValueStmt として渡す）。
func walkStmts(stmts []ir.Statement, fn func(st ir.Statement, loops []int)) {
	walkAll(stmts, func(st ir.Statement, loops []int, _ []region, _ int) { fn(st, loops) })
}

// region は文を囲むブロック（try/catch または match アーム）。非該当の番号は -1。
type region struct {
	try   int
	catch bool
	match int
	arm   int
}

func (rg region) isArm() bool { return rg.match >= 0 }

type tryInfo struct {
	name  string
	never bool
}

// walkAll は walkStmts に囲む region 列と tryInfo の収集を加えた走査。
func walkAll(stmts []ir.Statement, fn func(st ir.Statement, loops []int, regions []region, match int)) []tryInfo {
	next, matches := 0, 0
	var tries []tryInfo
	with := func(regions []region, rg region) []region {
		return append(append([]region(nil), regions...), rg)
	}
	var walk func(stmts []ir.Statement, loops []int, regions []region)
	walk = func(stmts []ir.Statement, loops []int, regions []region) {
		for _, st := range stmts {
			blocks := ir.StatementArmBlocks(st)
			id := -1
			if len(blocks) > 0 {
				id = matches
				matches++
			}
			fn(st, loops, regions, id)
			switch s := st.(type) {
			case ir.DisjointStmt:
				for _, arm := range s.Arms {
					walk(arm.Statements, loops, regions)
				}
			case ir.ForStmt:
				next++
				inner := append(append([]int(nil), loops...), next)
				walk(s.Body, inner, regions)
			case ir.TryStmt:
				id := len(tries)
				tries = append(tries, tryInfo{name: s.Catch.Name, never: s.Catch.Never})
				walk(s.Body, loops, with(regions, region{try: id, match: -1}))
				walk(s.Catch.Body, loops, with(regions, region{try: id, catch: true, match: -1}))
			default:
				for _, b := range blocks {
					inner := with(regions, region{try: -1, match: id, arm: b.Arm})
					body := b.Body.Statements
					if v, ok := b.ValueStmt(); ok {
						body = append(append([]ir.Statement(nil), body...), v)
					}
					walk(body, loops, inner)
				}
			}
		}
	}
	walk(stmts, nil, nil)
	return tries
}

// mapStmts は配線の文を fn の結果で置換する（disjoint / for / try は中身へ降り、match アーム内は fn が mapArmBlocks で辿る）。
func mapStmts(stmts []ir.Statement, fn func(st ir.Statement) ir.Statement) {
	for i, st := range stmts {
		switch s := st.(type) {
		case ir.DisjointStmt:
			for _, arm := range s.Arms {
				mapStmts(arm.Statements, fn)
			}
		case ir.ForStmt:
			mapStmts(s.Body, fn)
		case ir.TryStmt:
			mapStmts(s.Body, fn)
			mapStmts(s.Catch.Body, fn)
		default:
			stmts[i] = fn(st)
		}
	}
}

func mapArmBlocks(arms []ir.MatchArm, fn func(st ir.Statement) ir.Statement, mapExpr func(e ir.Expr) ir.Expr) []ir.MatchArm {
	out := append([]ir.MatchArm(nil), arms...)
	for j := range out {
		b, ok := out[j].Body.(ir.BlockBody)
		if !ok {
			continue
		}
		b.Statements = append([]ir.Statement(nil), b.Statements...)
		mapStmts(b.Statements, fn)
		if b.Value != nil {
			b.Value = mapExpr(b.Value)
		}
		out[j].Body = b
	}
	return out
}

func stmtExpr(st ir.Statement) (expr ir.Expr, span ir.Span, ok bool) {
	switch s := st.(type) {
	case ir.ValStmt:
		if s.Expr == nil {
			return nil, s.Span, false
		}
		return s.Expr, s.Span, true
	case ir.AssignStmt:
		return s.Expr, s.Span, true
	case ir.CollectStmt:
		return s.Expr, s.Span, true
	case ir.ReturnStmt:
		return s.Expr, s.Span, true
	case ir.CallStmt:
		return ir.CallExpr{Call: s.Call}, s.Span, true
	case ir.MatchStmt:
		return ir.MatchExpr{Match: s.Match}, s.Span, true
	case ir.ArmValueStmt:
		return s.Expr, s.Span, s.Expr != nil
	}
	return nil, ir.Span{}, false
}

func withExpr(st ir.Statement, e ir.Expr) ir.Statement {
	switch s := st.(type) {
	case ir.ValStmt:
		s.Expr = e
		return s
	case ir.AssignStmt:
		s.Expr = e
		return s
	case ir.CollectStmt:
		s.Expr = e
		return s
	case ir.ReturnStmt:
		s.Expr = e
		return s
	case ir.CallStmt:
		if c, ok := e.(ir.CallExpr); ok {
			s.Call = c.Call
		}
		return s
	case ir.MatchStmt:
		if m, ok := e.(ir.MatchExpr); ok {
			s.Match = m.Match
		}
		return s
	}
	return st
}

func subset(a, b []int) bool {
	for _, x := range a {
		found := false
		for _, y := range b {
			if x == y {
				found = true
				break
			}
		}
		if !found {
			return false
		}
	}
	return true
}

func shares(a, b []int) bool {
	for _, x := range a {
		for _, y := range b {
			if x == y {
				return true
			}
		}
	}
	return false
}
