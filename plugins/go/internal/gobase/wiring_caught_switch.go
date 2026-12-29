package gobase

import (
	"slices"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// caughtSwitch は受けた例外の match を型 switch で出力する（GO_REQ8）。
func (b *bodyGen) caughtSwitch(m *ir.Match, cs ir.CaughtSubject, mode matchMode, x string, t ir.Type) {
	cv, ok := b.catchOf(cs.Name)
	c, isClassify := ir.As[ir.Classify](b.e.lookup(m.Classify))
	if !ok || !isClassify {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、受けた例外 %s の match が、catch のブロックの外にあるか、分類 %s が Program にない（検査を通った IR には来ないはずの形）", b.op.Name, cs.Name, m.Classify)
		return
	}
	b.line("switch " + cv.exc + ".(type) {")
	hasDefault := false
	for i := range m.Arms {
		a := &m.Arms[i]
		var types []string
		rest := false
		for _, k := range c.Cases {
			if !slices.Contains(a.Cases, k.Name) {
				continue
			}
			rest = rest || (k.Rest != nil && *k.Rest)
			for _, exc := range k.Exceptions {
				types = append(types, b.f.goType(ir.Ref(exc)))
			}
		}
		switch {
		case rest:
			hasDefault = true
			b.line("default: // " + armCasesText(a))
		case len(types) == 0:
			continue
		default:
			b.line("case " + strings.Join(types, ", ") + ": // " + armCasesText(a))
		}
		b.depth++
		b.push()
		b.read(armStates(a), nil)
		b.armBody(nil, a, mode, x, t)
		b.pop()
		b.depth--
	}
	if !hasDefault {
		b.line("default:")
		b.depth++
		b.returnErr(cv.err)
		b.depth--
	}
	b.line("}")
}

func (b *bodyGen) block(stmts []ir.Statement) {
	for i, s := range stmts {
		b.stmt(s, stmts[i+1:])
	}
}

// markUnused は未使用束縛に `_ = x` を補う（WIRE_REQ8 は warning のみだが Go はコンパイルエラーになるため）。
func (b *bodyGen) markUnused(goName, hozoName string, rest []ir.Statement) {
	if !usesName(rest, hozoName) {
		b.line("_ = " + goName)
	}
}

func (b *bodyGen) returnValue(expr string) {
	b.line("return " + expr + ", nil")
	b.terminated = true
}

func (b *bodyGen) returnNever(ci callInfo) {
	b.returnErr(ci.expr)
}

// returnCall は `return 呼び出し` を出力する（型変換不要なら直接 return: GO_REQ8）。
func (b *bodyGen) returnCall(ci callInfo) {
	switch {
	case ci.never:
		b.returnNever(ci)
	case ci.ret == nil || b.ret == nil:
		b.callStmt(ci)
		b.line("return nil")
		b.terminated = true
	case b.fits(ci.ret, b.ret):
		b.line("return " + ci.expr)
		b.terminated = true
	default:
		v := b.temp()
		b.line(v + ", err := " + ci.expr)
		b.fail()
		b.returnValue(b.convert(v, ci.ret, b.ret))
	}
}

func (b *bodyGen) callStmt(ci callInfo) {
	if ci.never {
		b.returnNever(ci)
		return
	}
	lhs := "err"
	if ci.ret != nil {
		lhs = "_, err"
	}
	b.line("if " + lhs + " := " + ci.expr + "; err != nil {")
	b.depth++
	b.returnErr("err")
	b.depth--
	b.line("}")
}

func subjectText(a ir.Atom) string {
	switch x := a.(type) {
	case ir.NameAtom:
		return strings.Join(x.Path, ".")
	case ir.StateAtom:
		return strings.Join(append([]string{short(x.State)}, x.Path...), ".")
	case ir.LiteralAtom:
		switch l := x.Literal.(type) {
		case ir.StringLiteral:
			return strconv.Quote(l.Value)
		case ir.IntLiteral:
			return strconv.FormatInt(l.Value, 10)
		case ir.FloatLiteral:
			return strconv.FormatFloat(l.Value, 'g', -1, 64)
		case ir.BooleanLiteral:
			return strconv.FormatBool(l.Value)
		}
	case ir.NoneAtom:
		return "none"
	}
	return "{…}"
}

// matchPlan は match の分岐方式と対象情報（GO_REQ8）。
type matchPlan struct {
	m        *ir.Match
	classify *ir.Classify // 標準の分類なら nil
	// form は分岐方式（nil / len / type / value / state / bool / optbool）。
	form         string
	subject      string   // Go の式
	subjectType  ir.Type  // 対象の型（アームの外での型）
	key          override // 対象の名前・状態・パス（絞り込みを掛ける相手）。対象が名前でない Atom なら、どれも空
	hasKey       bool
	subjectState string
	// freshState はこの match 用に新規変数へ読んだ状態か（全枝で未使用時に `_ =` を補うため）。
	freshState bool
}

func armCasesText(a *ir.MatchArm) string {
	return strings.Join(a.Cases, ", ")
}

// plan は match の分岐方式を決め、必要な対象読み出し・一時束縛を行う。
func (b *bodyGen) plan(m *ir.Match) *matchPlan {
	e := b.e
	p := &matchPlan{m: m}
	switch {
	case m.Classify == ir.ClassifyNullable:
		p.form = "nil"
	case m.Classify == ir.ClassifyList:
		p.form = "len"
	default:
		c, ok := ir.As[ir.Classify](e.lookup(m.Classify))
		if !ok {
			e.errorf(codeInternal, b.op.Name, "op %s の配線の match の分類 %s が Program にない", b.op.Name, m.Classify)
			return nil
		}
		p.classify = c
		_, isState := c.SubjectStates()
		switch {
		case c.DecidedBy == ir.DecidedPredicate && isState:
			p.form = "state"
		case c.DecidedBy == ir.DecidedPredicate:
			p.form = "value"
		default:
			p.form = "nil"
			for _, cs := range c.Cases {
				if len(cs.As) > 0 && cs.As[0].By == ir.NarrowVariant {
					p.form = "type"
				}
				if len(cs.As) > 0 && cs.As[0].By == ir.NarrowLiteral {
					p.form = "bool" // 対象が boolean の値
					if _, optional := strip(c.SubjectType()).(ir.OptionalType); optional {
						p.form = "optbool" // 対象が boolean?（状態の分類は、GO_REQ23 が断っている）
					}
				}
			}
		}
	}
	switch s := m.Subject.(type) {
	case ir.ValueSubject:
		var states []string
		statesOfAtom(s.Atom, &states)
		switch a := s.Atom.(type) {
		case ir.NameAtom:
			p.subject, p.subjectType = b.ref(a.Path[0], "", a.Path[1:], true)
			p.key, p.hasKey = override{name: a.Path[0], path: a.Path[1:]}, true
		case ir.StateAtom:
			_, declared := b.stateVar(a.State)
			b.read(states, nil)
			p.freshState = !declared
			p.subject, p.subjectType = b.ref("", a.State, a.Path, true)
			p.key, p.hasKey = override{state: a.State, path: a.Path}, true
			p.subjectState = a.State
		default:
			var target ir.Type
			if p.classify != nil {
				target = p.classify.SubjectType()
			}
			b.read(states, nil)
			expr, typ := b.atom(s.Atom, target)
			if target == nil {
				target = typ
			}
			if target == nil {
				e.errorf(codeInternal, b.op.Name, "op %s の配線の match の対象の型が決まらない", b.op.Name)
				return nil
			}
			v := b.temp()
			if _, isRecord := s.Atom.(ir.RecordAtom); isRecord {
				b.line(v + " := " + expr) // 構造体リテラルが型を持つ
			} else {
				b.line("var " + v + " " + b.f.goType(target) + " = " + expr)
			}
			p.subject, p.subjectType = v, target
		}
	case ir.ClassifyOwnedSubject:
		if p.form == "state" {
			break
		}
		states, _ := p.classify.SubjectStates()
		if len(states) != 1 {
			e.errorf(codeInternal, b.op.Name, "op %s の配線の match の、型で決まる状態の分類 %s の対象が一つでない", b.op.Name, m.Classify)
			return nil
		}
		_, declared := b.stateVar(states[0])
		b.read(states, nil)
		p.freshState = !declared
		p.subject, p.subjectType = b.ref("", states[0], nil, true)
		p.key, p.hasKey = override{state: states[0]}, true
		p.subjectState = states[0]
	}
	return p
}

func (p *matchPlan) narrowBy(a *ir.MatchArm, state string) ir.NarrowBy {
	if p.classify == nil {
		return ir.NarrowPresence
	}
	for _, name := range a.Cases {
		if cs := p.classify.Case(name); cs != nil {
			for _, as := range cs.As {
				if ir.Val(as.State) == state || as.State == nil {
					return as.By
				}
			}
		}
	}
	return nil
}
