package check

import "github.com/mew-ton/hozo/plugins/language/go/ir"

// walkStmts は、配線の文を、辿る順（main/spec/check.hozo「Sig(O, v)」の手順 0）に、fn に渡す:
// 書いた順で、中のブロックにも入る。for は、文そのものの後に、ブロックの文を上から。disjoint は、文そのものの後に、
// アームを書いた順に、アームの中の文を上から。match は、文そのものの後に、アームを書いた順に、アームのブロックの文を上から
// （値を返すアームの値の式は、ブロックの最後の ir.ArmValueStmt として）。loops は、その文を囲んでいる for の番号（外から内へ。本体の中で一意）。
func walkStmts(stmts []ir.Statement, fn func(st ir.Statement, loops []int)) {
	walkAll(stmts, func(st ir.Statement, loops []int, _ []region, _ int) { fn(st, loops) })
}

// region は、文を囲んでいるブロック一つ: 例外を受ける文のブロック（main/spec/check.hozo「Sig(O, v)」の「例外を受ける文」）か、
// match のアームのブロック（同「match のアームのブロック」）。例外を受ける文なら、try は、その文の番号（本体の中で一意。tryInfo の添字）、
// catch は、catch のブロックか（偽なら、try のブロック）で、match は -1。アームのブロックなら、match は、その match の番号（本体の中で一意）、
// arm は、アームの番号で、try は -1。
type region struct {
	try   int
	catch bool
	match int
	arm   int
}

// isArm は、アームのブロックか（偽なら、例外を受ける文のブロック）。
func (rg region) isArm() bool { return rg.match >= 0 }

// tryInfo は、例外を受ける文一つ: 受けた例外の名前と、catch のブロックが「返らない」か（Catch.never）。
type tryInfo struct {
	name  string
	never bool
}

// walkAll は、walkStmts に、文を囲んでいる、例外を受ける文のブロック（外から内へ）を足したもの。try は、文そのものの後に、
// try のブロックの文、catch のブロックの文の順に辿る。戻り値は、辿った、例外を受ける文（番号の順）。
// match は、文の式の match が、アームのブロックを持つなら、その match の番号（region.match）。なければ -1。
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

// mapStmts は、配線の文を、辿る順に、fn の結果で置き換える（中のブロックの文も、その場で置き換える）。
// fn は、disjoint と for と try には、呼ばれない（中の文に、呼ばれる）。match のアームのブロックの中には、入らない:
// 文の式ごと fn に渡すので、アームのブロックの中は、fn が、mapArmBlocks で辿る。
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

// mapArmBlocks は、match のアームのブロックの文を mapStmts で、値の式を mapExpr で置き換えた、アームの並び（写し）。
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

// stmtExpr は、文の式と位置。式を持たない文（空の val、disjoint、for）は ok が偽。ir.ArmValueStmt は、その式。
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

// withExpr は、文の式を e に置き換えた文。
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

// subset は a の for が、どれも b にあるか。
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

// shares は a と b に、同じ for があるか。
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
