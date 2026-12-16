package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"path"
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// このファイルは、テストのモジュール testkit（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ12（単体テストの口）と
// Requirement.RUST_REQ13（テストのにせもの）。決定 RUST_ADR73、RUST_ADR74、RUST_ADR76）: leaves.rs（葉の op）、classify.rs（分類の判定）、
// seams.rs（継ぎ目のテストの口）、fakes.rs（にせものと new_ops）、mod.rs、テストの対応表 hozo-tests.rust.json。
// N の名前は、完全なパスで書く（e.types を、genTestkit の間だけ、rustlang.Types.Qualified にする）。

// テストのモジュールのファイル名。
const (
	fileTestLeaves   = "leaves.rs"
	fileTestClassify = "classify.rs"
	fileTestSeams    = "seams.rs"
	fileTestFakes    = "fakes.rs"
)

// testResult は、結果ごとのケース一つ: ラベルの <結果>（name）、trait のメソッドの名前（method）、例外の FQN（正常なら ""）。
type testResult struct {
	name, method, exception string
}

// testResults は、結果（規則の持ち主は plugins/language/spec/language.hozo の language.contracts.Base.UnitTests の「葉の op」。
// Requirement.RUST_REQ12 の「葉の op」が名指す）: 正常の OK と、clauses の例外。Program にない例外と、デコレータの引数の名前は、入れない。
// withOK が偽なら、OK を入れない（受けるケースのラベル）。
func (e *emitter) testResults(clauses []ir.ThrowsClause, withOK bool) []testResult {
	var out []testResult
	if withOK {
		out = append(out, testResult{name: "OK"})
	}
	seen := map[string]bool{}
	count := map[string]int{}
	if withOK {
		count["OK"] = 1
	}
	for _, c := range clauses {
		for _, x := range c.Exceptions {
			if strings.HasPrefix(x, "$param:") || seen[x] || e.lookup(x) == nil {
				continue
			}
			seen[x] = true
			name := e.typeName(x)
			count[name]++
			out = append(out, testResult{name: name, exception: x})
		}
	}
	for i := range out {
		if out[i].exception != "" && count[out[i].name] > 1 {
			prefix := ""
			for _, seg := range strings.Split(e.declNS[out[i].exception], ".") {
				prefix += rustlang.TypeForm(seg)
			}
			out[i].name = prefix + out[i].name
		}
		out[i].method = rustlang.Ident(out[i].name)
	}
	return out
}

// leafTest は、葉一つの、テストの口。
type leafTest struct {
	op      *ir.Op
	method  string // Leaves のメソッドの名前（= LeafCases のメソッドの名前）
	typ     string // <Op>
	results []testResult
	fields  []string // <Op>Case の、引数ごとのフィールドの名前（Op.params の順）
	// refined は、戻り値を絞り込んだ、述語で決まる分類（なければ nil）と、その型。
	refined *ir.Classify
	ct      ir.CaseType
}

// refinedReturn は、op o の戻り値の型が、そのまま、述語で決まる値の分類か op の分類で絞り込んだ型なら、その型と分類。
func (e *emitter) refinedReturn(o *ir.Op) (ir.CaseType, *ir.Classify) {
	ct, isCase := o.Returns.(ir.CaseType)
	if !isCase {
		return ct, nil
	}
	cl, ok := ir.As[ir.Classify](e.lookup(ct.Classify))
	if !ok || cl.DecidedBy != ir.DecidedPredicate || cl.SubjectType() == nil {
		return ct, nil
	}
	return ct, cl
}

// leafTests は、葉ごとの、テストの口（Leaves の並び）。
func (e *emitter) leafTests() []leafTest {
	var out []leafTest
	for _, o := range e.leaves() {
		lt := leafTest{op: o, method: rustlang.Ident(short(o.Name)), typ: rustlang.TypeForm(short(o.Name)), results: e.testResults(o.Throws, true)}
		for _, p := range o.Params {
			field := rustlang.Ident(p.Name)
			if field == "then" {
				field += "_"
			}
			lt.fields = append(lt.fields, field)
		}
		lt.ct, lt.refined = e.refinedReturn(o)
		out = append(out, lt)
	}
	return out
}

// leafPredicate は、run_leaves の、戻り値の確かめに使う分類の述語の引数一つ。
type leafPredicate struct {
	classify *ir.Classify
	param    string
}

