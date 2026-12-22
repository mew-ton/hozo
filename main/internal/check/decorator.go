package check

import (
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkDecorators は DEC_REQ4 / DEC_REQ6 / DEC_REQ20 / DEC_REQ21 / DEC_REQ23 を検査する。
func checkDecorators(ix *index, c *computer, r *reporter) {
	for i := range ix.p.Namespaces {
		for _, d := range ix.p.Namespaces[i].Decls {
			dec, ok := ir.As[ir.Decorator](d)
			if !ok || dec.Alias != nil {
				continue
			}
			checkDec6(dec, r)
		}
	}
	for i, o := range ix.ops {
		checkDec4(ix, o, r)
		checkDec29(ix, o, r)
		checkDec24(ix, o, ix.opsNS[i], r)
		checkDec25(ix, o, r)
		checkDec27(ix, o, r)
	}
}

// checkDec27 は DEC_REQ23（catch が返らないでないデコレータを値を返す op に付けた。受けた後に返す値がない）。
func checkDec27(ix *index, o *ir.Op, r *reporter) {
	if o.Returns == nil {
		return
	}
	for ai := range o.Decorators {
		app := &o.Decorators[ai]
		d, _ := ix.decorator(app.Decorator)
		if d == nil || d.Body == nil {
			continue
		}
		reported := false
		ir.WalkStatements(d.Body.Statements, func(st ir.Statement) {
			try, ok := st.(ir.TryStmt)
			if !ok || reported || try.Catch.Never || len(try.Body) == 0 {
				return
			}
			if cs, isCall := try.Body[0].(ir.CallStmt); isCall && cs.Call.IsProceed() {
				reported = true
				r.report(diag.Error, "DEC_REQ23", app.Span, sprintf("デコレータ %s の本体は、包んだ関数の呼び出しの例外を受けて、投げずに終わる道を持つので、値を返す op %s には付けられない（受けた後に、返す値がない）", d.Name, o.Name),
					[]related{{span: try.Catch.Span, msg: "投げずに終わりうる catch"}}, nil)
			}
		})
	}
}

// checkDec25 は DEC_REQ21（never op に付けたデコレータ本体の包んだ関数呼び出しの後ろに到達不能な文がある）。
func checkDec25(ix *index, o *ir.Op, r *reporter) {
	if !ir.IsNever(o.Returns) {
		return
	}
	for ai := range o.Decorators {
		app := &o.Decorators[ai]
		d, _ := ix.decorator(app.Decorator)
		if d == nil || d.Body == nil {
			continue
		}
		if call, next, ok := proceedTail(d.Body.Statements); ok {
			r.report(diag.Error, "DEC_REQ21", app.Span, sprintf("デコレータ %s の本体は、包んだ関数の呼び出しの後ろに、文を持つので、never を返す op %s には付けられない（op は、いつも、例外を投げるので、後ろの文が、評価されない）", d.Name, o.Name),
				[]related{{span: call, msg: "包んだ関数の呼び出し"}, {span: next, msg: "評価されない文"}}, nil)
		}
	}
}

// proceedTail は包んだ関数の呼び出しの直後に続く最初の文の位置を返す。
func proceedTail(stmts []ir.Statement) (call, next ir.Span, ok bool) {
	for i, st := range stmts {
		var found bool
		switch s := st.(type) {
		case ir.TryStmt:
			if call, next, ok = proceedTail(s.Body); ok {
				return call, next, true
			}
			found = hasProceed(s.Body)
			call = s.Span
		case ir.ForStmt:
			if call, next, ok = proceedTail(s.Body); ok {
				return call, next, true
			}
			found = hasProceed(s.Body)
			call = s.Span
		case ir.DisjointStmt:
			for _, arm := range s.Arms {
				if call, next, ok = proceedTail(arm.Statements); ok {
					return call, next, true
				}
				found = found || hasProceed(arm.Statements)
			}
			call = s.Span
		default:
			for _, b := range ir.StatementArmBlocks(st) {
				if call, next, ok = proceedTail(b.Body.Statements); ok {
					return call, next, true
				}
			}
			found = proceeds(st)
			_, call, _ = stmtExpr(st)
		}
		if !found {
			continue
		}
		if i < len(stmts)-1 {
			return call, stmtSpan(stmts[i+1]), true
		}
		return ir.Span{}, ir.Span{}, false
	}
	return ir.Span{}, ir.Span{}, false
}

func proceeds(st ir.Statement) bool {
	expr, _, ok := stmtExpr(st)
	if !ok {
		return false
	}
	switch e := expr.(type) {
	case ir.CallExpr:
		return e.Call.IsProceed()
	case ir.MatchExpr:
		for _, arm := range e.Match.Arms {
			switch b := arm.Body.(type) {
			case ir.CallExpr:
				if b.Call.IsProceed() {
					return true
				}
			case ir.BlockBody:
				if hasProceed(b.Statements) {
					return true
				}
			}
		}
	}
	return false
}

func hasProceed(stmts []ir.Statement) bool {
	found := false
	ir.WalkStatements(stmts, func(st ir.Statement) {
		found = found || proceeds(st)
	})
	return found
}

func stmtSpan(st ir.Statement) ir.Span {
	switch s := st.(type) {
	case ir.TryStmt:
		return s.Span
	case ir.ForStmt:
		return s.Span
	case ir.DisjointStmt:
		return s.Span
	case ir.ThrowStmt:
		return s.Span
	}
	_, span, _ := stmtExpr(st)
	return span
}

// checkDec24 は DEC_REQ20（本体のあるデコレータを別名前空間の op に付け、その名前空間から呼べないものに触れている）。
func checkDec24(ix *index, o *ir.Op, ns string, r *reporter) {
	for ai := range o.Decorators {
		app := &o.Decorators[ai]
		d, _ := ix.decorator(app.Decorator)
		if d == nil || d.Body == nil || ix.namespaceOf(d.Name) == ns {
			continue
		}
		var rel []related
		var whats []string
		hit := func(what string, span ir.Span) {
			whats = appendUnique(whats, what)
			rel = append(rel, related{span: span, msg: what})
		}
		for _, row := range rowsOf(d.Body) {
			for _, cr := range row.calls {
				switch callee := cr.call.Callee.(type) {
				case ir.OpCallee:
					if op := ix.op(callee.Op); op != nil && !op.Exported && ix.namespaceOf(op.Name) != ns {
						hit("export のない op "+op.Name, cr.call.Span)
					}
				case ir.ReadCallee:
					if ix.namespaceOf(callee.Read) != ns {
						hit("read "+callee.Read, cr.call.Span)
					}
				case ir.EffectCallee:
					if callee.Effect != nil {
						hit("効果 "+ir.Text(callee.Effect), cr.call.Span)
					}
				}
			}
		}
		ir.WalkStatements(d.Body.Statements, func(st ir.Statement) {
			for _, at := range stmtAtoms(st) {
				for _, state := range atomStates(at.atom) {
					hit("状態 "+state, at.span)
				}
			}
			expr, ok := ir.StatementExpr(st)
			if !ok {
				return
			}
			if m, ok := expr.(ir.MatchExpr); ok {
				if state, ok := m.Match.SubjectState(); ok {
					hit("状態 "+state, m.Match.Span)
				} else if _, owned := m.Match.Subject.(ir.ClassifyOwnedSubject); owned {
					hit("状態の分類 "+m.Match.Classify, m.Match.Span)
				}
			}
		})
		if len(whats) == 0 {
			continue
		}
		r.report(diag.Error, "DEC_REQ20", app.Span, sprintf("デコレータ %s の本体は、名前空間 %s の配線からは呼べないものに触れているので、op %s には付けられない: %s。別の名前空間の op に付けるデコレータの本体が呼べるのは、export の op だけ", d.Name, ns, o.Name, joinNames(whats)), rel, nil)
	}
}

type spannedAtom struct {
	atom ir.Atom
	span ir.Span
}

// stmtAtoms は文直下に書いた Atom を返す（ブロック内部と match の対象は含まない）。
func stmtAtoms(st ir.Statement) []spannedAtom {
	var out []spannedAtom
	call := func(c ir.Call) {
		for _, a := range c.Args {
			out = append(out, spannedAtom{a.Value, c.Span})
		}
	}
	if ts, ok := st.(ir.ThrowStmt); ok {
		for _, a := range ts.Throw.Args {
			out = append(out, spannedAtom{a.Value, ts.Span})
		}
		return out
	}
	expr, span, ok := stmtExpr(st)
	if !ok {
		return nil
	}
	switch e := expr.(type) {
	case ir.CallExpr:
		call(e.Call)
	case ir.AtomExpr:
		out = append(out, spannedAtom{e.Atom, span})
	case ir.MatchExpr:
		for _, arm := range e.Match.Arms {
			switch b := arm.Body.(type) {
			case ir.CallExpr:
				call(b.Call)
			case ir.AtomExpr:
				out = append(out, spannedAtom{b.Atom, span})
			case ir.ThrowBody:
				for _, a := range b.Args {
					out = append(out, spannedAtom{a.Value, b.Span})
				}
			}
		}
	}
	return out
}

// checkDec4 は DEC_REQ4（catches ... ignores のデコレータを値を返す op に付けた）。
func checkDec4(ix *index, o *ir.Op, r *reporter) {
	if o.Returns == nil {
		return
	}
	for ai := range o.Decorators {
		app := &o.Decorators[ai]
		d, _ := ix.decorator(app.Decorator)
		if d == nil {
			continue
		}
		for _, cl := range d.Catches {
			if cl.Mode == ir.Ignores {
				r.errorAt("DEC_REQ4", app.Span, sprintf("@%s は ignores を持つので、値を返す op %s には付けられない", shortName(app.Decorator), o.Name))
				break
			}
		}
	}
}

// checkCaught は、適用 app の catches の例外 x を、デコレータを当てる前の o の型と比べる: 型にない例外は DEC_REQ14、
// recovers で吸収する例外に、kept でない効果があれば DEC_REQ5。
func (c *computer) checkCaught(o *ir.Op, app *ir.Application, mode ir.CatchMode, x string) {
	kept, ok := c.before[o]
	if !ok {
		return
	}
	own := kept.own
	if !contains(own.Exceptions, x) {
		checkDec16(o, app, x, c.r)
		return
	}
	if mode != ir.Recovers {
		return
	}
	var lost []string
	for _, rel := range own.Relations {
		if rel.Exception == x && rel.State != ir.Kept {
			lost = append(lost, ir.Text(rel.Effect))
		}
	}
	if len(lost) > 0 {
		checkDec5(o, app, x, lost, c.r)
	}
}

// checkDec29 は DEC_REQ29（同じ例外を catches で受けるデコレータを、一つの op に二つ以上付けた）。
func checkDec29(ix *index, o *ir.Op, r *reporter) {
	var caught []string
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
		var own, again []string
		for _, cl := range d.Catches {
			for _, raw := range cl.Exceptions {
				for _, x := range subst(raw) {
					own = appendUnique(own, x)
					if contains(caught, x) {
						again = appendUnique(again, x)
					}
				}
			}
		}
		if len(again) > 0 {
			r.warnAt("DEC_REQ29", app.Span, sprintf("@%s は %s を受けるが、%s に付けた、前のデコレータも、同じ例外を受ける（デコレータは、どれも、元の関数だけを見る）", shortName(app.Decorator), joinNames(again), o.Name))
		}
		for _, x := range own {
			caught = appendUnique(caught, x)
		}
	}
}

