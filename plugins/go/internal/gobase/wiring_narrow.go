package gobase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// narrow はアーム内の絞り込みを b.overrides へ積み、枝コメント用の型変更文を返す（GO_REQ8）。
func (b *bodyGen) narrow(p *matchPlan, a *ir.MatchArm) string {
	var texts []string
	for _, n := range a.Narrowed {
		ov := override{typ: n.Type}
		var subject string
		var from ir.Type
		text := ""
		read := true
		if n.State != nil { // 状態の分類での match
			st, ok := ir.As[ir.State](b.e.lookup(ir.Val(n.State)))
			if !ok {
				continue
			}
			subject, read = b.stateVar(ir.Val(n.State))
			ov.state, from = ir.Val(n.State), st.Type
			text = short(ir.Val(n.State))
		} else {
			if !p.hasKey {
				continue // 対象が名前でない Atom なら、絞り込みは何にも掛からない
			}
			ov.name, ov.state, ov.path = p.key.name, p.key.state, p.key.path
			subject, from = p.subject, p.subjectType
			text = subjectText(p.m.SubjectAtom())
		}
		// 元型が変わらないケース絞り込みは Go 型が変わらないためコメントに書かない
		if golang.TypeDisplay(n.Type) != golang.TypeDisplay(from) {
			texts = append(texts, text+" は "+golang.TypeDisplay(n.Type))
		}
		by := p.narrowBy(a, ir.Val(n.State))
		narrowedType := n.Type
		late := func(subject string) (value, base string, lit ir.Literal) {
			return b.narrowedValue(p, subject, from, narrowedType, by)
		}
		if read {
			// アームで使われない未読状態には述語不一致チェックを出さない
			ov.check, ov.used = b.narrowCheck(p, a, subject, from, narrowedType, by), new(bool)
		}
		if read && b.narrowLoops(from, narrowedType, by) {
			// 配列の scalar 変換は 1 式で書けないため使用箇所ごとにループを前置する
			ov.value, ov.base, ov.subject, ov.late = subject, subject, subject, late
		} else if read {
			ov.value, ov.base, ov.lit = late(subject)
		} else {
			// アーム冒頭で未読の状態は使用箇所で読んだ値から絞り込み式を作る
			ov.late = late
		}
		b.overrides = append(b.overrides, ov)
	}
	return strings.Join(texts, "、")
}

// narrowCheck は述語の食い違い（optional 未設定・union 別アーム）を実行時に検出する runtime.MustNarrow* 呼び出しを返す。
// 型ベース絞り込みは判定関数側で事前検証されるため、述語状態分類と predicate 絞り込みアームにのみ置く。
func (b *bodyGen) narrowCheck(p *matchPlan, a *ir.MatchArm, subject string, from, to ir.Type, by ir.NarrowBy) string {
	if p.form != "state" && !(p.form == "value" && by == ir.NarrowPredicate) {
		return ""
	}
	inner := strip(from)
	o, fromOpt := inner.(ir.OptionalType)
	if fromOpt {
		inner = o.Of
	}
	if _, toOpt := strip(to).(ir.OptionalType); toOpt {
		return "" // 省略可能を外さない絞り込みは、値の形で判らない
	}
	names := strconv.Quote(p.m.Classify) + ", " + strconv.Quote(armCasesText(a))
	if u := b.e.unionOf(from); u != nil && !b.sameGo(inner, to) {
		if arm, ok := b.e.variantArm(u, strip(to), p.m.Classify); ok {
			return "MustNarrowTo[" + b.e.armGoType(b.f, u, arm) + "](" + subject + ", " + names + ")"
		}
	}
	if fromOpt {
		return "MustNarrow(" + subject + " != nil, " + names + ")"
	}
	return ""
}

func (b *bodyGen) narrowedValue(p *matchPlan, subject string, from, to ir.Type, by ir.NarrowBy) (value, base string, lit ir.Literal) {
	value, base = subject, subject
	if b.sameGo(from, to) {
		return value, base, nil
	}
	unionArm := false
	if by == ir.NarrowPredicate {
		if o, ok := strip(from).(ir.OptionalType); ok && b.e.unionOf(from) != nil {
			_, stillOptional := strip(to).(ir.OptionalType)
			unionArm = !stillOptional && !b.sameGo(o.Of, to)
		}
	}
	switch {
	case by == ir.NarrowVariant, by == ir.NarrowElse, unionArm:
		if u := b.e.unionOf(from); u != nil {
			if arm, ok := b.e.variantArm(u, strip(to), p.m.Classify); ok {
				value = subject + ".(" + b.e.armGoType(b.f, u, arm) + ")"
				if arm.wrapped {
					value += ".Value"
				}
				if arm.literal != nil {
					value, lit = b.f.literal(arm.literal, nil), arm.literal
				}
				base = value
			}
		}
	default: // presence と predicate
		e := subject
		inner := strip(from)
		if o, ok := inner.(ir.OptionalType); ok {
			if _, stillOptional := strip(to).(ir.OptionalType); !stillOptional {
				inner = o.Of
				if b.e.isPointer(from) {
					e = "*" + subject
				}
			}
		}
		value = e
		if b.narrowLoops(from, to, by) {
			value = b.narrowConvert(e, inner, to)
			base = value
		} else if !b.sameGo(inner, to) {
			goTo := b.f.goType(to)
			if strings.HasPrefix(goTo, "*") {
				goTo = "(" + goTo + ")"
			}
			value = goTo + "(" + e + ")"
			base = value
		}
	}
	return value, base, nil
}