// leafPredicates は、run_leaves の、分類の述語の引数（分類の FQN の辞書順）。名前は、Impl::new の、その分類の引数と同じ決まりで、
// 走らせる関数の中の名前と当たれば、末尾に _。
func (e *emitter) leafPredicates(tests []leafTest) []leafPredicate {
	seen := map[string]*ir.Classify{}
	var fqns []string
	for _, lt := range tests {
		if lt.refined != nil && seen[lt.refined.Name] == nil {
			seen[lt.refined.Name] = lt.refined
			fqns = append(fqns, lt.refined.Name)
		}
	}
	sort.Strings(fqns)
	taken := map[string]bool{"leaves": true, "c": true, "s": true, "k": true, "got": true, "v": true}
	var out []leafPredicate
	for _, fqn := range fqns {
		param := rustlang.Ident(short(fqn))
		for taken[param] {
			param += "_"
		}
		taken[param] = true
		out = append(out, leafPredicate{classify: seen[fqn], param: param})
	}
	return out
}

// classifyTests は、分類の判定の口を持つ分類（Requirement.RUST_REQ12 の「分類の判定」: N が宣言した、述語で決まる値の分類と op の分類。宣言順）。
func (e *emitter) classifyTests() []*ir.Classify {
	var out []*ir.Classify
	for _, c := range e.predicateClassifies() {
		if _, ofStates := c.SubjectStates(); !ofStates && c.SubjectType() != nil {
			out = append(out, c)
		}
	}
	return out
}

// runName は、分類 c を走らせる関数の名前 run_<c>。
func runName(c *ir.Classify) string {
	return "run_" + strings.TrimPrefix(rustlang.ClassifyFunc(c.Name), "classify_")
}

// seamCatch は、継ぎ目一つが、受ける例外一つ: 例外の FQN と、それを受けた節の扱い。
type seamCatch struct {
	exception string
	mode      ir.CatchMode
	name      string // ラベルの <例外の名前>
}

// seamTest は、継ぎ目一つの、テスト。
type seamTest struct {
	op      *ir.Op
	seam    seam
	dec     *ir.Decorator
	results []testResult
	catches []seamCatch
	throws  []string // デコレータが投げうる例外（受けるケースの確かめ）
}

// seamTestSet は、継ぎ目のテストの口（Requirement.RUST_REQ12 の「継ぎ目のテストの口」）の、名前の表。
type seamTestSet struct {
	tests      []seamTest
	decorators []string            // 対象のデコレータの FQN（最初に出てくる継ぎ目の順）
	calls      []*ir.Op            // <Op>Call を持つ op（宣言順）
	callFields map[string][]string // op の FQN → <Op>Call の、引数ごとのフィールドの名前
	caught     []string            // 人が値を書く、受けさせる例外の FQN（最初に出てくる継ぎ目の順）
}

// hasValue は、op o が、値を返すか（戻り値のない op と、never を返す op は、返さない）。
func hasValue(o *ir.Op) bool { return o.Returns != nil && !ir.IsNever(o.Returns) }

// seamTests は、継ぎ目のテストの口の対象（Seams の並び。never を返す op の継ぎ目は、除く）。
func (e *emitter) seamTests() *seamTestSet {
	set := &seamTestSet{callFields: map[string][]string{}}
	seenDec, seenCaught, seenCall := map[string]bool{}, map[string]bool{}, map[string]bool{}
	for _, o := range e.ops {
		if ir.IsNever(o.Returns) {
			continue
		}
		for _, sm := range e.seamsOf(o) {
			d, ok := e.opDecorator(sm.decorator)
			if !ok {
				e.errorf(codeInternal, sm.decorator, "継ぎ目のデコレータ %s が Program にない（生成器の不具合）", sm.decorator)
				continue
			}
			st := seamTest{op: o, seam: sm, dec: d, results: e.testResults(d.Throws, true)}
			st.catches, st.throws = e.seamCatches(o, sm.decorator, d)
			set.tests = append(set.tests, st)
			if !seenDec[sm.decorator] {
				seenDec[sm.decorator] = true
				set.decorators = append(set.decorators, sm.decorator)
			}
			if !seenCall[o.Name] {
				seenCall[o.Name] = true
				var fields []string
				for _, p := range o.Params {
					field := rustlang.Ident(p.Name)
					if field == "returns" {
						field += "_"
					}
					fields = append(fields, field)
				}
				set.callFields[o.Name] = fields
				if len(fields) > 0 || hasValue(o) {
					set.calls = append(set.calls, o)
				}
			}
			for _, c := range st.catches {
				if x, ok := ir.As[ir.Exception](e.lookup(c.exception)); ok && len(x.Params) > 0 && !seenCaught[c.exception] {
					seenCaught[c.exception] = true
					set.caught = append(set.caught, c.exception)
				}
			}
		}
	}
	return set
}

