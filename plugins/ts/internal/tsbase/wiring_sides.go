package tsbase

import (
	"maps"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// sides は、分類 cls（標準の分類なら nil）で、対象 x を分ける側（TS_REQ17 の「側と条件」）。
func (g *body) sides(m *ir.Match, cls *ir.Classify, x string) []side {
	if cls == nil {
		if m.Classify == "list" {
			return []side{{cond: x + ".length !== 0", taker: "HasItems"}, {cond: x + ".length === 0", taker: "Empty"}}
		}
		return []side{{cond: x + " !== undefined", taker: "Some"}, {cond: x + " === undefined", taker: "None"}}
	}
	var kind ir.NarrowBy
	fallback := ""
	for _, c := range cls.Cases {
		for _, a := range c.As {
			switch a.By.(type) {
			case ir.NarrowByElse:
				fallback = c.Name
			case ir.NarrowByNone:
			default:
				kind = a.By
			}
		}
	}
	absent := fallback
	if cls.Absent != nil {
		absent = *cls.Absent
	}
	taker := func(hit func(a ir.CaseTyping) bool) (string, bool) {
		for _, c := range cls.Cases {
			for _, a := range c.As {
				if hit(a) {
					return c.Name, true
				}
			}
		}
		return fallback, false
	}
	t := cls.SubjectType()
	if st, ok := cls.Subject.(ir.StatesSubject); ok {
		s, _ := ir.As[ir.State](g.e.p.Lookup(st.States[0]))
		t = s.Type
	}
	var out []side
	switch kind.(type) {
	case ir.NarrowByPresence:
		present, _ := taker(func(a ir.CaseTyping) bool { _, ok := a.By.(ir.NarrowByPresence); return ok })
		out = []side{{cond: x + " !== undefined", taker: present}, {cond: x + " === undefined", taker: absent}}
	case ir.NarrowByLiteral:
		for _, v := range []bool{true, false} {
			name, _ := taker(func(a ir.CaseTyping) bool {
				l, ok := a.Type.(ir.LiteralType)
				return ok && ir.LiteralEqual(l.Literal, ir.BooleanLiteral{Value: v})
			})
			out = append(out, side{cond: x + " === " + tslang.Literal(ir.BooleanLiteral{Value: v}), taker: name})
		}
		if _, optional := t.(ir.OptionalType); optional {
			out = append(out, side{cond: x + " === undefined", taker: absent})
		}
	case ir.NarrowByVariant:
		out = g.variants(t, x, taker)
	}
	return out
}

// variants は、union の対象 x の、選択肢ごとの側（TS_REQ17 の「variant」）。
func (g *body) variants(t ir.Type, x string, taker func(hit func(a ir.CaseTyping) bool) (string, bool)) []side {
	ref, _ := strip(t).(ir.RefType)
	u, _ := ir.As[ir.Union](g.e.p.Lookup(ref.Target))
	conds := g.e.choiceConds(u, x)
	var out []side
	for i, a := range u.Arms {
		name, direct := taker(func(c ir.CaseTyping) bool {
			_, variant := c.By.(ir.NarrowByVariant)
			return variant && ir.TypeEqual(c.Type, a.Type)
		})
		sd := side{taker: name, cond: conds[i]}
		if direct && g.e.boxed(u) {
			sd.value = g.e.choiceValue(&a, x)
		}
		out = append(out, sd)
	}
	return out
}

// choiceConds は、union u の値 x が、選択肢ごとに、その選択肢である条件（TS_REQ17 の「側と条件」の variant）。
func (e *emitter) choiceConds(u *ir.Union, x string) []string {
	readable, _ := languagevocab.Analyze(e.p, u)
	boxed := e.boxed(u)
	object := ""
	for _, a := range u.Arms {
		if _, lit := a.Type.(ir.LiteralType); lit {
			object = "typeof " + x + " === \"object\" && "
		}
	}
	out := make([]string, len(u.Arms))
	for i, a := range u.Arms {
		lit, isLit := a.Type.(ir.LiteralType)
		switch {
		case boxed:
			out[i] = x + ".kind === " + tslang.Literal(ir.StringLiteral{Value: a.Name})
		case isLit:
			out[i] = x + " === " + e.valueLiteral(lit.Literal)
		default:
			out[i] = object + x + "." + readable.Tag + " === " + e.valueLiteral(readable.Arms[i].TagValue)
		}
	}
	return out
}

// choiceValue は、union の三つ目の形の、選択肢 a に絞り込まれた値 x の、選択肢の値（TS_REQ17 の「絞り込んだ値」）。
func (e *emitter) choiceValue(a *ir.UnionArm, x string) string {
	if lit, ok := a.Type.(ir.LiteralType); ok {
		return e.valueLiteral(lit.Literal)
	}
	return x + ".value"
}

// arm は、アーム一つ。対象の名前か状態を、in の値（なければ、アームの中の型の対象）にして、本体を書く。cast なら、対象の名前を、
// アームの中の型に写す（TS_REQ21 の「絞り込んだ値」）。
func (g *body) arm(arm *ir.MatchArm, name, state string, in side, cast bool, k sink) {
	names, pinned, states := g.names, g.pinned, g.states
	defer func() { g.names, g.pinned, g.states = names, pinned, states }()
	g.states = maps.Clone(states)
	var t ir.Type
	if len(arm.Narrowed) > 0 {
		t = arm.Narrowed[0].Type
	}
	if name != "" && t != nil {
		value := in.value
		if cast {
			value = g.castTo(in.value, g.atomType(ir.NameAtom{Path: []string{name}}), t)
		}
		g.names = maps.Clone(names)
		g.names[name] = narrow{value, t}
	}
	if state != "" {
		if t == nil {
			t = g.atomType(ir.StateAtom{State: state})
		}
		g.pinned = maps.Clone(pinned)
		g.pinned[state] = narrow{in.value, t}
	}
	g.armBody(arm.Body, arm.Arm, k)
}

// armBody は、アームの本体 b を、行き先 k に渡す（TS_REQ17 の「アームの本体」）。
func (g *body) armBody(b ir.ArmBody, ref *ir.ArmRef, k sink) {
	switch v := b.(type) {
	case ir.CallExpr:
		call, never := g.call(&v.Call)
		switch {
		case never:
			g.line("return " + call + ";")
		case k.put == nil:
			g.line(call + ";")
		default:
			g.line(k.put(g.wrap(call, ref)))
		}
	case ir.AtomExpr:
		value := g.placed(v.Atom, k.to, ref, nil, nil)
		if k.put == nil {
			g.line(value + ";")
		} else {
			g.line(k.put(value))
		}
	case ir.NoneBody:
		if k.put != nil {
			g.line(k.put("undefined"))
		}
	case ir.ThrowBody:
		g.throw(&v)
	case ir.BlockBody:
		g.statements(v.Statements)
		switch x := v.Value.(type) {
		case ir.MatchExpr:
			g.match(&x.Match, k)
		case ir.CallExpr:
			g.armBody(x, ref, k)
		case ir.AtomExpr:
			g.armBody(x, ref, k)
		}
	}
}