// checkDec5 は DEC_REQ5（recovers で吸収する例外に、kept でない効果がある）。
func checkDec5(o *ir.Op, app *ir.Application, x string, lost []string, r *reporter) {
	r.warnAt("DEC_REQ5", app.Span, sprintf("@%s は %s を recovers で吸収するが、%s のとき効果 %s は不明なので、%s の成功のアームでも不明になる", shortName(app.Decorator), x, x, joinNames(lost), o.Name))
}

// checkDec6 は DEC_REQ6（一つのデコレータ宣言の catches と throws に同じ例外がある）。
func checkDec6(d *ir.Decorator, r *reporter) {
	var same []string
	for _, c := range d.Catches {
		for _, x := range c.Exceptions {
			for _, t := range d.Throws {
				if contains(t.Exceptions, x) {
					same = appendUnique(same, x)
				}
			}
		}
	}
	if len(same) > 0 {
		r.warnAt("DEC_REQ6", d.Span, sprintf("%s は %s を吸収して投げ直すので、差し引きがゼロになる", d.Name, joinNames(same)))
	}
}

// checkDec16 は DEC_REQ14（catches の例外が、デコレータを当てる前の型にない）。
func checkDec16(o *ir.Op, app *ir.Application, x string, r *reporter) {
	r.warnAt("DEC_REQ14", app.Span, sprintf("@%s は %s を吸収するが、%s は、デコレータを当てる前に %s を投げない", shortName(app.Decorator), x, o.Name, x))
}
