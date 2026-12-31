package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// judge は、述語で決まる分類 cls での match の判定を書き、対象の式と、// match の行に書く対象と、対象の名前と、ケースごとの側
// （TS_REQ21）。アームが一つなら、判定の結果を受けない。
func (g *body) judge(m *ir.Match, cls *ir.Classify) (x, src, name string, sides []side) {
	var fn, args string
	if ofStates(cls) {
		fn = tslang.ClassifyFunc(lastName(cls.Name))
		args = depsAccess(g.e.storeKey(cls.Name))
	} else {
		x, src, name, _ = g.subject(m)
		fn = g.e.derivedRef(cls.Name, tslang.ClassifyFunc, g.op.Name)
		if g.e.local[fn] {
			g.e.values[fn] = true
		}
		args = depsAccess(tslang.DepsKey(cls.Name)) + ", " + x
	}
	call := fn + "(" + args + ")"
	if g.e.async[cls.Name] {
		call = "await " + call
	}
	if len(m.Arms) == 1 {
		g.line(call + ";")
		return x, src, name, nil
	}
	r := "$" + strconv.Itoa(g.temps)
	g.temps++
	g.line("const " + r + " = " + call + ";")
	for _, c := range cls.Cases {
		sides = append(sides, side{cond: r + " === " + tslang.String(c.Name), taker: c.Name})
	}
	return x, src, name, sides
}

// castTo は、述語で決まる分類のアームの中の、対象 x（型 from）を、アームの中の型 t にした値（TS_REQ21 の「絞り込んだ値」）。
func (g *body) castTo(x string, from, t ir.Type) string {
	if ref, ok := strip(from).(ir.RefType); ok {
		if u, ok := ir.As[ir.Union](g.e.p.Lookup(ref.Target)); ok && g.e.boxed(u) {
			var kinds []string
			for _, a := range u.Arms {
				if ir.TypeEqual(a.Type, strip(t)) {
					if _, lit := a.Type.(ir.LiteralType); lit {
						return g.e.choiceValue(&a, x)
					}
					kinds = append(kinds, tslang.String(a.Name))
				}
			}
			if len(kinds) > 0 {
				return "(" + x + " as Extract<" + g.e.tsType(from, g.op.Name) + ", { kind: " + strings.Join(kinds, " | ") + " }>).value"
			}
		}
	}
	return x + " as " + g.e.tsType(t, g.op.Name)
}
