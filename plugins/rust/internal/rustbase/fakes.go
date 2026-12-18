package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// testkit/fakes.rs（フェイク型・Fakes・new_ops）の生成（RUST_REQ13）。

type fakeMethod struct {
	sig     string   // `fn` から戻り値まで
	name    string   // メソッドの名前（= にせもののフィールドの名前）
	args    []string // 覚える引数の名前（継ぎ目の body を除く）
	types   []string // その型（& を除く）
	returns string   // op の形の Result の中身
	real    string   // 本物を呼ぶ式（なければ ""）
}

func (m fakeMethod) fakeField() string {
	tuple := "()"
	switch len(m.types) {
	case 0:
	case 1:
		tuple = "(" + m.types[0] + ",)"
	default:
		tuple = "(" + strings.Join(m.types, ", ") + ")"
	}
	if m.returns == "()" {
		return "hozo_runtime::testing::FakeVoid<" + tuple + ">"
	}
	return "hozo_runtime::testing::Fake<" + tuple + ", " + m.returns + ">"
}

func (m fakeMethod) call(recv, typ string) string {
	clones := make([]string, len(m.args))
	for i, a := range m.args {
		clones[i] = "<" + m.types[i] + ">::clone(" + a + ")"
	}
	tuple := "(" + strings.Join(clones, ", ") + ")"
	if len(clones) == 1 {
		tuple = "(" + clones[0] + ",)"
	}
	real := "None"
	if m.real != "" {
		real = "Some(&|| " + m.real + ")"
	}
	return "        self." + recv + m.name + ".call(" + rustlang.RustString(typ+"."+m.name) + ", " + tuple + ", " + real + ")\n"
}

// opFakeMethods は Leaves / `<M>Ops` のフェイクメソッド一覧を返す（calls 口は記録せず本物へ渡す: RUST_REQ13）。
func (e *emitter) opFakeMethods(ops []*ir.Op, real bool) []fakeMethod {
	var out []fakeMethod
	for _, o := range ops {
		m := fakeMethod{sig: e.opSignature(o), name: rustlang.Ident(short(o.Name)), returns: e.opReturn(o)}
		for _, p := range o.Params {
			m.args = append(m.args, rustlang.Ident(p.Name))
			m.types = append(m.types, e.rustType(p.Type, o.Name))
		}
		if real {
			args := m.args
			if e.hasCalls(o) {
				m.sig = e.leafSignature(o, e.homePath(e.view.Viewer, "")+"::")
				args = append([]string{"calls"}, args...)
			}
			m.real = "self.real." + m.name + "(" + strings.Join(args, ", ") + ")"
		}
		out = append(out, m)
	}
	return out
}

func fakeStruct(head, typ, iface, target, recv string, methods []fakeMethod) []string {
	var def strings.Builder
	def.WriteString(head + "#[derive(Default)]\npub struct " + typ + " {\n")
	for _, m := range methods {
		def.WriteString("    pub " + m.name + ": " + m.fakeField() + ",\n")
	}
	def.WriteString("}\n")
	impls := make([]string, len(methods))
	for i, m := range methods {
		impls[i] = "    " + m.sig + " {\n" + m.call(recv, typ) + "    }\n"
	}
	return []string{def.String(), "impl " + iface + " for " + target + " {\n" + strings.Join(impls, "\n") + "}\n"}
}

// withName は `With<fake>` を返す（`With` が前置されるため先頭 `_` を除く）。
func withName(fake string) string { return "With" + strings.TrimPrefix(fake, "_") }

func withStruct(fake, iface string) string {
	return doc(withName(fake)+" は、"+fake+" と本物を、"+iface+" にする。", "") +
		"struct " + withName(fake) + " {\n    fake: std::rc::Rc<" + fake + ">,\n    real: std::rc::Rc<dyn " + iface + ">,\n}\n"
}