// seamRelation は、デコレータ d の throws の節が、例外 x に付けた関係: "prevents" か "keeps"。関係がない、両方ある、は ""。
func seamRelation(d *ir.Decorator, x string) string {
	prevents, keeps := false, false
	for _, c := range d.Throws {
		for _, y := range c.Exceptions {
			if y != x {
				continue
			}
			for _, r := range c.Relations {
				switch r.Kind {
				case ir.Prevents:
					prevents = true
				case ir.Keeps:
					keeps = true
				}
			}
		}
	}
	switch {
	case prevents && !keeps:
		return "prevents"
	case keeps && !prevents:
		return "keeps"
	}
	return ""
}

// argTargets は、デコレータの適用の引数の値が指す宣言の FQN の列（ref は一つ、refs と list は、複数）。op の引数名と、リテラルは、含めない。
func argTargets(v ir.ArgValue) []string {
	var out []string
	switch x := v.(type) {
	case ir.RefValue:
		if !strings.HasPrefix(x.Target, "$param:") {
			out = append(out, x.Target)
		}
	case ir.RefsValue:
		for _, t := range x.Targets {
			if !strings.HasPrefix(t, "$param:") {
				out = append(out, t)
			}
		}
	case ir.ListValue:
		for _, item := range x.Items {
			out = append(out, argTargets(item)...)
		}
	}
	return out
}

// seamCatches は、op o への、デコレータ d（FQN は fqn）の適用のすべてについて、受ける例外（catches の節の例外。節の順。同じ例外は、
// 一度だけで、扱いは、最初の節のもの）と、デコレータが投げうる例外（throws の節の例外。書かれた順。同じ例外は、一度だけ）。デコレータの
// 引数の名前は、その適用が渡した例外で置き換える（規則の持ち主は plugins/language/spec/language.hozo の language.contracts.Base.DecoratorTests の「受けるケース」）。Program にない例外は、入れない。
func (e *emitter) seamCatches(o *ir.Op, fqn string, d *ir.Decorator) (catches []seamCatch, throws []string) {
	seenCatch, seenThrow := map[string]bool{}, map[string]bool{}
	for _, app := range o.Decorators {
		if app.Decorator != fqn {
			continue
		}
		subst := func(name string) []string {
			param, ok := strings.CutPrefix(name, "$param:")
			if !ok {
				return []string{name}
			}
			for _, a := range app.Args {
				if a.Param == param {
					return argTargets(a.Value)
				}
			}
			return nil
		}
		for _, c := range d.Catches {
			for _, raw := range c.Exceptions {
				for _, x := range subst(raw) {
					if seenCatch[x] || e.lookup(x) == nil {
						continue
					}
					seenCatch[x] = true
					catches = append(catches, seamCatch{exception: x, mode: c.Mode})
				}
			}
		}
		for _, c := range d.Throws {
			for _, raw := range c.Exceptions {
				for _, x := range subst(raw) {
					if seenThrow[x] || e.lookup(x) == nil {
						continue
					}
					seenThrow[x] = true
					throws = append(throws, x)
				}
			}
		}
	}
	// ラベルの名前の決まりは、結果と同じ
	var clause ir.ThrowsClause
	for _, c := range catches {
		clause.Exceptions = append(clause.Exceptions, c.exception)
	}
	for i, r := range e.testResults([]ir.ThrowsClause{clause}, false) {
		catches[i].name = r.name
	}
	return catches, throws
}

// decoratorType は、デコレータ fqn の <D>: FQN のセグメントを、それぞれ型の形にして連結したもの（t.traced → TTraced）。
func decoratorType(fqn string) string {
	var b strings.Builder
	for i, seg := range strings.Split(fqn, ".") {
		form := rustlang.TypeForm(seg)
		if i > 0 {
			form = strings.TrimPrefix(form, "_") // 前に字が付くので、数字で始まる語の `_` を除く（rustlang.CheckedUnitName と同じ）
		}
		b.WriteString(form)
	}
	return b.String()
}

