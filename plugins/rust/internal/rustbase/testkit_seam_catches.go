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

// seamCatches は op o へのデコレータ適用群から `$param:` を展開した catches / throws 例外一覧を返す（RUST_REQ12）。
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
	var clause ir.ThrowsClause
	for _, c := range catches {
		clause.Exceptions = append(clause.Exceptions, c.exception)
	}
	for i, r := range e.testResults([]ir.ThrowsClause{clause}, false) {
		catches[i].name = r.name
	}
	return catches, throws
}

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

func caughtMethod(x string) string {
	segs := strings.Split(x, ".")
	for i, s := range segs {
		segs[i] = rustlang.FuncForm(s)
	}
	return "caught_" + strings.Join(segs, "_")
}

// fakesWanted は fakes.rs を生成するか返す（Impl::new が引数を 1 つ以上持つとき: RUST_REQ13）。
func (e *emitter) fakesWanted() bool {
	if len(e.ops) == 0 {
		return false
	}
	return len(e.leaves()) > 0 || len(e.units) > 0 || len(e.predicates) > 0 || len(e.deps) > 0 || e.seamsParam != ""
}

func (e *emitter) testkitWanted() bool {
	return len(e.leaves()) > 0 || len(e.classifyTests()) > 0 || len(e.seamTests().tests) > 0 || e.fakesWanted()
}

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

func (e *emitter) classifyCall(cl *ir.Classify) string {
	return e.declHome(cl.Name, cl.Name) + "::" + rustlang.ClassifyFunc(cl.Name)
}

func (e *emitter) thenType(o *ir.Op) string {
	return "Option<Box<dyn Fn(&" + result(e.opReturn(o)) + ")>>"
}

func (e *emitter) exceptionMatch(x, at, indent string) string {
	return indent + "match &got {\n" +
		indent + "    Err(err) if err.downcast_ref::<" + e.typePath(x, at) + ">().is_some() => {}\n" +
		indent + "    Err(err) => panic!(\"want exception " + x + ", got {}\", err),\n" +
		indent + "    Ok(_) => panic!(\"want exception " + x + ", got no error\"),\n" +
		indent + "}\n"
}

const noErrorCheck = "        if let Err(err) = &got {\n            panic!(\"want no error, got {}\", err);\n        }\n"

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
