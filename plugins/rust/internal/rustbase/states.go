package rustbase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは states.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「状態の単位」）: 基底の状態ごとに、trait `<状態>State`。
// メソッドは、形で決まる問い合わせ、read（宣言順）、効果（宣言順）。メソッドの間は、空けない（同 Requirement.RUST_REQ2 の「整形」）。
// 形で決まる命令、述語で決まる状態の分類の単位、効果の入口の確かめは、まだ実装していない（checkUnimplemented が断る）。

const resultOf = "Result<%s, hozo_runtime::Error>"

// result は、op の形の戻り値（Requirement.RUST_REQ6）: いつも `Result<T, hozo_runtime::Error>`。
func result(t string) string { return strings.Replace(resultOf, "%s", t, 1) }

// params は、op の形の引数（Requirement.RUST_REQ6）: `&self` と、ps の並びのまま `<名前>: &<型>`。
func (e *emitter) params(ps []ir.OpParam, at string) string {
	parts := []string{"&self"}
	for _, p := range ps {
		parts = append(parts, ident(p.Name)+": &"+e.rustType(p.Type, at))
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
func effectComment(x *ir.Effect, target ir.BuiltinTarget) string {
	narrowed := ""
	if n := narrowedParams(x); n != "" {
		narrowed = n + "、"
	}
	throws := ""
	if len(x.Throws) > 0 {
		throws = "throws " + strings.Join(x.Throws, ", ") + "、"
	}
	return unitMethodComment(ident(short(x.Name))+" は命令（効果 "+x.Name+"、"+narrowed+throws+"effects "+target.State+"."+ir.Text(target.Operation)+"）", x.Description)
}

// genStates は states.rs の本体。状態の単位がなければ ""。
func (e *emitter) genStates() string {
	var blocks []string
	for _, u := range e.units {
		st := u.state
		var b strings.Builder
		b.WriteString(doc(u.typeName+" は状態 "+st.Name+"（"+ir.Text(st.Shape)+"<"+typeDisplay(st.Element)+">）の単位。実装は Impl::new の引数 "+u.param+" に渡す。", ""))
		b.WriteString("pub trait " + u.typeName + " {\n")
		get := e.rustType(st.Type, st.Name)
		switch st.Shape {
		case ir.StateList:
			b.WriteString("    /// is_empty は問い合わせ（形 list で決まる）: " + st.Name + " に要素が一つもなければ true。\n    fn is_empty(&self) -> " + result("bool") + ";\n")
			b.WriteString("    /// get は問い合わせ（形 list で決まる）: " + st.Name + " の値。すべての要素を、足した順に。\n    fn get(&self) -> " + result(get) + ";\n")
		case ir.StateNullable:
			b.WriteString("    /// is_empty は問い合わせ（形 nullable で決まる）: " + st.Name + " に値がなければ true。\n    fn is_empty(&self) -> " + result("bool") + ";\n")
			b.WriteString("    /// get は問い合わせ（形 nullable で決まる）: " + st.Name + " の値。なければ None。\n    fn get(&self) -> " + result(get) + ";\n")
		default:
			b.WriteString("    /// get は問い合わせ（形 single で決まる）: " + st.Name + " の値。\n    fn get(&self) -> " + result(get) + ";\n")
		}
		for _, r := range u.reads {
			name := ident(short(r.Name))
			b.WriteString(doc(unitMethodComment(name+" は問い合わせ（read "+r.Name+"）", r.Description), "    "))
			b.WriteString("    fn " + name + "(" + e.params(r.Params, r.Name) + ") -> " + result(e.rustType(r.Returns, r.Name)) + ";\n")
		}
		for _, x := range u.effects {
			name := ident(short(x.Name))
			b.WriteString(doc(effectComment(x, x.Target.(ir.BuiltinTarget)), "    "))
			b.WriteString("    fn " + name + "(" + e.params(x.Params, x.Name) + ") -> " + result("()") + ";\n")
		}
		b.WriteString("}\n")
		blocks = append(blocks, b.String())
	}
	return strings.Join(blocks, "\n")
}