func (b *bodyGen) narrowLoops(from, to ir.Type, by ir.NarrowBy) bool {
	if by == ir.NarrowVariant || by == ir.NarrowElse || b.sameGo(from, to) {
		return false
	}
	t := strip(to)
	if o, ok := t.(ir.OptionalType); ok {
		t = strip(o.Of)
	}
	_, isArray := t.(ir.ArrayType)
	return isArray
}

// narrowConvert は元型から絞り込み先の scalar / 配列型へ変換する（convert の逆向き）。
func (b *bodyGen) narrowConvert(expr string, from, to ir.Type) string {
	if b.sameGo(from, to) {
		return expr
	}
	from, to = strip(from), strip(to)
	fopt, fromOpt := from.(ir.OptionalType)
	topt, toOpt := to.(ir.OptionalType)
	switch {
	case fromOpt && toOpt:
		if golang.IsNillable(fopt.Of, b.e.p) {
			return b.narrowConvert(expr, fopt.Of, topt.Of)
		}
		return "(" + b.f.goType(to) + ")(" + expr + ")"
	case fromOpt:
		if !golang.IsNillable(fopt.Of, b.e.p) {
			expr = "*" + expr
		}
		return b.narrowConvert(expr, fopt.Of, to)
	}
	if ta, ok := to.(ir.ArrayType); ok {
		if fa, ok := from.(ir.ArrayType); ok {
			src := b.simple(expr)
			return b.convertEach(src, to, "len("+src+")", func(dst, src, idx, el string) {
				b.line(dst + "[" + idx + "] = " + b.narrowConvert(el, fa.Of, ta.Of))
			})
		}
	}
	return b.f.goType(to) + "(" + expr + ")"
}

func armStates(a *ir.MatchArm) []string {
	var states []string
	switch body := a.Body.(type) {
	case ir.CallExpr:
		statesOfCall(&body.Call, &states)
	case ir.AtomExpr:
		statesOfAtom(body.Atom, &states)
	case ir.ThrowBody:
		for _, arg := range body.Args {
			statesOfAtom(arg.Value, &states)
		}
	}
	return states
}

func (b *bodyGen) armType(p *matchPlan, a *ir.MatchArm) ir.Type {
	var body any = a.Body
	if blk, ok := a.Body.(ir.BlockBody); ok {
		body = blk.Value
	}
	switch body := body.(type) {
	case ir.CallExpr:
		switch callee := body.Call.Callee.(type) {
		case ir.OpCallee:
			if o := b.e.op(callee.Op); o != nil && o.Returns != nil && !ir.IsNever(o.Returns) {
				return o.Returns
			}
		case ir.ReadCallee:
			if r := b.e.read(callee.Read); r != nil {
				return r.Returns
			}
		}
	case ir.AtomExpr:
		saved := b.overrides
		for _, n := range a.Narrowed {
			if n.State != nil {
				b.overrides = append(b.overrides, override{state: ir.Val(n.State), typ: n.Type})
			} else if p.hasKey {
				b.overrides = append(b.overrides, override{name: p.key.name, state: p.key.state, path: p.key.path, typ: n.Type})
			}
		}
		t := b.atomType(body.Atom)
		b.overrides = saved
		return t
	}
	return nil
}

func (b *bodyGen) matchType(p *matchPlan) ir.Type {
	var typed, literals []ir.Type
	hasNone := false
	for i := range p.m.Arms {
		a := &p.m.Arms[i]
		if _, none := a.Body.(ir.NoneBody); none {
			hasNone = true
			continue
		}
		var body any = a.Body
		if blk, ok := a.Body.(ir.BlockBody); ok {
			body = blk.Value
		}
		if ae, ok := body.(ir.AtomExpr); ok {
			switch ae.Atom.(type) {
			case ir.NoneAtom:
				hasNone = true
				continue
			case ir.LiteralAtom:
				literals = append(literals, b.armType(p, a))
				continue
			}
		}
		if t := b.armType(p, a); t != nil {
			typed = append(typed, t)
		}
	}
	var t ir.Type
	for _, cand := range typed { // 型の決まった本体のうち、ほかのすべてが渡せる型（アームの順で最初のもの）
		ok := true
		for _, other := range typed {
			ok = ok && b.e.assignable(other, cand)
		}
		if ok {
			t = cand
			break
		}
	}
	if t == nil { // そういう型がなければ、絞り込みを捨てた型で、同じことをする
		for _, cand := range typed {
			ok := true
			for _, other := range typed {
				ok = ok && b.e.assignable(strip(other), strip(cand))
			}
			if ok {
				t = strip(cand)
				break
			}
		}
	}
	if t == nil && len(typed) > 0 {
		t = typed[0]
	}
	if t == nil && len(literals) > 0 {
		t = literals[0]
	}
	if t == nil {
		return nil
	}
	if hasNone {
		return ir.Optional(t)
	}
	return t
}