// caughtMethod は、受けさせる例外 x の値を返す SeamCases のメソッドの名前 caught_<セグメントの関数の形を _ で>。
func caughtMethod(x string) string {
	segs := strings.Split(x, ".")
	for i, s := range segs {
		segs[i] = rustlang.FuncForm(s)
	}
	return "caught_" + strings.Join(segs, "_")
}

// fakesWanted は、fakes.rs を出すか（Requirement.RUST_REQ13 の「出すとき」: Impl::new が、引数を一つでも取る）。
func (e *emitter) fakesWanted() bool {
	if len(e.ops) == 0 {
		return false
	}
	return len(e.leaves()) > 0 || len(e.units) > 0 || len(e.predicates) > 0 || len(e.deps) > 0 || e.seamsParam != ""
}

// testkitWanted は、テストのモジュールを作るか。
func (e *emitter) testkitWanted() bool {
	return len(e.leaves()) > 0 || len(e.classifyTests()) > 0 || len(e.seamTests().tests) > 0 || e.fakesWanted()
}

// genTestkit は、テストのモジュールのファイル（作らなければ nil）。
func (e *emitter) genTestkit() []plugin.File {
	if !e.testkitWanted() {
		return nil
	}
	saved := e.types
	e.types = e.types.Qualified()
	defer func() { e.types = saved }()

	dir := e.layout.TestDir()
	head := header() + "\n#![allow(dead_code)]\n\n"
	var files []plugin.File
	var tests []plugin.RequiredTest
	var mods []string
	add := func(name, body string, mapped bool) {
		if body == "" {
			return
		}
		f := plugin.File{Path: path.Join(dir, name), Content: head + strings.TrimRight(body, "\n") + "\n"}
		files = append(files, f)
		mods = append(mods, strings.TrimSuffix(name, ".rs"))
		if !mapped {
			return
		}
		got, err := rustlang.TestMap(f.Path, f.Content)
		if err != nil {
			e.errorf(codeInternal, "", "テストの対応表を作れない（生成器の不具合）: %v", err)
			return
		}
		tests = append(tests, got...)
	}
	add(fileTestLeaves, e.genTestLeaves(), true)
	add(fileTestClassify, e.genTestClassify(), true)
	add(fileTestSeams, e.genTestSeams(), true)
	if e.fakesWanted() {
		add(fileTestFakes, e.genTestFakes(), false)
	}
	sort.Strings(mods)
	var decl, uses string
	for _, m := range mods {
		decl += "mod " + m + ";\n"
		uses += "pub use " + m + "::*;\n"
	}
	files = append(files, plugin.File{Path: path.Join(dir, fileMod), Content: header() + "\n" +
		comment("//!", "名前空間 "+e.view.Viewer+" の、テストのためのもの: 単体テストの口と、にせもの（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ12、Requirement.RUST_REQ13）。", "") +
		"\n" + decl + "\n" + uses})
	if len(tests) > 0 {
		files = append(files, sdk.TestMapFile(dir, e.transpiler, tests))
	}
	return files
}

// classifyCall は、分類 cl の判定の関数の、完全なパス。
func (e *emitter) classifyCall(cl *ir.Classify) string {
	return e.declHome(cl.Name, cl.Name) + "::" + rustlang.ClassifyFunc(cl.Name)
}

// thenType は、<Op>Case の then の型。
func (e *emitter) thenType(o *ir.Op) string {
	return "Option<Box<dyn Fn(&" + result(e.opReturn(o)) + ")>>"
}

// exceptionMatch は、got が、例外 x の失敗であることを確かめる match（字下げ indent）。
func (e *emitter) exceptionMatch(x, at, indent string) string {
	return indent + "match &got {\n" +
		indent + "    Err(err) if err.downcast_ref::<" + e.typePath(x, at) + ">().is_some() => {}\n" +
		indent + "    Err(err) => panic!(\"want exception " + x + ", got {}\", err),\n" +
		indent + "    Ok(_) => panic!(\"want exception " + x + ", got no error\"),\n" +
		indent + "}\n"
}

const noErrorCheck = "        if let Err(err) = &got {\n            panic!(\"want no error, got {}\", err);\n        }\n"

