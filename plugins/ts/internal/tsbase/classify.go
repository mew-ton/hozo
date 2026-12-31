package tsbase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// byPredicate は、c が、述語で決まる分類か。
func byPredicate(c *ir.Classify) bool {
	_, ok := c.DecidedBy.(ir.DecidedByPredicate)
	return ok
}

// ofStates は、c が、状態の分類か。
func ofStates(c *ir.Classify) bool {
	_, ok := c.Subject.(ir.StatesSubject)
	return ok
}

// classify は、述語で決まる分類 c の、types.ts の型と、値の分類と op の分類なら、述語と判定の関数（TS_REQ19、TS_REQ20）。
func (e *emitter) classify(c *ir.Classify) []string {
	name := e.name(c.Name)
	cases := make([]string, len(c.Cases))
	for i, k := range c.Cases {
		cases[i] = tslang.String(k.Name)
	}
	blocks := []string{"export type " + name + " = " + strings.Join(cases, " | ") + ";\n"}
	if ofStates(c) {
		return blocks
	}
	t := e.tsType(c.SubjectType(), c.Name)
	var methods []method
	var entries []string
	for _, k := range c.Cases {
		if c.Absent != nil && *c.Absent == k.Name {
			entries = append(entries, "["+tslang.String(k.Name)+", () => v === undefined]")
			continue
		}
		m := tslang.Lower(k.Name)
		methods = append(methods, method{name: m, params: []string{"v: " + t}, result: "boolean"})
		call := "c." + m + " === undefined ? $rt.unwritten(" + tslang.String(c.Name+"."+k.Name) + ") : c." + m + "(v)"
		if hit := e.hit(c, &k); hit != "" {
			call = hit + " && (" + call + ")"
		}
		entries = append(entries, "["+tslang.String(k.Name)+", () => "+call+"]")
	}
	casesName := tslang.CasesIface(name)
	blocks = append(blocks, iface(casesName, methods))
	return append(blocks, "export function "+tslang.ClassifyFunc(name)+"(c: Partial<"+casesName+">, v: "+t+"): "+name+" {\n"+
		judge(c, false, entries)+"}\n")
}

// judge は、判定の関数の本体: ケースの組を、$rt.classify（非同期なら $rt.classifyAsync）に渡す。
func judge(c *ir.Classify, async bool, entries []string) string {
	call := "return $rt.classify("
	if async {
		call = "return $rt.classifyAsync("
	}
	return "  " + call + tslang.String(c.Name) + ", [\n    " + strings.Join(entries, ",\n    ") + ",\n  ]);\n"
}

// hit は、ケース k の、型で決まる絞り込みの as に、値 v が当たる条件（なければ空。TS_REQ19 の「結果を返す関数」）。
func (e *emitter) hit(c *ir.Classify, k *ir.ClassifyCase) string {
	var conds []string
	for _, a := range k.As {
		switch a.By.(type) {
		case ir.NarrowByPresence:
			conds = append(conds, "v !== undefined")
		case ir.NarrowByLiteral:
			if l, ok := a.Type.(ir.LiteralType); ok {
				conds = append(conds, "v === "+e.valueLiteral(l.Literal))
			}
		case ir.NarrowByVariant:
			ref, _ := strip(c.SubjectType()).(ir.RefType)
			u, _ := ir.As[ir.Union](e.p.Lookup(ref.Target))
			all := e.choiceConds(u, "v")
			for i, arm := range u.Arms {
				if ir.TypeEqual(arm.Type, a.Type) {
					conds = append(conds, all[i])
				}
			}
		}
	}
	if len(conds) > 1 {
		return "(" + joinConds(conds) + ")"
	}
	return strings.Join(conds, "")
}

// classifyStore は、述語で決まる状態の分類 c の口のメソッドと、判定の関数（TS_REQ20）。
func (e *emitter) classifyStore(m *opsModel, c *ir.Classify) ([]method, string) {
	async := e.async[c.Name]
	name := e.ref(c.Name, c.Name)
	var methods []method
	var entries []string
	for _, k := range c.Cases {
		p := tslang.Lower(k.Name)
		methods = append(methods, method{name: p, result: "boolean", async: async})
		fn := "() => s." + p + "()"
		if async {
			fn = "async " + fn
		}
		entries = append(entries, "["+tslang.String(k.Name)+", "+fn+"]")
	}
	for _, f := range m.effects[c.Name] {
		methods = append(methods, e.fnMethod(f.Name, f.Params, nil))
	}
	store := tslang.StateIface(c.Name)
	head := "export function " + tslang.ClassifyFunc(lastName(c.Name)) + "(s: " + store + "): " + name + " {\n"
	if async {
		head = "export async function " + tslang.ClassifyFunc(lastName(c.Name)) + "(s: " + store + "): Promise<" + name + "> {\n"
		return methods, head + strings.Replace(judge(c, true, entries), "return ", "return await ", 1) + "}\n"
	}
	return methods, head + judge(c, false, entries) + "}\n"
}
