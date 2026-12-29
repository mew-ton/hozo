package gobase

import (
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// match は分類に応じた分岐（if / switch）を出力する（modeConst は `var x T` を前置、modeAssign は既存変数へ代入: GO_REQ8）。
func (b *bodyGen) match(m *ir.Match, mode matchMode, bindName string, typ ir.Type, rest []ir.Statement) {
	if cs, caught := m.Subject.(ir.CaughtSubject); caught {
		x := ""
		if mode == modeConst || mode == modeAssign {
			if typ == nil {
				b.e.errorf(codeInternal, b.op.Name, "op %s の配線の `val %s = match` の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name, bindName)
				return
			}
			if mode == modeAssign {
				l, _ := b.lookupVar(bindName)
				x = l.expr
			} else {
				x = golang.LocalName(bindName, b.e.reserved)
				b.taken[x] = true
			}
		}
		b.line("// match (" + cs.Name + " by " + m.Classify + ")")
		inner := mode
		if mode == modeConst {
			b.line("var " + x + " " + b.f.goType(typ))
		}
		if mode == modeAssign {
			inner = modeConst
		}
		b.caughtSwitch(m, cs, inner, x, typ)
		if mode == modeConst {
			b.scopes[len(b.scopes)-1].vars[bindName] = local{expr: x, typ: typ}
			b.markUnused(x, bindName, rest)
		}
		return
	}
	p := b.plan(m)
	if p == nil {
		return
	}
	x := ""
	t := typ
	if mode == modeConst || mode == modeAssign {
		if t == nil {
			t = b.matchType(p)
		}
		if t == nil {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線の `val %s = match` の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name, bindName)
			return
		}
		if mode == modeAssign {
			l, _ := b.lookupVar(bindName)
			x = l.expr
		} else {
			x = golang.LocalName(bindName, b.e.reserved)
			b.taken[x] = true
		}
	}
	b.matchHead(m)
	if mode == modeConst {
		b.line("var " + x + " " + b.f.goType(t))
	}
	inner := mode
	if mode == modeAssign {
		inner = modeConst // アームの本体は、val x = match と同じ（x に入れる）
	}
	switch p.form {
	case "nil", "len", "bool":
		b.matchIf(p, inner, x, t)
	case "optbool":
		b.matchThree(p, inner, x, t)
	default:
		b.matchSwitch(p, inner, x, t)
	}
	if mode == modeConst {
		b.scopes[len(b.scopes)-1].vars[bindName] = local{expr: x, typ: t}
		b.markUnused(x, bindName, rest)
	}
}

func (b *bodyGen) matchHead(m *ir.Match) {
	if a := m.SubjectAtom(); a != nil {
		b.line("// match (" + subjectText(a) + " by " + m.Classify + ")")
	} else {
		b.line("// match (by " + m.Classify + ")")
	}
}

func (b *bodyGen) matchInto(m *ir.Match, v string, typ ir.Type) {
	if cs, caught := m.Subject.(ir.CaughtSubject); caught {
		if typ == nil {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、集める match の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name)
			return
		}
		b.line("// match (" + cs.Name + " by " + m.Classify + ")")
		b.line("var " + v + " " + b.f.goType(typ))
		b.caughtSwitch(m, cs, modeConst, v, typ)
		return
	}
	p := b.plan(m)
	if p == nil {
		return
	}
	t := typ
	if t == nil {
		t = b.matchType(p)
	}
	if t == nil {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、集める match の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name)
		return
	}
	b.matchHead(m)
	b.line("var " + v + " " + b.f.goType(t))
	switch p.form {
	case "nil", "len", "bool":
		b.matchIf(p, modeConst, v, t)
	case "optbool":
		b.matchThree(p, modeConst, v, t)
	default:
		b.matchSwitch(p, modeConst, v, t)
	}
}

// matchIf は 2 分岐の if を出力する（アーム記述順に関わらず値あり側を if 枝にする）。
func (b *bodyGen) matchIf(p *matchPlan, mode matchMode, x string, t ir.Type) {
	m := p.m
	valueCase, otherCase := ir.CaseHasItems, ir.CaseEmpty
	if m.Classify == ir.ClassifyNullable {
		valueCase, otherCase = ir.CaseSome, ir.CaseNone
	}
	if p.classify != nil {
		valueCase, otherCase = "", ""
		for _, cs := range p.classify.Cases {
			if cs.IsElse() || cs.Name == ir.Val(p.classify.Absent) {
				otherCase = cs.Name
			} else {
				valueCase = cs.Name
			}
		}
	}
	if p.form == "bool" {
		valueCase, otherCase = "", ""
		rest := ""
		for _, cs := range p.classify.Cases {
			switch lit := literalOf(cs); {
			case cs.IsElse():
				rest = cs.Name
			case lit != nil && *lit:
				valueCase = cs.Name
			case lit != nil:
				otherCase = cs.Name
			}
		}
		if valueCase == "" {
			valueCase = rest
		}
		if otherCase == "" {
			otherCase = rest
		}
	}
	var valueArm, otherArm *ir.MatchArm
	if valueCase != "" {
		valueArm = armFor(m, valueCase)
	}
	if otherCase != "" {
		otherArm = armFor(m, otherCase)
	}
	if (valueArm == nil && (p.form != "bool" || valueCase != "")) || (otherCase != "" && otherArm == nil) || (valueArm == nil && otherArm == nil) {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の match（%s）のアームが、すべてのケースを尽くしていない（検査を通った IR には来ないはずの形）", b.op.Name, m.Classify)
		return
	}
	cond, neg := p.subject+" != nil", p.subject+" == nil"
	if p.form == "len" {
		cond, neg = "len("+p.subject+") != 0", "len("+p.subject+") == 0"
	}
	if p.form == "bool" {
		cond, neg = p.subject, "!"+p.subject
	}
	if valueArm == otherArm {
		// 単一アームが両ケースを受ける場合は分岐せず本体のみ出力する
		text, terminated := b.branch(p, valueArm, mode, x, t, false)
		if text == "" && p.freshState {
			b.line("_ = " + p.subject)
		}
		b.buf.WriteString(text)
		b.terminated = terminated
		return
	}
	otherBranch := func() (string, bool) {
		if otherArm == nil {
			return b.errorBranch(m.Classify), true
		}
		return b.branch(p, otherArm, mode, x, t, true)
	}
	valueBranch := func() (string, bool) {
		if valueArm == nil {
			return b.errorBranch(m.Classify), true
		}
		return b.branch(p, valueArm, mode, x, t, true)
	}
	if mode == modeReturn {
		// 全枝が return で終わる場合は else を省いてフラットに続ける
		b.depth++
		value, _ := valueBranch()
		b.depth--
		b.line("if " + cond + " {")
		b.buf.WriteString(value)
		b.line("}")
		other, _ := otherBranch()
		b.buf.WriteString(other)
		b.terminated = true
		return
	}
	b.depth++
	value, valueEnds := valueBranch()
	other, otherEnds := otherBranch()
	b.depth--
	switch {
	case value != "" && other != "":
		b.line("if " + cond + " {")
		b.buf.WriteString(value)
		b.line("} else {")
		b.buf.WriteString(other)
		b.line("}")
		b.terminated = valueEnds && otherEnds
	case value != "":
		b.line("if " + cond + " {")
		b.buf.WriteString(value)
		b.line("}")
	case other != "":
		b.line("if " + neg + " {")
		b.buf.WriteString(other)
		b.line("}")
	case p.freshState:
		b.line("_ = " + p.subject)
	}
}
