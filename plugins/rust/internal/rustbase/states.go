package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは states.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「状態の単位」）: 基底の状態と、述語で決まる状態の分類
// ごとに、trait `<状態>State`（宣言順）。基底の状態の単位のメソッドは、形で決まる問い合わせ、形で決まる命令（配線が直に呼ぶものだけ）、read（宣言順）、効果（宣言順）。状態の分類の
// 単位のメソッドは、ケースごとの述語（宣言順）、効果（宣言順）。メソッドの間は、空けない（同 Requirement.RUST_REQ2 の「整形」）。
// 入口の確かめを持つ単位は、trait のすぐ後ろに、包む型（genChecked）。

const resultOf = "Result<%s, hozo_runtime::Error>"

// result は、op の形の戻り値（Requirement.RUST_REQ6）: いつも `Result<T, hozo_runtime::Error>`。
func result(t string) string { return strings.Replace(resultOf, "%s", t, 1) }

// params は、op の形の引数（Requirement.RUST_REQ6）: `&self` と、ps の並びのまま `<名前>: &<型>`。
func (e *emitter) params(ps []ir.OpParam, at string) string {
	parts := []string{"&self"}
	for _, p := range ps {
		parts = append(parts, rustlang.Ident(p.Name)+": &"+e.rustType(p.Type, at))
	}
	return strings.Join(parts, ", ")
}

// unitMethodComment は、状態の単位の read と効果のメソッドのコメントのテキスト（Requirement.RUST_REQ14 の「状態の単位」）:
// 「<head>: <説明>」。説明がなければ「<head>。」。
func unitMethodComment(head string, d *ir.Doc) string {
	if b := body(d); b != "" {
		return head + ": " + b
	}
	return head + "。"
}

// effectComment は、効果のメソッドのコメントのテキスト: 「<メソッド名> は命令（効果 <効果の FQN>、effects <宛先>）: <説明>」。効果が
// throws を持てば、effects の前に「throws <例外の FQN を「, 」で>、」。絞り込んだ型の引数を持てば、その前に「絞り込んだ引数の表示」と「、」。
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

// effectTarget は、コメントの中の、効果 x の宛先の書き方（Requirement.RUST_REQ14 の「状態の単位」の「効果」）: 組み込みの効果なら
// `<状態の FQN>.<post / put / delete>`、行の遷移を持つなら、その後ろに、空白一つと「行の遷移の表示」。遷移なら `<宛先の FQN> as <前> -> <後>`。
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

// rowDisplay は「行の遷移の表示」: to があれば `as <分類の FQN>.<ケース名>`、なければ `as else`。
func rowDisplay(r *ir.RowTransition) string {
	if r.To == nil {
		return "as else"
	}
	return "as " + ir.Val(r.Classify) + "." + *r.To
}

// caseSet は、遷移の、ケースの集合の書き方: `any` か、ケース名を「, 」でつないだもの。
func caseSet(s ir.CaseSet) string {
	if l, listed := s.(ir.ListedCases); listed {
		return strings.Join(l.Cases, ", ")
	}
	return "any"
}

// unitMethod は、状態の単位の trait のメソッド一つ。
type unitMethod struct {
	comment string // コメントのテキスト
	sig     string // `fn` から戻り値まで
	name    string
	args    []string   // 引数の名前（&self を除く）
	types   []string   // 引数の型（& を除く。args の順）
	returns string     // op の形の Result の中身
	effect  *ir.Effect // 効果のメソッドなら、その効果
}

// unitMethods は、単位 u の trait のメソッド（trait の順）: 基底の状態の単位は、形で決まる問い合わせ、形で決まる命令（単位の対象の配線が、
// 直に呼んでいる操作だけ。post、put、delete の順）、read（宣言順）、効果（宣言順）。
// 状態の分類の単位は、ケースごとの述語（宣言順）、効果（宣言順）。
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

// genStates は states.rs の本体。状態の単位がなければ ""。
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

// genChecked は、入口の確かめを持つ単位 u を包む型 `Checked<状態>State` と、その impl（Requirement.RUST_REQ7 の「効果の入口の確かめ」）。
// impl は、単位のメソッドを、trait の順に、すべて持つ: 確かめる引数を持つ効果は、引数ごとに、判定の関数を呼び、言ったケースでなければ
// hozo_runtime::CaseError を返す。ほかは、包んだ単位を、そのまま呼ぶ。コメントは、型にだけ書く。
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

// caseCheck は、効果 x の、確かめる引数 p（型 ct、分類 cl）の、入口の確かめの match。
func (e *emitter) caseCheck(u *unit, x *ir.Effect, p ir.OpParam, ct ir.CaseType, cl *ir.Classify) string {
	fn, enum := "super::"+rustlang.ClassifyFunc(cl.Name), e.typeName(cl.Name)
	if m := e.declNS[cl.Name]; m != e.view.Viewer {
		// 別の名前空間の分類は、判定の関数と enum を、完全なパスで書く
		fn, enum = e.declHome(cl.Name, x.Name)+"::"+rustlang.ClassifyFunc(cl.Name), e.typePath(cl.Name, x.Name)
	}
	field := ""
	for _, c := range u.checks {
		if c.predicate.classify.Name == cl.Name {
			field = c.field
		}
	}
	// 判定の関数に渡す値は、引数そのもの。分類の対象の型が optional(T) で、引数の型が &T なら、&Some(<<T>>::clone(<引数>))（決定 RUST_ADR21）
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
	// 引数の型が、分類のすべてのケースを言っていれば、got のアームは、書かない（Rust が、届かないと知らせる）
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
