package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// states.rs（状態単位 trait `<状態>State` と入口検証ラッパー `Checked<状態>State`）の生成（RUST_REQ7）。

const resultOf = "Result<%s, hozo_runtime::Error>"

func result(t string) string { return strings.Replace(resultOf, "%s", t, 1) }

func (e *emitter) params(ps []ir.OpParam, at string) string {
	parts := []string{"&self"}
	for _, p := range ps {
		parts = append(parts, rustlang.Ident(p.Name)+": &"+e.rustType(p.Type, at))
	}
	return strings.Join(parts, ", ")
}

func unitMethodComment(head string, d *ir.Doc) string {
	if b := body(d); b != "" {
		return head + ": " + b
	}
	return head + "。"
}

func effectComment(x *ir.Effect) string {
	narrowed := ""
	if n := narrowedParams(x); n != "" {
		narrowed = n + "、"
	}
	throws := ""
	if len(x.Throws) > 0 {
		throws = "throws " + strings.Join(x.Throws, ", ") + "、"
	}
	return unitMethodComment(rustlang.Ident(short(x.Name))+" は命令（効果 "+x.Name+"、"+narrowed+throws+"effects "+effectTarget(x)+"）", x.Description)
}

func effectTarget(x *ir.Effect) string {
	switch t := x.Target.(type) {
	case ir.BuiltinTarget:
		out := t.State + "." + ir.Text(t.Operation)
		if x.Row != nil {
			out += " " + rowDisplay(x.Row)
		}
		return out
	case ir.TransitionTarget:
		return t.Of + " as " + caseSet(t.From) + " -> " + caseSet(t.To)
	}
	return ""
}

func rowDisplay(r *ir.RowTransition) string {
	if r.To == nil {
		return "as else"
	}
	return "as " + ir.Val(r.Classify) + "." + *r.To
}

func caseSet(s ir.CaseSet) string {
	if l, listed := s.(ir.ListedCases); listed {
		return strings.Join(l.Cases, ", ")
	}
	return "any"
}

type unitMethod struct {
	comment string // コメントのテキスト
	sig     string // `fn` から戻り値まで
	name    string
	args    []string   // 引数の名前（&self を除く）
	types   []string   // 引数の型（& を除く。args の順）
	returns string     // op の形の Result の中身
	effect  *ir.Effect // 効果のメソッドなら、その効果
}

// unitMethods は状態単位 trait のメソッド一覧（組み込み→read→effect、状態分類は述語→effect）を返す。
func (e *emitter) unitMethods(u *unit) []unitMethod {
	var out []unitMethod
	query := func(name, comment, returns string) {
		out = append(out, unitMethod{comment: comment, sig: "fn " + name + "(&self) -> " + result(returns), name: name, returns: returns})
	}
	argTypes := func(ps []ir.OpParam, at string) []string {
		types := make([]string, len(ps))
		for i, p := range ps {
			types[i] = e.rustType(p.Type, at)
		}
		return types
	}
	argNames := func(ps []ir.OpParam) []string {
		names := make([]string, len(ps))
		for i, p := range ps {
			names[i] = rustlang.Ident(p.Name)
		}
		return names
	}
	if c := u.classify; c != nil {
		for _, cs := range c.Cases {
			query(rustlang.Ident(cs.Name), rustlang.Ident(cs.Name)+" は問い合わせ: ケース "+cs.Name+" の述語。", "bool")
		}
	} else {
		st := u.state
		get := e.rustType(st.Type, st.Name)
		switch st.Shape {
		case ir.StateList:
			query("is_empty", "is_empty は問い合わせ（形 list で決まる）: "+st.Name+" に要素が一つもなければ true。", "bool")
			query("get", "get は問い合わせ（形 list で決まる）: "+st.Name+" の値。すべての要素を、足した順に。", get)
		case ir.StateNullable:
			query("is_empty", "is_empty は問い合わせ（形 nullable で決まる）: "+st.Name+" に値がなければ true。", "bool")
			query("get", "get は問い合わせ（形 nullable で決まる）: "+st.Name+" の値。なければ None。", get)
		default:
			query("get", "get は問い合わせ（形 single で決まる）: "+st.Name+" の値。", get)
		}
		for _, op := range []ir.Operation{ir.OpPost, ir.OpPut, ir.OpDelete} {
			name := ir.Text(op)
			if !e.direct[st.Name][name] {
				continue
			}
			ps := directParams(st, op)
			out = append(out, unitMethod{
				comment: name + " は命令（形 " + ir.Text(st.Shape) + " で決まる）: " + st.Name + " の組み込みの効果 " + name + "。",
				sig:     "fn " + name + "(" + e.params(ps, st.Name) + ") -> " + result("()"),
				name:    name, args: argNames(ps), types: argTypes(ps, st.Name), returns: "()",
			})
		}
		for _, r := range u.reads {
			name := rustlang.Ident(short(r.Name))
			returns := e.rustType(r.Returns, r.Name)
			out = append(out, unitMethod{
				comment: unitMethodComment(name+" は問い合わせ（read "+r.Name+"）", r.Description),
				sig:     "fn " + name + "(" + e.params(r.Params, r.Name) + ") -> " + result(returns),
				name:    name, args: argNames(r.Params), types: argTypes(r.Params, r.Name), returns: returns,
			})
		}
	}
	for _, x := range u.effects {
		name := rustlang.Ident(short(x.Name))
		out = append(out, unitMethod{
			comment: effectComment(x),
			sig:     "fn " + name + "(" + e.params(x.Params, x.Name) + ") -> " + result("()"),
			name:    name, args: argNames(x.Params), types: argTypes(x.Params, x.Name), returns: "()", effect: x,
		})
	}
	return out
}