func (e *emitter) genTestFakes() string {
	home := e.homePath(e.view.Viewer, "")
	var blocks []string
	type field struct{ name, typ, comment string }
	var fields []field
	var args, humans []string
	taken := map[string]bool{"f": true}
	human := func(name string) string {
		for taken[name] {
			name += "_"
		}
		taken[name] = true
		return name
	}
	var kinds []string

	if leaves := e.leaves(); len(leaves) > 0 {
		iface := home + "::Leaves"
		blocks = append(blocks, fakeStruct(doc("LeavesFake は、人が実装する op（"+iface+"）のにせもの。op ごとに、フィールド一つ。\n言われていない op は、本物（new_ops に渡したもの）を呼ぶ。", ""),
			"LeavesFake", iface, "WithLeavesFake", "fake.", e.opFakeMethods(leaves, true))...)
		blocks = append(blocks[:len(blocks)-1], withStruct("LeavesFake", iface), blocks[len(blocks)-1])
		fields = append(fields, field{"leaves", "LeavesFake", "leaves は、人が実装する op のにせもの。言われていない op は、本物を呼ぶ。"})
		param := human("leaves")
		humans = append(humans, param+": std::rc::Rc<dyn "+iface+">")
		args = append(args, "std::rc::Rc::new(WithLeavesFake {\n            fake: f.leaves.clone(),\n            real: "+param+",\n        })")
	}
	for _, u := range e.units {
		typ, iface := u.typeName+"Fake", home+"::"+u.typeName
		var methods []fakeMethod
		for _, m := range e.unitMethods(u) {
			methods = append(methods, fakeMethod{sig: m.sig, name: m.name, args: m.args, types: m.types, returns: m.returns})
		}
		blocks = append(blocks, fakeStruct(doc(typ+" は、"+u.kind()+" "+u.owner()+" の単位（"+iface+"）のにせもの。メソッドごとに、フィールド一つ。\n言われていないメソッドは、値を返すものは panic し、返さないものは、何もせずに Ok を返す。", ""),
			typ, iface, typ, "", methods)...)
		fields = append(fields, field{u.param, typ, u.param + " は、" + u.kind() + " " + u.owner() + " の単位のにせもの。"})
		args = append(args, "f."+u.param+".clone()")
	}
	if len(e.units) > 0 {
		kinds = append(kinds, "状態の単位")
	}
	for _, pr := range e.predicates {
		cl := pr.classify
		enum := e.typePath(cl.Name, cl.Name)
		typ, iface := e.typeName(cl.Name)+"CasesFake", e.casesPath(cl, cl.Name)
		var b strings.Builder
		b.WriteString(doc(typ+" は、分類 "+cl.Name+" の述語（"+iface+"）のにせもの。メソッド is で、判定のケースを決める。\n言われていなければ、本物の述語（new_ops に渡したもの）を呼ぶ。", ""))
		b.WriteString("#[derive(Default)]\npub struct " + typ + " {\n    kind: std::cell::Cell<Option<" + enum + ">>,\n}\n")
		blocks = append(blocks, b.String(),
			"impl "+typ+" {\n    /// is は、これからの判定が、値によらず、ケース k になるようにする。\n    pub fn is(&self, k: "+enum+") {\n        self.kind.set(Some(k));\n    }\n}\n",
			withStruct(typ, iface))
		subject := e.rustType(cl.SubjectType(), cl.Name)
		var impls []string
		for _, cs := range cl.Cases {
			if cs.Name == absentCase(cl) {
				continue
			}
			m := rustlang.Ident(cs.Name)
			impls = append(impls, "    fn "+m+"(&self, v: &"+subject+") -> "+result("bool")+" {\n        match self.fake.kind.get() {\n"+
				"            Some(k) => Ok(k == "+enum+"::"+rustlang.TypeForm(cs.Name)+"),\n            None => self.real."+m+"(v),\n        }\n    }\n")
		}
		blocks = append(blocks, "impl "+iface+" for "+withName(typ)+" {\n"+strings.Join(impls, "\n")+"}\n")
		fields = append(fields, field{pr.param, typ, pr.param + " は、分類 " + cl.Name + " の述語のにせもの。言われていなければ、本物の述語を呼ぶ。"})
		param := human(pr.param)
		humans = append(humans, param+": std::rc::Rc<dyn "+iface+">")
		args = append(args, "std::rc::Rc::new("+withName(typ)+" {\n            fake: f."+pr.param+".clone(),\n            real: "+param+",\n        })")
	}
	for _, d := range e.deps {
		typ, iface := d.typeName+"Fake", home+"::"+d.typeName
		blocks = append(blocks, fakeStruct(doc(typ+" は、名前空間 "+d.namespace+" の op（"+iface+"）のにせもの。メソッドごとに、フィールド一つ。\n言われていないメソッドは、値を返すものは panic し、返さないものは、何もせずに Ok を返す。", ""),
			typ, iface, typ, "", e.opFakeMethods(d.ops, false))...)
		fields = append(fields, field{d.param, typ, d.param + " は、名前空間 " + d.namespace + " の op のにせもの。"})
		args = append(args, "f."+d.param+".clone()")
	}
	if len(e.deps) > 0 {
		kinds = append(kinds, "別の名前空間の op")
	}
	if e.seamsParam != "" {
		iface := home + "::Seams"
		var methods []fakeMethod
		for _, o := range e.ops {
			for _, sm := range e.seamsOf(o) {
				sig, body := e.seamSignature(o, sm)
				m := fakeMethod{sig: sig, name: sm.method, returns: e.opReturn(o)}
				for _, p := range o.Params {
					m.args = append(m.args, rustlang.Ident(p.Name))
					m.types = append(m.types, e.rustType(p.Type, o.Name))
				}
				m.real = body + "(" + strings.Join(m.args, ", ") + ")"
				methods = append(methods, m)
			}
		}
		blocks = append(blocks, fakeStruct(doc("SeamsFake は、継ぎ目（"+iface+"）のにせもの。継ぎ目ごとに、フィールド一つ。\n言われていない継ぎ目は、op の中身（body）を、そのまま呼ぶ。", ""),
			"SeamsFake", iface, "SeamsFake", "", methods)...)
		fields = append(fields, field{e.seamsParam, "SeamsFake", e.seamsParam + " は、継ぎ目のにせもの。言われていない継ぎ目は、op の中身を、そのまま呼ぶ。"})
		args = append(args, "f."+e.seamsParam+".clone()")
		kinds = append(kinds, "継ぎ目")
	}

	var b strings.Builder
	b.WriteString(doc("Fakes は、名前空間 "+e.view.Viewer+" の、テストの中の組み立て（new_ops）に使う、にせもの。フィールドは、Impl::new の引数の順。Default で作る。", ""))
	b.WriteString("#[derive(Default)]\npub struct Fakes {\n")
	for _, f := range fields {
		b.WriteString(doc(f.comment, "    ") + "    pub " + f.name + ": std::rc::Rc<" + f.typ + ">,\n")
	}
	b.WriteString("}\n")
	blocks = append(blocks, b.String())

	text := "new_ops は、にせもの f の上に、名前空間 " + e.view.Viewer + " の Impl を組み立てる: 配線は、本物。"
	if len(kinds) > 0 {
		text += joinJa(kinds) + "は、にせもの。"
	}
	if len(humans) > 0 {
		names := make([]string, len(humans))
		for i, h := range humans {
			names[i], _, _ = strings.Cut(h, ":")
		}
		text += "\n人が書いたもの（" + joinJa(names) + "）は、引数で受け取り、にせものが包む。"
	}
	b.Reset()
	b.WriteString(doc(text, ""))
	b.WriteString("pub fn new_ops(\n    f: &Fakes,\n")
	for _, h := range humans {
		b.WriteString("    " + h + ",\n")
	}
	b.WriteString(") -> " + home + "::Impl {\n    " + home + "::Impl::new(\n")
	for _, a := range args {
		b.WriteString("        " + a + ",\n")
	}
	b.WriteString("    )\n}\n")
	blocks = append(blocks, b.String())
	return strings.Join(blocks, "\n")
}
