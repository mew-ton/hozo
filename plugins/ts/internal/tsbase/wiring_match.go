package tsbase

import (
	"slices"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// sink は、match のアームの値の行き先（TS_REQ17 の「アームの本体」）。
type sink struct {
	// put は、値の式を受ける文。nil なら、値を捨てる。
	put func(value string) string
	to  ir.Type
}

// side は、対象の値の行き先一つ（TS_REQ17 の「側と条件」）。
type side struct {
	cond string
	// taker は、この側を受けるケース。分類の誤りの側なら空。
	taker string
	// value は、union の三つ目の形の選択肢の側を、一つだけ受けるアームの中の、対象の値。
	value string
}

// matchStatement は、match を持つ文 st を書き、書いたか（TS_REQ17）。
func (g *body) matchStatement(st ir.Statement) bool {
	x, ok := ir.StatementExpr(st)
	if !ok {
		return false
	}
	m, ok := x.(ir.MatchExpr)
	if !ok {
		return false
	}
	switch s := st.(type) {
	case ir.MatchStmt:
		g.match(&m.Match, sink{})
	case ir.ValStmt:
		g.types[s.Name] = s.Type
		name := tslang.ParamName(s.Name)
		g.line("let " + name + ": " + g.e.tsType(s.Type, g.op.Name) + ";")
		g.match(&m.Match, sink{put: func(v string) string { return name + " = " + v + ";" }, to: s.Type})
		g.unread(s.Name)
	case ir.AssignStmt:
		name := tslang.ParamName(s.Name)
		g.match(&m.Match, sink{put: func(v string) string { return name + " = " + v + ";" }, to: g.types[s.Name]})
		g.unread(s.Name)
	case ir.CollectStmt:
		var elem ir.Type
		if a, ok := g.types[s.Name].(ir.ArrayType); ok {
			elem = a.Of
		}
		name := tslang.ParamName(s.Name)
		g.match(&m.Match, sink{put: func(v string) string { return name + ".push(" + v + ");" }, to: elem})
	case ir.ReturnStmt:
		g.match(&m.Match, sink{put: func(v string) string { return "return " + v + ";" }, to: g.op.Returns})
	default:
		return false
	}
	return true
}

// match は、m を、if の連なりで書く。
func (g *body) match(m *ir.Match, k sink) {
	if c, ok := m.Subject.(ir.CaughtSubject); ok {
		g.caughtMatch(m, c.Name, k)
		return
	}
	cls, _ := ir.As[ir.Classify](g.e.p.Lookup(m.Classify))
	by := m.Classify
	if cls == nil {
		by = lastName(m.Classify)
	}
	var x, src, name, state string
	var sides []side
	judged := cls != nil && byPredicate(cls)
	if judged {
		x, src, name, sides = g.judge(m, cls)
	} else {
		x, src, name, state = g.subject(m)
		sides = g.sides(m, cls, x)
	}
	g.line("// match (" + strings.TrimPrefix(src+" ", " ") + "by " + by + ")")
	type group struct {
		arm   int
		sides []int
	}
	var groups []group
	var failed []int
	for i, sd := range sides {
		arm := slices.IndexFunc(m.Arms, func(a ir.MatchArm) bool { return sd.taker != "" && slices.Contains(a.Cases, sd.taker) })
		if arm < 0 {
			failed = append(failed, i)
			continue
		}
		at := slices.IndexFunc(groups, func(gr group) bool { return gr.arm == arm })
		if at < 0 {
			groups = append(groups, group{arm: arm})
			at = len(groups) - 1
		}
		groups[at].sides = append(groups[at].sides, i)
	}
	if failed != nil {
		groups = append(groups, group{arm: -1, sides: failed})
	}
	if judged && len(m.Arms) == 1 {
		groups = []group{{arm: 0}}
	}
	if len(groups) == 1 {
		g.arm(&m.Arms[groups[0].arm], name, state, side{value: x}, judged, k)
		return
	}
	for gi, gr := range groups {
		var conds []string
		for _, i := range gr.sides {
			conds = append(conds, sides[i].cond)
		}
		switch {
		case gi == 0:
			g.line("if (" + joinConds(conds) + ") {")
		case gi == len(groups)-1:
			g.line("} else {")
		default:
			g.line("} else if (" + joinConds(conds) + ") {")
		}
		g.depth++
		if gr.arm < 0 {
			g.line("throw new $rt.ClassificationError(" + tslang.String(m.Classify) + ");")
		} else {
			arm := &m.Arms[gr.arm]
			g.line("// " + strings.Join(arm.Cases, ", "))
			in := side{value: x}
			if len(gr.sides) == 1 && sides[gr.sides[0]].value != "" {
				in = sides[gr.sides[0]]
			}
			g.arm(arm, name, state, in, judged, k)
		}
		g.depth--
	}
	g.line("}")
}

func joinConds(conds []string) string {
	for i, c := range conds {
		if len(conds) > 1 && strings.Contains(c, "&&") {
			conds[i] = "(" + c + ")"
		}
	}
	return strings.Join(conds, " || ")
}

// subject は、match の対象の式と、// match の行に書く対象と、アームの中で絞り込む名前か状態。
func (g *body) subject(m *ir.Match) (x, src, name, state string) {
	cls, _ := ir.As[ir.Classify](g.e.p.Lookup(m.Classify))
	var a ir.Atom
	switch s := m.Subject.(type) {
	case ir.ValueSubject:
		a = s.Atom
	case ir.ClassifyOwnedSubject:
		states, _ := cls.Subject.(ir.StatesSubject)
		a = ir.StateAtom{State: states.States[0]}
	}
	t := g.atomType(a)
	if cls != nil && cls.SubjectType() != nil {
		t = cls.SubjectType()
	}
	again := false
	switch v := a.(type) {
	case ir.NameAtom:
		src = strings.Join(v.Path, ".")
		if len(v.Path) == 1 {
			name = v.Path[0]
			_, again = g.names[name]
		}
		if !again {
			return g.atom(a, nil), src, name, ""
		}
	case ir.StateAtom:
		if _, value := m.Subject.(ir.ValueSubject); value {
			src = strings.Join(append([]string{lastName(v.State)}, v.Path...), ".")
		}
		if len(v.Path) == 0 {
			state = v.State
			_, again = g.pinned[state]
		}
		if !again {
			return g.atom(a, nil), src, "", state
		}
	case ir.LiteralAtom:
		src = ir.LiteralString(v.Literal)
	case ir.NoneAtom:
		src = "none"
	case ir.RecordAtom:
		src = "{…}"
	case ir.ListAtom:
		src = "[…]"
	case ir.CoalesceAtom:
		src = "… ?? …"
	}
	value := g.atom(a, t)
	if _, ok := a.(ir.CoalesceAtom); ok {
		value = "(" + value + ")"
	}
	x = "$" + strconv.Itoa(g.temps)
	g.temps++
	g.line("const " + x + " = " + value + " as " + g.e.tsType(t, g.op.Name) + ";")
	return x, src, name, state
}