// genTestLeaves は leaves.rs の本体。葉がなければ ""。
func (e *emitter) genTestLeaves() string {
	tests := e.leafTests()
	if len(tests) == 0 {
		return ""
	}
	var blocks []string
	for _, lt := range tests {
		o := lt.op
		var b strings.Builder
		b.WriteString(doc(lt.typ+"Cases は、op "+o.Name+" の、結果ごとのケース。結果の数だけ、メソッドがある。", ""))
		b.WriteString("pub trait " + lt.typ + "Cases {\n")
		for _, r := range lt.results {
			if r.exception == "" {
				b.WriteString("    /// " + r.method + " は、正常に終わるケース。\n")
			} else {
				b.WriteString("    /// " + r.method + " は、例外 " + r.exception + " を投げるケース。\n")
			}
			b.WriteString("    fn " + r.method + "(&self) -> " + lt.typ + "Case;\n")
		}
		b.WriteString("}\n")
		blocks = append(blocks, b.String())
		b.Reset()
		b.WriteString(doc(lt.typ+"Case は、op "+o.Name+" の、ケース一つ: 渡す引数と、足りない確かめ。", ""))
		b.WriteString("pub struct " + lt.typ + "Case {\n")
		if e.hasCalls(o) {
			b.WriteString("    pub calls: Box<dyn " + e.homePath(e.view.Viewer, "") + "::" + callsTrait(o.Name) + ">,\n")
		}
		for i, p := range o.Params {
			b.WriteString("    pub " + lt.fields[i] + ": " + e.rustType(p.Type, o.Name) + ",\n")
		}
		b.WriteString("    /// then は、結果が、そのケースのものだと確かめた後に、op が返したものを受け取る（None なら、呼ばない）。\n")
		b.WriteString("    pub then: " + e.thenType(o) + ",\n}\n")
		blocks = append(blocks, b.String())
	}
	var b strings.Builder
	b.WriteString(doc("LeafCases は、人が実装する op の、単体テストのケース。op ごとに、メソッド一つ（Leaves と同じ並び）。\nメソッドが一つでも足りない impl は、コンパイルできない。", ""))
	b.WriteString("pub trait LeafCases {\n")
	for _, lt := range tests {
		b.WriteString("    fn " + lt.method + "(&self) -> &dyn " + lt.typ + "Cases;\n")
	}
	b.WriteString("}\n")
	blocks = append(blocks, b.String())

	preds := e.leafPredicates(tests)
	params := []string{"leaves: &dyn " + e.homePath(e.view.Viewer, "") + "::Leaves"}
	predOf := map[string]string{}
	for _, p := range preds {
		params = append(params, p.param+": &dyn "+e.casesPath(p.classify, p.classify.Name))
		predOf[p.classify.Name] = p.param
	}
	params = append(params, "c: &dyn LeafCases")
	b.Reset()
	b.WriteString(doc("run_leaves は、op ごと、結果ごとに、テストのケースを一つずつ走らせる（呼んだテスト一つの中で。hozo_runtime::testing::Suite）。\nケースの名前は、<op の FQN>/<結果>。ケースごとに、leaves の op を呼び、結果が、そのケースのものであることを確かめてから、then を呼ぶ。", ""))
	b.WriteString("pub fn run_leaves(" + strings.Join(params, ", ") + ") {\n    let mut s = hozo_runtime::testing::Suite::new();\n")
	for _, lt := range tests {
		o := lt.op
		args := make([]string, 0, len(lt.fields)+1)
		if e.hasCalls(o) {
			args = append(args, "&*k.calls")
		}
		for _, f := range lt.fields {
			args = append(args, "&k."+f)
		}
		for _, r := range lt.results {
			b.WriteString("    s.case(" + strconv.Quote(o.Name+"/"+r.name) + ", || {\n")
			b.WriteString("        let k = c." + lt.method + "()." + r.method + "();\n")
			b.WriteString("        let got = leaves." + lt.method + "(" + strings.Join(args, ", ") + ");\n")
			if r.exception != "" {
				b.WriteString(e.exceptionMatch(r.exception, o.Name, "        "))
			} else {
				b.WriteString(noErrorCheck)
				if lt.refined != nil {
					b.WriteString(e.refinedCheck(lt, predOf[lt.refined.Name]))
				}
			}
			b.WriteString("        if let Some(then) = &k.then {\n            then(&got);\n        }\n    });\n")
		}
	}
	b.WriteString("    s.finish();\n}\n")
	blocks = append(blocks, b.String())
	return strings.Join(blocks, "\n")
}

