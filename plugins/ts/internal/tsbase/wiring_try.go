package tsbase

import (
	"maps"
	"slices"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// try は、例外を受ける文（TS_REQ18）。
func (g *body) try(s *ir.TryStmt) {
	inner := map[string]bool{}
	var outer []string
	walk := func(st ir.Statement) {
		switch x := st.(type) {
		case ir.ValStmt:
			inner[x.Name] = true
		case ir.CollectStmt:
			if !inner[x.Name] && !slices.Contains(outer, x.Name) {
				outer = append(outer, x.Name)
			}
		}
	}
	ir.WalkStatements(s.Body, walk)
	ir.WalkStatements(s.Catch.Body, walk)
	lengths := make([]string, len(outer))
	for i, name := range outer {
		lengths[i] = "$" + strconv.Itoa(g.temps)
		g.temps++
		g.line("const " + lengths[i] + " = " + tslang.ParamName(name) + ".length;")
	}
	e := tslang.ParamName(s.Catch.Name)
	g.line("try {")
	g.depth++
	g.statements(s.Body)
	g.depth--
	g.line("} catch (" + e + ") {")
	g.depth++
	g.line("if (!(" + e + " instanceof $rt.Exception)) throw " + e + ";")
	for i, name := range outer {
		g.line(tslang.ParamName(name) + ".length = " + lengths[i] + ";")
	}
	g.statements(s.Catch.Body)
	g.depth--
	g.line("}")
}

// throw は、throw の文（TS_REQ18）。
func (g *body) throw(t *ir.ThrowBody) {
	if t.Caught != nil {
		g.line("throw " + tslang.ParamName(*t.Caught) + ";")
		return
	}
	x, _ := ir.As[ir.Exception](g.e.p.Lookup(t.Exception))
	name := g.e.valueRef(t.Exception, g.op.Name)
	var args []string
	for _, p := range x.Params {
		for _, a := range t.Args {
			if a.Param == p.Name {
				args = append(args, exceptionProp(p.Name)+": "+g.placed(a.Value, p.Type, a.Arm, nil, nil))
			}
		}
	}
	if len(args) == 0 {
		g.line("throw new " + name + "();")
		return
	}
	g.line("throw new " + name + "({ " + strings.Join(args, ", ") + " });")
}

// exceptionProp は、例外の引数 name のプロパティの名前（TS_REQ6 の「exception」）。
func exceptionProp(name string) string {
	if errorProps[name] {
		return name + "_"
	}
	return name
}

// caughtValue は、受けた例外の値 a の式（TS_REQ18 の「受けた例外の値」）。
func (g *body) caughtValue(a *ir.CaughtAtom) string {
	var t ir.Type
	if x, ok := ir.As[ir.Exception](g.e.p.Lookup(a.Exceptions[0])); ok {
		for _, p := range x.Params {
			if p.Name == a.Path[0] {
				t = p.Type
			}
		}
	}
	return g.path(tslang.ParamName(a.Name)+"."+exceptionProp(a.Path[0]), t, a.Path[1:])
}

// caughtMatch は、受けた例外 name の match（TS_REQ18 の「受けた例外の match」）。
func (g *body) caughtMatch(m *ir.Match, name string, k sink) {
	cls, _ := ir.As[ir.Classify](g.e.p.Lookup(m.Classify))
	e := tslang.ParamName(name)
	g.line("// match (" + name + " by " + m.Classify + ")")
	rest := -1
	first := true
	for i := range m.Arms {
		arm := &m.Arms[i]
		var conds []string
		for _, c := range cls.Cases {
			if !slices.Contains(arm.Cases, c.Name) {
				continue
			}
			if c.Rest != nil && *c.Rest {
				rest = i
			}
			for _, x := range c.Exceptions {
				conds = append(conds, e+" instanceof "+g.e.valueRef(x, g.op.Name))
			}
		}
		if rest == i {
			continue
		}
		if first {
			g.line("if (" + strings.Join(conds, " || ") + ") {")
			first = false
		} else {
			g.line("} else if (" + strings.Join(conds, " || ") + ") {")
		}
		g.caughtArm(arm, k)
	}
	if first {
		g.armBody(m.Arms[rest].Body, m.Arms[rest].Arm, k)
		return
	}
	g.line("} else {")
	if rest >= 0 {
		g.caughtArm(&m.Arms[rest], k)
	} else {
		g.depth++
		g.line("throw " + e + ";")
		g.depth--
	}
	g.line("}")
}

func (g *body) caughtArm(arm *ir.MatchArm, k sink) {
	states := g.states
	defer func() { g.states = states }()
	g.states = maps.Clone(states)
	g.depth++
	g.line("// " + strings.Join(arm.Cases, ", "))
	g.armBody(arm.Body, arm.Arm, k)
	g.depth--
}