func (e *emitter) genStates() string {
	var blocks []string
	for _, u := range e.units {
		var b strings.Builder
		if c := u.classify; c != nil {
			states, _ := c.SubjectStates()
			b.WriteString(doc(u.typeName+" は状態の分類 "+c.Name+"（"+joinJa(states)+" を対象にした classify）の単位。実装は Impl::new の引数 "+u.param+" に渡す。", ""))
		} else {
			st := u.state
			b.WriteString(doc(u.typeName+" は状態 "+st.Name+"（"+ir.Text(st.Shape)+"<"+typeDisplay(st.Element)+">）の単位。実装は Impl::new の引数 "+u.param+" に渡す。", ""))
		}
		b.WriteString("pub trait " + u.typeName + " {\n")
		methods := e.unitMethods(u)
		for _, m := range methods {
			b.WriteString(doc(m.comment, "    ") + "    " + m.sig + ";\n")
		}
		b.WriteString("}\n")
		blocks = append(blocks, b.String())
		if len(u.checks) > 0 {
			blocks = append(blocks, e.genChecked(u, methods)...)
		}
	}
	return strings.Join(blocks, "\n")
}

// genChecked は絞り込み引数を持つ効果の入口検証ラッパー `Checked<状態>State` を生成する（RUST_REQ7）。
func (e *emitter) genChecked(u *unit, methods []unitMethod) []string {
	name := rustlang.CheckedUnitName(u.owner())
	var def strings.Builder
	def.WriteString(doc(name+" は、"+u.kind()+" "+u.owner()+" の単位を包む: 絞り込んだ引数を持つ効果の入口で、引数が、言ったとおりのケースにあるかを確かめる。\n"+
		"Impl::new が、引数 "+u.param+" を、これで包む。ほかのメソッドは、包んだ単位を、そのまま呼ぶ。", ""))
	def.WriteString("pub(super) struct " + name + " {\n    pub(super) inner: std::rc::Rc<dyn " + u.typeName + ">,\n")
	for _, c := range u.checks {
		def.WriteString("    pub(super) " + c.field + ": std::rc::Rc<dyn " + e.casesPath(c.predicate.classify, u.owner()) + ">,\n")
	}
	def.WriteString("}\n")

	var members []string
	for _, m := range methods {
		var b strings.Builder
		b.WriteString("    " + m.sig + " {\n")
		if m.effect != nil {
			for _, p := range m.effect.Params {
				ct, cl := e.checkedParam(p)
				if cl == nil {
					continue
				}
				b.WriteString(e.caseCheck(u, m.effect, p, ct, cl))
			}
		}
		b.WriteString("        self.inner." + m.name + "(" + strings.Join(m.args, ", ") + ")\n    }\n")
		members = append(members, b.String())
	}
	return []string{def.String(), "impl " + u.typeName + " for " + name + " {\n" + strings.Join(members, "\n") + "}\n"}
}

func (e *emitter) caseCheck(u *unit, x *ir.Effect, p ir.OpParam, ct ir.CaseType, cl *ir.Classify) string {
	fn, enum := "super::"+rustlang.ClassifyFunc(cl.Name), e.typeName(cl.Name)
	if m := e.declNS[cl.Name]; m != e.view.Viewer {
		fn, enum = e.declHome(cl.Name, x.Name)+"::"+rustlang.ClassifyFunc(cl.Name), e.typePath(cl.Name, x.Name)
	}
	field := ""
	for _, c := range u.checks {
		if c.predicate.classify.Name == cl.Name {
			field = c.field
		}
	}
	value := rustlang.Ident(p.Name)
	if _, optional := cl.SubjectType().(ir.OptionalType); optional {
		if _, same := stripCase(p.Type).(ir.OptionalType); !same {
			value = "&Some(<" + e.rustType(p.Type, x.Name) + ">::clone(" + value + "))"
		}
	}
	said := map[string]bool{}
	patterns, want := make([]string, len(ct.Cases)), make([]string, len(ct.Cases))
	for i, k := range ct.Cases {
		said[k] = true
		patterns[i], want[i] = enum+"::"+rustlang.TypeForm(k), rustlang.RustString(k)
	}
	var b strings.Builder
	b.WriteString("        match " + fn + "(&*self." + field + ", " + value + ")? {\n            " + strings.Join(patterns, " | ") + " => {}\n")
	// 全ケースを網羅する引数型では到達不能アーム警告を避けるため got 枝を出さない
	if len(said) < len(cl.Cases) {
		b.WriteString("            got => {\n                return Err(hozo_runtime::CaseError {\n" +
			"                    effect: " + rustlang.RustString(x.Name) + ",\n" +
			"                    param: " + rustlang.RustString(p.Name) + ",\n" +
			"                    classify: " + rustlang.RustString(cl.Name) + ",\n" +
			"                    want: &[" + strings.Join(want, ", ") + "],\n" +
			"                    got: got.name(),\n                }\n                .into());\n            }\n")
	}
	b.WriteString("        }\n")
	return b.String()
}
