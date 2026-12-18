package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type armCall struct {
	ref callRef
	sig *sigState
}

// armInfo は disjoint アーム一つの例外・効果・読み書きの集計。
type armInfo struct {
	throwing  []armCall
	effectful []armCall
	writes    map[string][]armCall
	states    []string
	reads     []string
}

// checkDisjoint は DISJ_REQ1〜DISJ_REQ3（disjoint のアーム間と disjoint for の回間の競合）を検査する。
func checkDisjoint(ix *index, c *computer, r *reporter) {
	for _, o := range ix.ops {
		if o.Body == nil || c.cyclic[o.Name] {
			continue
		}
		ns := ix.namespaceOf(o.Name)
		rethrown := c.rethrowSigs(o, ns)
		walkStmts(o.Body.Statements, func(st ir.Statement, _ []int) {
			switch s := st.(type) {
			case ir.DisjointStmt:
				arms := make([]armInfo, len(s.Arms))
				for i, arm := range s.Arms {
					arms[i] = c.armInfo(arm.Statements, ns, rethrown)
				}
				for i := range arms {
					for j := range arms {
						if i != j {
							c.checkArmPair(&arms[i], &arms[j], i < j, s.Span, "", r)
						}
					}
				}
			case ir.ForStmt:
				if s.Disjoint {
					info := c.armInfo(s.Body, ns, rethrown)
					c.checkArmPair(&info, &info, true, s.Span, s.Var, r)
				}
			}
		})
	}
}

// rethrowSigs は本体内の `throw e` の Sc を位置で引ける表を返す（アーム単独では囲む try が見えないため）。
func (c *computer) rethrowSigs(o *ir.Op, ns string) map[ir.Span]*sigState {
	info := c.blockStep(o.Body, ns, newSigState(), declared(o), o.Throws)
	out := map[ir.Span]*sigState{}
	for i, r := range info.rows {
		for j, cr := range r.calls {
			if cr.rethrow != "" && j < len(info.sigs[i]) {
				out[cr.call.Span] = info.sigs[i][j]
			}
		}
	}
	return out
}

// armInfo はアームの文列から E / F / W / R を集める（アーム内の try で受ける例外は E に入れない）。
func (c *computer) armInfo(stmts []ir.Statement, ns string, rethrown map[ir.Span]*sigState) armInfo {
	info := armInfo{writes: map[string][]armCall{}}
	for _, row := range rowsOf(&ir.Wiring{Statements: stmts}) {
		for _, cr := range row.calls {
			sig := c.callSig(cr, ns)
			if cr.rethrow != "" {
				sig = rethrown[cr.call.Span]
			}
			if sig == nil {
				continue
			}
			ac := armCall{ref: cr, sig: sig}
			if len(sig.E) > 0 && row.catcher() < 0 {
				info.throwing = append(info.throwing, ac)
			}
			if len(sig.F) > 0 {
				info.effectful = append(info.effectful, ac)
			}
			for _, e := range sig.F {
				for _, state := range c.ix.effectWrites(e) {
					if _, seen := info.writes[state]; !seen {
						info.states = append(info.states, state)
					}
					if !containsCall(info.writes[state], ac) {
						info.writes[state] = append(info.writes[state], ac)
					}
				}
			}
		}
	}
	info.reads = c.stmtReads(stmts)
	return info
}

func containsCall(list []armCall, ac armCall) bool {
	for _, x := range list {
		if x.ref.call.Span == ac.ref.call.Span {
			return true
		}
	}
	return false
}

func (ix *index) effectWrites(e ir.EffectRef) []string {
	switch x := e.(type) {
	case ir.NamedEffect:
		if eff := ix.effect(x.Effect); eff != nil {
			return eff.Writes
		}
	case ir.DirectEffect:
		return []string{x.State}
	}
	return nil
}

// checkArmPair はアーム組（disjoint for では同一アーム）を検査する。first は対称規則 DISJ_REQ3 の重複報告を防ぐ。
func (c *computer) checkArmPair(a, b *armInfo, first bool, at ir.Span, loopVar string, r *reporter) {
	if len(a.throwing) > 0 && len(b.effectful) > 0 {
		x, e := a.throwing[0], b.effectful[0]
		msg := "disjoint に、例外を出しうるアームと、効果を持つ、別のアームがある（順を入れ替えると、例外のときに、起きている効果が変わる。直列に書く）"
		if loopVar != "" {
			msg = "disjoint for のブロックが、例外を出しうるのに、効果を持つ（回の順を入れ替えると、例外のときに、起きている効果が変わる。disjoint を外して、直列の for にする）"
		}
		r.report(diag.Error, "DISJ_REQ1", at, msg, []related{
			{span: x.ref.call.Span, msg: sprintf("例外を出しうる: %s", strings.Join(x.sig.E, ", "))},
			{span: e.ref.call.Span, msg: sprintf("効果を持つ: %s", joinEffects(e.sig.F))},
		}, nil)
	}
	for _, state := range a.states {
		if !contains(b.reads, state) {
			continue
		}
		msg := sprintf("disjoint で、あるアームが効果で書く状態 %s を、別のアームが読んでいる（順を入れ替えると、読む値が変わる。直列に書く）", state)
		if loopVar != "" {
			msg = sprintf("disjoint for のブロックが、効果で書く状態 %s を、読んでいる（回の順を入れ替えると、読む値が変わる。disjoint を外して、直列の for にする）", state)
		}
		r.report(diag.Error, "DISJ_REQ2", at, msg, []related{
			{span: a.writes[state][0].ref.call.Span, msg: sprintf("%s に書く", state)},
		}, nil)
	}
	if !first {
		return
	}
	for _, state := range a.states {
		if _, both := b.writes[state]; !both {
			continue
		}
		if reason, at2 := c.rowConflict(state, a.writes[state], b.writes[state], loopVar); reason != "" {
			msg := sprintf("disjoint で、二つのアームが、同じ状態 %s に、効果を持つ: %s（同じ行に書くと、順で、結果が変わる。直列に書く）", state, reason)
			if loopVar != "" {
				msg = sprintf("disjoint for のブロックが、状態 %s に、効果を持つ: %s（回どうしが、同じ行に書きうる。disjoint を外して、直列の for にする）", state, reason)
			}
			r.report(diag.Error, "DISJ_REQ3", at, msg, []related{{span: at2, msg: sprintf("%s に書く", state)}}, nil)
		}
	}
}

