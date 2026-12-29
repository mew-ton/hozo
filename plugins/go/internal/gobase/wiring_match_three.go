package gobase

import (
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// matchThree は boolean? 対象の literal 分類を値なし switch で 3 分岐する（GO_REQ8）。
func (b *bodyGen) matchThree(p *matchPlan, mode matchMode, x string, t ir.Type) {
	m, c := p.m, p.classify
	var trueCase, falseCase, rest string
	for _, cs := range c.Cases {
		switch lit := literalOf(cs); {
		case cs.IsElse():
			rest = cs.Name
		case lit != nil && *lit:
			trueCase = cs.Name
		case lit != nil:
			falseCase = cs.Name
		}
	}
	if trueCase == "" {
		trueCase = rest
	}
	if falseCase == "" {
		falseCase = rest
	}
	type group struct {
		arm   *ir.MatchArm
		sides [3]bool
	}
	var groups []*group
	for side, name := range []string{trueCase, falseCase, rest} {
		var arm *ir.MatchArm
		if name != "" {
			if arm = armFor(m, name); arm == nil {
				b.e.errorf(codeInternal, b.op.Name, "op %s の配線の match（%s）のアームが、すべてのケースを尽くしていない（検査を通った IR には来ないはずの形）", b.op.Name, m.Classify)
				return
			}
		}
		var g *group
		for _, have := range groups {
			if have.arm == arm {
				g = have
			}
		}
		if g == nil {
			g = &group{arm: arm}
			groups = append(groups, g)
		}
		g.sides[side] = true
	}
	if len(groups) == 1 && groups[0].arm != nil {
		text, terminated := b.branch(p, groups[0].arm, mode, x, t, false)
		if text == "" && p.freshState {
			b.line("_ = " + p.subject)
		}
		b.buf.WriteString(text)
		b.terminated = terminated
		return
	}
	s := p.subject
	b.line("switch {")
	allEnd := true
	for i, g := range groups {
		switch {
		case i == len(groups)-1:
			b.line("default:")
		case g.sides == [3]bool{true, false, false}:
			b.line("case " + s + " != nil && *" + s + ":")
		case g.sides == [3]bool{false, true, false}:
			b.line("case " + s + " != nil && !*" + s + ":")
		case g.sides == [3]bool{true, true, false}:
			b.line("case " + s + " != nil:")
		default: // 真と、値がない（最後でない節が持ちうる組は、この四つだけ）
			b.line("case " + s + " == nil || *" + s + ":")
		}
		b.depth++
		if g.arm == nil {
			b.buf.WriteString(b.errorBranch(m.Classify))
		} else {
			text, ends := b.branch(p, g.arm, mode, x, t, true)
			b.buf.WriteString(text)
			allEnd = allEnd && ends
		}
		b.depth--
	}
	b.line("}")
	b.terminated = mode == modeReturn || allEnd
}

func literalOf(cs ir.ClassifyCase) *bool {
	for _, as := range cs.As {
		if lt, ok := as.Type.(ir.LiteralType); ok && as.By == ir.NarrowLiteral {
			if v, isBool := lt.Literal.(ir.BooleanLiteral); isBool {
				return &v.Value
			}
		}
	}
	return nil
}

// matchSwitch は switch 分岐を出力する（else アームも具体ケース列で case に出し、型 switch のみ末尾に default を置く）。
func (b *bodyGen) matchSwitch(p *matchPlan, mode matchMode, x string, t ir.Type) {
	e, m, c := b.e, p.m, p.classify
	order := map[string]int{}
	for i, cs := range c.Cases {
		order[cs.Name] = i
	}
	arms := make([]*ir.MatchArm, len(m.Arms))
	for i := range m.Arms {
		arms[i] = &m.Arms[i]
	}
	rank := func(a *ir.MatchArm) int {
		if len(a.Cases) == 0 {
			return len(c.Cases)
		}
		return order[a.Cases[0]]
	}
	sort.SliceStable(arms, func(i, j int) bool { return rank(arms[i]) < rank(arms[j]) })

	qualifier := b.f.im.Qualifier(e.declNS[c.Name])
	name := e.typeName(c.Name)
	switch p.form {
	case "type":
		b.line("switch " + p.subject + ".(type) {")
	case "value":
		k := b.kind()
		subject := b.convert(p.subject, p.subjectType, c.SubjectType())
		b.line(k + ", err := " + qualifier + "Classify" + name + "(ctx, o." + e.fields.classify[c.Name] + ", " + subject + ")")
		b.fail()
		b.line("switch " + k + " {")
	case "state":
		k := b.kind()
		b.line(k + ", err := Classify" + name + "(ctx, o." + e.units[c.Name].Param + ")")
		b.fail()
		b.line("switch " + k + " {")
	}
	allEnd := true
	for _, a := range arms {
		if p.form == "type" {
			var types []string
			seen := map[string]bool{}
			add := func(typ string) {
				if !seen[typ] {
					seen[typ] = true
					types = append(types, typ)
				}
			}
			u := e.unionOf(p.subjectType)
			for _, k := range a.Cases {
				cs := c.Case(k)
				if u == nil || cs == nil || len(cs.As) == 0 {
					continue
				}
				if cs.IsElse() {
					for _, arm := range e.remainingArms(u, c) {
						add(e.armGoType(b.f, u, arm))
					}
					continue
				}
				if arm, ok := e.variantArm(u, cs.As[0].Type, c.Name); ok {
					add(e.armGoType(b.f, u, arm))
				}
			}
			b.line("case " + strings.Join(types, ", ") + ":")
		} else {
			var consts []string
			for _, k := range a.Cases {
				consts = append(consts, qualifier+golang.CaseConst(name, k))
			}
			b.line("case " + strings.Join(consts, ", ") + ":")
		}
		b.depth++
		text, ends := b.branch(p, a, mode, x, t, false)
		b.depth--
		b.buf.WriteString(text)
		allEnd = allEnd && ends
	}
	if p.form == "type" {
		b.line("default:")
		b.depth++
		b.buf.WriteString(b.errorBranch(c.Name))
		b.depth--
		b.line("}")
		b.terminated = mode == modeReturn || allEnd
		return
	}
	b.line("}")
	// 述語分類 switch には default を置かないため、Go コンパイラの末尾 return 要件を満たすよう到達不能な ClassificationError 返却を補う
	if mode == modeReturn || allEnd {
		b.returnErr(b.classificationError(c.Name))
	}
}

func (e *emitter) pathType(t ir.Type, path []string) ir.Type {
	for _, p := range path {
		optional := false
		inner := strip(t)
		if o, ok := inner.(ir.OptionalType); ok {
			optional, inner = true, strip(o.Of)
		}
		m := e.modelOf(inner)
		if m == nil {
			return nil
		}
		fd := fieldOf(m, p)
		if fd == nil {
			return nil
		}
		t = fd.Type
		if optional {
			if _, already := t.(ir.OptionalType); !already {
				t = ir.Optional(t)
			}
		}
	}
	return t
}

func (e *emitter) ambientType(fqn string, path []string) ir.Type {
	am, ok := ir.As[ir.Ambient](e.lookup(fqn))
	if !ok {
		return nil
	}
	return e.pathType(am.Type, path)
}

// caughtType は受けた例外フィールドの型を最初の例外形から辿る（全例外で同型であることは検査済み）。
func (e *emitter) caughtType(x ir.CaughtAtom) ir.Type {
	if len(x.Exceptions) == 0 || len(x.Path) == 0 {
		return nil
	}
	exc, ok := ir.As[ir.Exception](e.lookup(x.Exceptions[0]))
	if !ok {
		return nil
	}
	var first ir.Type
	if exc.Shape != nil {
		first = e.pathType(ir.Ref(*exc.Shape), x.Path[:1])
	} else {
		for _, p := range exc.Params {
			if p.Name == x.Path[0] {
				first = p.Type
			}
		}
	}
	if first == nil {
		return nil
	}
	return e.pathType(first, x.Path[1:])
}

func (b *bodyGen) assignOrReturn(mode matchMode, x, expr string) {
	if mode == modeReturn {
		b.returnValue(expr)
		return
	}
	b.line(x + " = " + expr)
}
