package rustbase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは ops.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「Ops」「Impl」）: Ops、構造体 Impl、impl Impl（new）、
// impl Ops for Impl。N の op が一つもなければ作らない。Leaves、<M>Ops、Seams と、配線でない Impl のメソッド（葉を呼ぶメソッド、
// never を返す op、継ぎ目の外側）は、まだ実装していない（checkUnimplemented が断る）。

// opReturn は、op o の、op の形の戻り値の T（Requirement.RUST_REQ6）: returns が型なら、その型。ない（void）なら `()`。
func (e *emitter) opReturn(o *ir.Op) string {
	if o.Returns == nil {
		return "()"
	}
	return e.rustType(o.Returns, o.Name)
}

// opSignature は、op o のメソッドの、`fn` から戻り値まで（Requirement.RUST_REQ6）。
func (e *emitter) opSignature(o *ir.Op) string {
	return "fn " + ident(short(o.Name)) + "(" + e.params(o.Params, o.Name) + ") -> " + result(e.opReturn(o))
}

// genOps は ops.rs の本体。N の op がなければ ""。
func (e *emitter) genOps() string {
	if len(e.ops) == 0 {
		return ""
	}
	var exported []*ir.Op
	for _, o := range e.ops {
		if o.Exported {
			exported = append(exported, o)
		}
	}
	block := func(head string, items []string) string {
		if len(items) == 0 {
			return head + " {}\n"
		}
		return head + " {\n" + strings.Join(items, "\n") + "}\n"
	}

	// Ops: export を付けた op だけ。宣言順。メソッドの間は一行空ける
	var methods []string
	for _, o := range exported {
		methods = append(methods, doc(opComment(o), "    ")+"    "+e.opSignature(o)+";\n")
	}
	ops := doc("Ops は、この名前空間の外から呼べる op: 仕様で export を付けた op。宣言順。Impl が実装する。", "") + block("pub trait Ops", methods)

	// Impl と new: 引数（= フィールド）は、状態の単位（宣言順）
	var fields, args, inits strings.Builder
	for _, u := range e.units {
		fields.WriteString("    pub(super) " + u.param + ": std::rc::Rc<dyn " + u.typeName + ">,\n")
		args.WriteString("        " + u.param + ": std::rc::Rc<dyn " + u.typeName + ">,\n")
		inits.WriteString("            " + u.param + ",\n")
	}
	impl := doc("Impl は、この名前空間の op の実装: 受け取った実装を持ち、op ごとに、メソッドを一つ持つ。Ops を実装する。", "")
	var constructor string
	if len(e.units) == 0 {
		impl += "pub struct Impl {}\n"
		constructor = "impl Impl {\n    /// new は Impl を組み立てる。\n    pub fn new() -> Impl {\n        Impl {}\n    }\n}\n"
	} else {
		impl += "pub struct Impl {\n" + fields.String() + "}\n"
		constructor = "impl Impl {\n    /// new は Impl を組み立てる。引数の並びは、状態の単位（宣言順）。\n    pub fn new(\n" + args.String() +
			"    ) -> Impl {\n        Impl {\n" + inits.String() + "        }\n    }\n}\n"
	}

	// impl Ops for Impl: Ops のメソッドごとに、Impl の、同じ名前のメソッドを呼ぶだけ
	var calls []string
	for _, o := range exported {
		names := []string{"self"}
		for _, p := range o.Params {
			names = append(names, ident(p.Name))
		}
		calls = append(calls, "    "+e.opSignature(o)+" {\n        Impl::"+ident(short(o.Name))+"("+strings.Join(names, ", ")+")\n    }\n")
	}
	return strings.Join([]string{ops, impl, constructor, block("impl Ops for Impl", calls)}, "\n")
}
