package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// check は、効果の、確かめる引数一つ（契約 language.contracts.Base.EntryCheck）。
type check struct {
	param    string
	classify string
	cases    []string
}

// checks は、効果 f の確かめる引数（宣言順）: 型そのものが、述語で決まる値の分類か op の分類で絞り込んだ型のもの。
func (e *emitter) checks(f *ir.Effect) []check {
	var out []check
	for _, p := range f.Params {
		t, _ := p.Type.(ir.CaseType)
		if c, ok := ir.As[ir.Classify](e.p.Lookup(t.Classify)); ok && byPredicate(c) && !ofStates(c) {
			out = append(out, check{param: p.Name, classify: c.Name, cases: t.Cases})
		}
	}
	return out
}

// effectCall は、配線と calls の口が、効果 f を呼ぶ式の頭（引数の前まで。TS_REQ22）。
func (e *emitter) effectCall(f *ir.Effect) string {
	if len(e.checks(f)) > 0 {
		return "$checked." + lastName(f.Name)
	}
	store, _ := e.effectStore(f)
	return depsAccess(e.storeKey(store)) + "." + lastName(f.Name)
}

// checkedMethod は、$checked の、効果 f のメソッド（TS_REQ22）。
func (e *emitter) checkedMethod(f *ir.Effect) string {
	m := e.fnMethod(f.Name, f.Params, nil)
	var b strings.Builder
	b.WriteString("    " + m.head() + " {\n")
	for i, c := range e.checks(f) {
		r := "$" + strconv.Itoa(i)
		fn := e.derivedRef(c.classify, tslang.ClassifyFunc, f.Name)
		if e.local[fn] {
			e.values[fn] = true
		}
		b.WriteString("      const " + r + " = " + fn + "(" + depsAccess(tslang.DepsKey(c.classify)) + ", " + tslang.ParamName(c.param) + ");\n")
		conds := make([]string, len(c.cases))
		want := make([]string, len(c.cases))
		for j, k := range c.cases {
			want[j] = tslang.String(k)
			conds[j] = r + " !== " + want[j]
		}
		b.WriteString("      if (" + strings.Join(conds, " && ") + ") throw new $rt.CaseError(" + tslang.String(f.Name) + ", " +
			tslang.String(c.param) + ", " + tslang.String(c.classify) + ", [" + strings.Join(want, ", ") + "], " + r + ");\n")
	}
	store, _ := e.effectStore(f)
	b.WriteString("      return " + depsAccess(e.storeKey(store)) + "." + m.name + "(" + strings.Join(m.args, ", ") + ");\n    },\n")
	return b.String()
}