// refinedCheck は、戻り値を絞り込んだ葉の、正常のケースの、判定の関数の確かめ。pred は、述語の引数の名前。
func (e *emitter) refinedCheck(lt leafTest, pred string) string {
	cl, ct := lt.refined, lt.ct
	enum := e.typePath(cl.Name, lt.op.Name)
	value := "v"
	if _, optional := cl.SubjectType().(ir.OptionalType); optional {
		if _, same := stripCase(lt.op.Returns).(ir.OptionalType); !same {
			value = "&Some(<" + e.rustType(lt.op.Returns, lt.op.Name) + ">::clone(v))"
		}
	}
	patterns, names := make([]string, len(ct.Cases)), make([]string, len(ct.Cases))
	for i, k := range ct.Cases {
		patterns[i], names[i] = enum+"::"+rustlang.TypeForm(k), k
	}
	want := "want case " + strings.Join(names, " or ") + " of " + cl.Name
	return "        if let Ok(v) = &got {\n" +
		"            match " + e.classifyCall(cl) + "(" + pred + ", " + value + ") {\n" +
		"                Ok(" + strings.Join(patterns, " | ") + ") => {}\n" +
		"                Ok(kind) => panic!(\"" + want + ", got {}\", kind.name()),\n" +
		"                Err(err) => panic!(\"" + want + ", got error {}\", err),\n" +
		"            }\n        }\n"
}

// genTestClassify は classify.rs の本体。対象の分類がなければ ""。
func (e *emitter) genTestClassify() string {
	var blocks []string
	for _, c := range e.classifyTests() {
		name := e.typeName(c.Name)
		subject := e.rustType(c.SubjectType(), c.Name)
		var b strings.Builder
		b.WriteString(doc(name+"Examples は、分類 "+c.Name+" の判定の、ケースごとの例: そのケースに当たる値。\nメソッドが一つでも足りない impl は、コンパイルできない。", ""))
		b.WriteString("pub trait " + name + "Examples {\n")
		for _, cs := range c.Cases {
			if cs.Name == absentCase(c) {
				continue
			}
			m := rustlang.Ident(cs.Name)
			b.WriteString("    /// " + m + " は、ケース " + cs.Name + " に当たる値。\n    fn " + m + "(&self) -> " + subject + ";\n")
		}
		b.WriteString("}\n")
		blocks = append(blocks, b.String())
		b.Reset()
		fn, enum := e.classifyCall(c), e.typePath(c.Name, c.Name)
		b.WriteString(doc(runName(c)+" は、分類のケースごとに、テストのケースを一つずつ走らせる（呼んだテスト一つの中で。hozo_runtime::testing::Suite）。\nケースの名前は、<分類の FQN>/<ケース>。ケースごとに、例の値を、判定の関数 "+rustlang.ClassifyFunc(c.Name)+" に渡し、そのケースになることを確かめる。", ""))
		b.WriteString("pub fn " + runName(c) + "(cases: &dyn " + e.casesPath(c, c.Name) + ", x: &dyn " + name + "Examples) {\n    let mut s = hozo_runtime::testing::Suite::new();\n")
		for _, cs := range c.Cases {
			value := "&x." + rustlang.Ident(cs.Name) + "()"
			if cs.Name == absentCase(c) {
				value = "&None"
			}
			b.WriteString("    s.case(" + strconv.Quote(c.Name+"/"+cs.Name) + ", || {\n" +
				"        match " + fn + "(cases, " + value + ") {\n" +
				"            Ok(" + enum + "::" + rustlang.TypeForm(cs.Name) + ") => {}\n" +
				"            Ok(kind) => panic!(\"want case " + cs.Name + ", got {}\", kind.name()),\n" +
				"            Err(err) => panic!(\"want case " + cs.Name + ", got error {}\", err),\n" +
				"        }\n    });\n")
		}
		b.WriteString("    s.finish();\n}\n")
		blocks = append(blocks, b.String())
	}
	return strings.Join(blocks, "\n")
}