func joinEffects(es []ir.EffectRef) string {
	names := make([]string, len(es))
	for i, e := range es {
		names[i] = ir.Text(e)
	}
	return strings.Join(names, ", ")
}

// rowConflict は同一状態への書き込みが行単位で衝突するか検査する（disjoint for では全呼び出しが loopVar 由来の行を受け取る必要がある）。
func (c *computer) rowConflict(state string, as, bs []armCall, loopVar string) (string, ir.Span) {
	st := c.ix.state(state)
	if st == nil || st.Shape != ir.StateList || st.Element == nil {
		return "並び（list）の状態でないので、行がない", as[0].ref.call.Span
	}
	rowOf := func(ac armCall) (ir.Atom, bool) { return c.rowArg(ac.ref.call, st.Element) }
	var av, bv []ir.Atom
	for _, ac := range as {
		v, ok := rowOf(ac)
		if !ok {
			return "行を受け取らない呼び出しがある（比べる値がない）", ac.ref.call.Span
		}
		av = append(av, v)
	}
	if loopVar != "" {
		for i, v := range av {
			if n, ok := v.(ir.NameAtom); !ok || len(n.Path) == 0 || n.Path[0] != loopVar {
				return sprintf("渡した値が、for の変数 %s から始まらない（どの回も、同じ値を渡す）", loopVar), as[i].ref.call.Span
			}
		}
		return "", ir.Span{}
	}
	for _, ac := range bs {
		v, ok := rowOf(ac)
		if !ok {
			return "行を受け取らない呼び出しがある（比べる値がない）", ac.ref.call.Span
		}
		bv = append(bv, v)
	}
	for i, x := range av {
		for _, y := range bv {
			if sameAtom(x, y) {
				return "同じ値を渡している", as[i].ref.call.Span
			}
		}
	}
	return "", ir.Span{}
}

// rowArg は呼び出しが状態の行（要素型 elem またはその絞り込み型）を受け取る引数に渡した値を返す。
func (c *computer) rowArg(call ir.Call, elem ir.Type) (ir.Atom, bool) {
	var names []string
	switch callee := call.Callee.(type) {
	case ir.EffectCallee:
		switch e := callee.Effect.(type) {
		case ir.NamedEffect:
			eff := c.ix.effect(e.Effect)
			if eff == nil {
				return nil, false
			}
			for _, p := range eff.Params {
				if sameType(stripCase(p.Type), elem) {
					names = append(names, p.Name)
				}
			}
		case ir.DirectEffect:
			// 値を取る操作の引数名は "value"。型は渡した値から決まらないので行の並びでなければ行と見る
			if e.Operation == ir.OpDelete {
				return nil, false
			}
			names = append(names, "value")
		}
	case ir.OpCallee:
		o := c.ix.op(callee.Op)
		if o == nil {
			return nil, false
		}
		for _, p := range o.Params {
			if sameType(stripCase(p.Type), elem) {
				names = append(names, p.Name)
			}
		}
	}
	if len(names) != 1 {
		return nil, false
	}
	for _, a := range call.Args {
		if a.Param == names[0] {
			return a.Value, a.Value != nil
		}
	}
	return nil, false
}

func stripCase(t ir.Type) ir.Type {
	if ct, ok := t.(ir.CaseType); ok {
		return ct.Of
	}
	return t
}

// sameAtom は二つの Atom が同じ変数・状態の同じパスを指すか（リテラルとレコードリテラルは常に false）。
func sameAtom(x, y ir.Atom) bool {
	switch a := x.(type) {
	case ir.NameAtom:
		b, ok := y.(ir.NameAtom)
		return ok && strings.Join(a.Path, ".") == strings.Join(b.Path, ".")
	case ir.StateAtom:
		b, ok := y.(ir.StateAtom)
		return ok && a.State == b.State && strings.Join(a.Path, ".") == strings.Join(b.Path, ".")
	}
	return false
}

// sameType は正規化済みの二つの型を表示文字列で比較する。
func sameType(a, b ir.Type) bool {
	return a != nil && b != nil && ir.Text(a) == ir.Text(b)
}
