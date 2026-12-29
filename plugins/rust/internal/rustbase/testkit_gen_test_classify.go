package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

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

func calledOnce(note string) string {
	return "        if calls.get() != 1 {\n            panic!(\"want the body called once" + note + ", got {}\", calls.get());\n        }\n"
}