// genTestSeams は seams.rs の本体。対象の継ぎ目がなければ ""。
func (e *emitter) genTestSeams() string {
	set := e.seamTests()
	if len(set.tests) == 0 {
		return ""
	}
	seamsPath := e.homePath(e.view.Viewer, "") + "::Seams"
	decs := map[string]*ir.Decorator{}
	for _, st := range set.tests {
		decs[st.seam.decorator] = st.dec
	}
	var blocks []string
	for _, fqn := range set.decorators {
		d, name := decs[fqn], decoratorType(fqn)
		var b strings.Builder
		b.WriteString(doc(name+"Cases は、デコレータ "+fqn+" の、結果ごとのケース。結果の数だけ、メソッドがある。", ""))
		b.WriteString("pub trait " + name + "Cases {\n")
		for _, r := range e.testResults(d.Throws, true) {
			if r.exception == "" {
				b.WriteString("    /// " + r.method + " は、op の中身を、ちょうど一度呼んで、その結果を、そのまま返すケース。\n")
			} else {
				note := ""
				switch seamRelation(d, r.exception) {
				case "prevents":
					note = "（prevents effects: op の中身を、呼ばない）"
				case "keeps":
					note = "（keeps effects: op の中身を、呼んでいる）"
				}
				b.WriteString("    /// " + r.method + " は、例外 " + r.exception + " を投げるケース" + note + "。\n")
			}
			b.WriteString("    fn " + r.method + "(&self) -> " + name + "Case;\n")
		}
		b.WriteString("}\n")
		blocks = append(blocks, b.String())
		blocks = append(blocks, doc(name+"Case は、デコレータ "+fqn+" の、ケース一つ: その結果になる状態の、継ぎ目の実装。", "")+
			"pub struct "+name+"Case {\n    /// seams は、継ぎ目の実装。走らせる側が、付けた op ごとに、使う。\n    pub seams: std::rc::Rc<dyn "+seamsPath+">,\n}\n")
	}
	for _, o := range set.calls {
		var b strings.Builder
		typ := rustlang.TypeForm(short(o.Name)) + "Call"
		b.WriteString(doc(typ+" は、継ぎ目を持つ op "+o.Name+" を、継ぎ目のテストで呼ぶ値: op の引数と、にせものの中身が返す値。", ""))
		b.WriteString("pub struct " + typ + " {\n")
		for i, p := range o.Params {
			b.WriteString("    pub " + set.callFields[o.Name][i] + ": " + e.rustType(p.Type, o.Name) + ",\n")
		}
		if hasValue(o) {
			b.WriteString("    /// returns は、にせものの中身が、正常に終わるときに返す値。\n    pub returns: " + e.opReturn(o) + ",\n")
		}
		b.WriteString("}\n")
		blocks = append(blocks, b.String())
	}
	var b strings.Builder
	b.WriteString(doc("SeamCases は、継ぎ目を持つデコレータの、テストのケース: デコレータごとのケースと、継ぎ目を持つ op を呼ぶ値と、受けさせる例外の値。\nメソッドが一つでも足りない impl は、コンパイルできない。", ""))
	b.WriteString("pub trait SeamCases {\n")
	for _, fqn := range set.decorators {
		name := decoratorType(fqn)
		b.WriteString("    fn " + rustlang.Ident(name) + "(&self) -> &dyn " + name + "Cases;\n")
	}
	for _, o := range set.calls {
		m := rustlang.Ident(short(o.Name)) + "_call"
		b.WriteString("    /// " + m + " は、op " + o.Name + " を、継ぎ目のテストで呼ぶ値。\n    fn " + m + "(&self) -> " + rustlang.TypeForm(short(o.Name)) + "Call;\n")
	}
	for _, x := range set.caught {
		b.WriteString("    /// " + caughtMethod(x) + " は、継ぎ目に受けさせる例外 " + x + " の値。\n    fn " + caughtMethod(x) + "(&self) -> " + e.typePath(x, "") + ";\n")
	}
	b.WriteString("}\n")
	blocks = append(blocks, b.String())

	catching := false
	for _, st := range set.tests {
		catching = catching || len(st.catches) > 0
	}
	text := "run_seams は、継ぎ目ごと（付けた op と、デコレータの組）、結果ごとに、テストのケースを一つずつ走らせる（呼んだテスト一つの中で。\n" +
		"hozo_runtime::testing::Suite）。ケースの名前は、<op の FQN>@<デコレータの FQN>/<結果>。ケースごとに、継ぎ目を、にせものの中身\n" +
		"（呼ばれた回数を数え、値を返す op では、呼ぶ値の returns を返す）と一緒に呼び、結果が、そのケースのものであることを確かめる。"
	if catching {
		text += "\n例外を受けるデコレータの継ぎ目には、受ける例外ごとのケース（<op の FQN>@<デコレータの FQN>/catches/<例外の名前>）を足す:\n" +
			"正常のケースの継ぎ目を、その例外を返す、にせものの中身と一緒に呼び、デコレータの宣言のとおりに終わることを確かめる。"
	}
	b.Reset()
	b.WriteString(doc(text, ""))
	b.WriteString("pub fn run_seams(c: &dyn SeamCases) {\n    let mut s = hozo_runtime::testing::Suite::new();\n")
	hasCall := map[string]bool{}
	for _, o := range set.calls {
		hasCall[o.Name] = true
	}
	caughtOf := map[string]bool{}
	for _, x := range set.caught {
		caughtOf[x] = true
	}
	for _, st := range set.tests {
		o := st.op
		dm := rustlang.Ident(decoratorType(st.seam.decorator))
		args := make([]string, 0, len(o.Params)+1)
		under := make([]string, len(o.Params))
		for i, f := range set.callFields[o.Name] {
			args = append(args, "&v."+f)
			under[i] = "_"
		}
		closure := "&|" + strings.Join(under, ", ") + "| {\n            calls.set(calls.get() + 1);\n            "
		call := func(ret string) string {
			return "        let got = k.seams." + st.seam.method + "(" + strings.Join(append(append([]string{}, args...), closure+ret+"\n        }"), ", ") + ");\n"
		}
		okReturn := "Ok(())"
		if hasValue(o) {
			okReturn = "Ok(<" + e.opReturn(o) + ">::clone(&v.returns))"
		}
		prelude := func(result string) string {
			out := "        let k = c." + dm + "()." + result + "();\n"
			if hasCall[o.Name] {
				out += "        let v = c." + rustlang.Ident(short(o.Name)) + "_call();\n"
			}
			return out + "        let calls = std::cell::Cell::new(0);\n"
		}
		label := o.Name + "@" + st.seam.decorator + "/"
		for _, r := range st.results {
			b.WriteString("    s.case(" + strconv.Quote(label+r.name) + ", || {\n" + prelude(r.method) + call(okReturn))
			if r.exception == "" {
				b.WriteString(noErrorCheck + calledOnce(""))
			} else {
				b.WriteString(e.exceptionMatch(r.exception, o.Name, "        "))
				switch seamRelation(st.dec, r.exception) {
				case "prevents":
					b.WriteString("        if calls.get() != 0 {\n            panic!(\"want the body not called (prevents effects), got {}\", calls.get());\n        }\n")
				case "keeps":
					b.WriteString(calledOnce(" (keeps effects)"))
				}
			}
			b.WriteString("    });\n")
		}
		for _, cc := range st.catches {
			x := cc.exception
			value := e.typePath(x, o.Name) + " {}"
			if caughtOf[x] {
				value = "c." + caughtMethod(x) + "()"
			}
			b.WriteString("    s.case(" + strconv.Quote(label+"catches/"+cc.name) + ", || {\n" + prelude("ok") + call("Err("+value+".into())"))
			thrown := false
			for _, y := range st.throws {
				thrown = thrown || y == x
			}
			if cc.mode == ir.Ignores || (cc.mode == ir.Recovers && len(st.throws) == 0) {
				b.WriteString("        if let Err(err) = &got {\n            panic!(\"want no error (catches " + x + " " + ir.Text(cc.mode) + "), got {}\", err);\n        }\n")
			} else if !thrown || cc.mode == ir.Recovers {
				b.WriteString("        match &got {\n")
				if !thrown {
					b.WriteString("            Err(err) if err.downcast_ref::<" + e.typePath(x, o.Name) + ">().is_some() => panic!(\"want exception " + x + " caught (" + ir.Text(cc.mode) + "), got {}\", err),\n")
				}
				if cc.mode == ir.Recovers {
					conds := make([]string, len(st.throws))
					for i, y := range st.throws {
						conds[i] = "err.downcast_ref::<" + e.typePath(y, o.Name) + ">().is_none()"
					}
					b.WriteString("            Err(err) if " + strings.Join(conds, " && ") + " => panic!(\"want no error or one of the decorator's exceptions (" + strings.Join(st.throws, ", ") + "), got {}\", err),\n")
				}
				b.WriteString("            _ => {}\n        }\n")
			}
			b.WriteString(calledOnce("") + "    });\n")
		}
	}
	b.WriteString("    s.finish();\n}\n")
	blocks = append(blocks, b.String())
	return strings.Join(blocks, "\n")
}

// calledOnce は、中身が、ちょうど一度呼ばれたことの確かめ。note は、文面の補い。
func calledOnce(note string) string {
	return "        if calls.get() != 1 {\n            panic!(\"want the body called once" + note + ", got {}\", calls.get());\n        }\n"
}
