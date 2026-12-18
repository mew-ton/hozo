package gobase

import (
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const fileLeaves = "leaves.go"

// testBodyNames はテストパッケージ内で固定使用するため import 名から除外する識別子（GO_REQ12）。
var testBodyNames = []string{"t", "c", "x", "k", "cases", "leaves", "got", "err", "want", "kind", "none"}

func (e *emitter) newTestFile(name string, reserved []string) *fileGen {
	f := &fileGen{e: e, name: name, inTest: true, pkg: e.layout.TestName, key: "test/" + name}
	f.im = e.imports[f.key]
	if f.im == nil {
		f.im = golang.NewTestImports(e.view, e.layout)
		f.im.Reserve(reserved...)
		e.imports[f.key] = f.im
	}
	return f
}

func (e *emitter) testClassifies() []*ir.Classify {
	var out []*ir.Classify
	for _, c := range e.predicateClassifies() {
		if _, isState := c.SubjectStates(); !isState {
			out = append(out, c)
		}
	}
	return out
}

func (e *emitter) hasTests() bool {
	return len(e.shape.Leaves) > 0 || len(e.testClassifies()) > 0 || len(e.shape.Seams) > 0 || e.hasFakes()
}

type leafResult struct {
	name, exception string
}

// leafResults は葉 op のテスト結果一覧（OK + throws 例外。同名衝突時は名前空間接頭辞を付与）を返す（GO_REQ12）。
func (e *emitter) leafResults(o *ir.Op) []leafResult {
	out := []leafResult{{name: "OK"}}
	seen := map[string]bool{}
	count := map[string]int{"OK": 1}
	for _, c := range o.Throws {
		for _, x := range c.Exceptions {
			if seen[x] || e.lookup(x) == nil {
				continue
			}
			seen[x] = true
			name := e.typeName(x)
			count[name]++
			out = append(out, leafResult{name: name, exception: x})
		}
	}
	for i := range out {
		if out[i].exception == "" || count[out[i].name] == 1 {
			continue
		}
		var prefix string
		for _, seg := range strings.Split(e.declNS[out[i].exception], ".") {
			prefix += golang.Capitalize(seg)
		}
		out[i].name = prefix + out[i].name
	}
	return out
}

func caseField(name string) string {
	if f := golang.FieldName(name); f != "Then" {
		return f
	}
	return "Then_"
}

// opCaseField は `<Op>Case` の引数フィールド名を返す（calls op は Calls フィールドとの衝突を避け Calls_ にする: GO_REQ12）。
func opCaseField(name string, calls bool) string {
	f := caseField(name)
	if calls && f == "Calls" {
		return "Calls_"
	}
	return f
}

func hasValue(o *ir.Op) bool { return o.Returns != nil && !ir.IsNever(o.Returns) }

func (e *emitter) leafClassifies() []string {
	seen := map[string]bool{}
	var out []string
	for _, fqn := range e.shape.Leaves {
		if c, _, ok := golang.PredicateNarrowing(e.p, e.op(fqn).Returns); ok && !seen[c] {
			seen[c] = true
			out = append(out, c)
		}
	}
	sort.Strings(out)
	return out
}

func (e *emitter) genTestDoc() *fileGen {
	if !e.hasTests() {
		return nil
	}
	f := e.newTestFile(fileDoc, testBodyNames)
	f.doc = comment("Package " + e.layout.TestName + " は、名前空間 " + e.view.Viewer +
		" の、テストのためのもの: 単体テストの口と、にせもの（plugins/go/spec/go.hozo の Requirement.GO_REQ12、Requirement.GO_REQ13）。")
	return f
}

// genTestLeaves はテストパッケージの leaves.go を生成する（GO_REQ12）。
func (e *emitter) genTestLeaves() *fileGen {
	s := e.shape
	if len(s.Leaves) == 0 {
		return nil
	}
	f := e.newTestFile(fileLeaves, testBodyNames)
	testing := f.im.Add("testing", "testing")
	entry := f.im.Qualifier(e.view.Viewer)
	for _, fqn := range s.Leaves {
		o := e.op(fqn)
		m := golang.MethodName(fqn)
		calls := e.ops[fqn].Calls
		f.print(comment(m + "Cases は、op " + fqn + " の、結果ごとのケース。結果の数だけ、メソッドがある。"))
		f.printf("type %sCases interface {\n", m)
		for _, r := range e.leafResults(o) {
			if r.exception == "" {
				f.printf("\t// OK は、正常に終わるケース。\n\tOK() %sCase\n", m)
				continue
			}
			f.printf("\t// %s は、例外 %s を投げるケース。\n\t%s() %sCase\n", r.name, r.exception, r.name, m)
		}
		f.print("}\n\n")
		f.print(comment(m + "Case は、op " + fqn + " の、ケース一つ: 渡す引数と、足りない確かめ。"))
		f.printf("type %sCase struct {\n", m)
		if calls {
			f.printf("\tCalls %s%s\n", entry, golang.CallsTypeName(fqn))
		}
		for _, p := range o.Params {
			f.printf("\t%s %s\n", opCaseField(p.Name, calls), f.goType(p.Type))
		}
		if hasValue(o) {
			f.printf("\t// Then は、結果が、そのケースのものだと確かめた後に、呼ばれる（nil なら、呼ばない）。got は、op が返した値、err は、op が返した失敗（正常のケースでは nil）。\n"+
				"\tThen func(t *%s.T, got %s, err error)\n", testing, f.goType(o.Returns))
		} else {
			f.printf("\t// Then は、結果が、そのケースのものだと確かめた後に、呼ばれる（nil なら、呼ばない）。err は、op が返した失敗（正常のケースでは nil）。\n"+
				"\tThen func(t *%s.T, err error)\n", testing)
		}
		f.print("}\n\n")
	}

	f.print(comment("LeafCases は、人が実装する op の、単体テストのケース。op ごとに、メソッド一つ（Leaves と同じ並び）。\n" +
		"メソッドが一つでも足りない値は、RunLeaves に渡すところでコンパイルできない。"))
	f.print("type LeafCases interface {\n")
	for _, fqn := range s.Leaves {
		m := golang.MethodName(fqn)
		f.printf("\t%s() %sCases\n", m, m)
	}
	f.print("}\n\n")

	taken := map[string]bool{}
	for _, n := range testBodyNames {
		taken[n] = true
	}
	for _, n := range f.im.Names() {
		taken[n] = true
	}
	preds := map[string]string{} // 分類の FQN → 引数の名前
	params := []string{"t *" + testing + ".T", "leaves " + entry + "Leaves"}
	for _, fqn := range e.leafClassifies() {
		name := golang.LocalName(strings.ToLower(short(fqn)[:1])+short(fqn)[1:], nil)
		for taken[name] {
			name += "_"
		}
		taken[name] = true
		preds[fqn] = name
		params = append(params, name+" "+f.im.Qualifier(e.declNS[fqn])+e.typeName(fqn)+"Cases")
	}
	params = append(params, "c LeafCases")
	f.print(comment("RunLeaves は、op ごと、結果ごとに、テストを一つ走らせる。テストの名前は、<op の FQN>/<結果>。\n" +
		"ケースごとに、leaves の op を呼び、結果が、そのケースのものであることを確かめてから、Then を呼ぶ。"))
	f.printf("func RunLeaves(%s) {\n", strings.Join(params, ", "))
	ctx := f.im.Add("context", "context") + ".Background()"
	for _, fqn := range s.Leaves {
		o := e.op(fqn)
		m := golang.MethodName(fqn)
		args := []string{ctx}
		calls := e.ops[fqn].Calls
		if calls {
			args = append(args, "k.Calls")
		}
		for _, p := range o.Params {
			args = append(args, "k."+opCaseField(p.Name, calls))
		}
		call, then := "err := leaves."+m+"("+strings.Join(args, ", ")+")", "k.Then(t, err)"
		if hasValue(o) {
			call, then = "got, "+call, "k.Then(t, got, err)"
		}
		f.printf("t.Run(%s, func(t *%s.T) {\ncases := c.%s()\n", strconv.Quote(fqn), testing, m)
		for _, r := range e.leafResults(o) {
			f.printf("t.Run(%s, func(t *%s.T) {\nk := cases.%s()\n%s\n", strconv.Quote(r.name), testing, r.name, call)
			if r.exception == "" {
				f.print("if err != nil {\nt.Fatalf(\"want no error, got %v\", err)\n}\n")
				if classify, ks, ok := golang.PredicateNarrowing(e.p, o.Returns); ok {
					e.genLeafNarrowing(f, o, classify, ks, preds[classify], ctx)
				}
			} else {
				f.printf("var want %s\nif !%s.As(err, &want) {\nt.Fatalf(\"want exception %s, got %%v\", err)\n}\n",
					f.goType(ir.Ref(r.exception)), f.im.Add("errors", "errors"), r.exception)
			}
			f.printf("if k.Then != nil {\n%s\n}\n})\n", then)
		}
		f.print("})\n")
	}
	f.print("}\n")
	return f
}

// genLeafNarrowing は葉 op の戻り値絞り込みを判定関数で検証するコードを生成する。
func (e *emitter) genLeafNarrowing(f *fileGen, o *ir.Op, classify string, ks []string, pred, ctx string) {
	cl, _ := ir.As[ir.Classify](e.lookup(classify))
	q := f.im.Qualifier(e.declNS[classify])
	tn := e.typeName(classify)
	var conds []string
	for _, k := range ks {
		conds = append(conds, "kind != "+q+golang.CaseConst(tn, k))
	}
	v := e.classifyArg(f, cl, "got", f.goType(o.Returns), o.Name)
	f.printf("if kind, err := %sClassify%s(%s, %s, %s); err != nil {\nt.Fatalf(\"want case %s of %s, got error %%v\", err)\n} else if %s {\n"+
		"t.Fatalf(\"want case %s of %s, got %%s\", [...]string{%s}[kind])\n}\n",
		q, tn, ctx, pred, v, strings.Join(ks, " or "), classify, strings.Join(conds, " && "), strings.Join(ks, " or "), classify, caseNames(cl))
}

// genTestClassify はテストパッケージの classify.go を生成する（GO_REQ12）。
func (e *emitter) genTestClassify() *fileGen {
	cs := e.testClassifies()
	if len(cs) == 0 {
		return nil
	}
	f := e.newTestFile(fileClassify, testBodyNames)
	testing := f.im.Add("testing", "testing")
	entry := f.im.Qualifier(e.view.Viewer)
	ctx := f.im.Add("context", "context") + ".Background()"
	for _, c := range cs {
		name := e.typeName(c.Name)
		subject := f.goType(c.SubjectType())
		f.print(comment(name + "Examples は、分類 " + c.Name + " の判定の、ケースごとの例: そのケースに当たる値。\n" +
			"メソッドが一つでも足りない値は、Run" + name + " に渡すところでコンパイルできない。"))
		f.printf("type %sExamples interface {\n", name)
		for _, cs := range c.Cases {
			if cs.Name == ir.Val(c.Absent) {
				continue // ない側のケースは、例を求めない
			}
			m := golang.Capitalize(cs.Name)
			f.printf("\t// %s は、ケース %s に当たる値。\n\t%s() %s\n", m, cs.Name, m, subject)
		}
		f.print("}\n\n")
		f.print(comment("Run" + name + " は、ケースごとに、テストを一つ走らせる。テストの名前は、<分類の FQN>/<ケース>。\n" +
			"ケースごとに、例の値を、判定関数 Classify" + name + " に渡し、そのケースになることを確かめる。"))
		f.printf("func Run%s(t *%s.T, cases %s%sCases, x %sExamples) {\nt.Run(%s, func(t *%s.T) {\n", name, testing, entry, name, name, strconv.Quote(c.Name), testing)
		for _, cs := range c.Cases {
			f.printf("t.Run(%s, func(t *%s.T) {\n", strconv.Quote(cs.Name), testing)
			value := "x." + golang.Capitalize(cs.Name) + "()"
			if cs.Name == ir.Val(c.Absent) {
				f.printf("var none %s\n", subject)
				value = "none"
			}
			f.printf("kind, err := %sClassify%s(%s, cases, %s)\nif err != nil {\nt.Fatalf(\"want case %s, got error %%v\", err)\n}\n", entry, name, ctx, value, cs.Name)
			f.printf("if kind != %s%s {\nt.Fatalf(\"want case %s, got %%s\", [...]string{%s}[kind])\n}\n})\n", entry, golang.CaseConst(name, cs.Name), cs.Name, caseNames(c))
		}
		f.print("})\n}\n\n")
	}
	return f
}

// checkTestNames はテストパッケージの公開識別子衝突（GO_REQ16）を検査する。
func (e *emitter) checkTestNames() {
	if !e.hasTests() {
		return
	}
	pkg := e.names("テストのパッケージ（" + e.layout.TestDir + "）")
	for _, n := range golang.PublicTestNames(e.view) {
		pkg.add(n.Name, n.What, n.Decl)
	}
	// `<Op>Case` フィールド衝突（通常は RES_REQ12 で前段拒否済み）
	for _, fqn := range e.shape.Leaves {
		fields := e.names("op " + fqn + " のケースの構造体")
		fields.add("Then", "足りない確かめ Then", "")
		calls := e.ops[fqn].Calls
		if calls {
			fields.add("Calls", "calls に書いた相手 Calls", "")
		}
		for _, p := range e.op(fqn).Params {
			fields.add(opCaseField(p.Name, calls), "引数 "+p.Name, fqn)
		}
	}
}

// checkTestDir はテストパッケージのディレクトリが子名前空間出力先と衝突する GO_REQ18 を検査する。
func (e *emitter) checkTestDir() {
	if !e.hasTests() {
		return
	}
	child := e.view.Viewer + "." + e.layout.TestName
	for _, c := range e.view.Namespaces[child] {
		if int(c.Index) != int(e.view.Config.Index) {
			continue
		}
		at := ""
		if len(e.shape.Leaves) > 0 {
			at = e.shape.Leaves[0]
		} else if cs := e.testClassifies(); len(cs) > 0 {
			at = cs[0].Name
		}
		e.errorf(codeInnerDir, at, "名前空間 %s は、単体テストの口を、テストのパッケージ %s に置くが、同じ単位（%d 番目の [[emit]]）が出力する子の名前空間 %s の出力先と重なる",
			e.view.Viewer, e.layout.TestDir, int(c.Index), child)
		return
	}
}
