package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは ops.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「Ops」「Leaves」「Impl」と、Requirement.RUST_REQ10 の
// 「Seams」「外側」）: Ops、Leaves、Seams、構造体 Impl、impl Impl（new と、配線の本体でないメソッド: 葉を呼ぶメソッドと、never を返す op と、
// 継ぎ目を持つ op の外側。op の宣言順）、impl Ops for Impl。N の op が一つもなければ作らない。別の名前空間の口 <M>Ops は、Leaves と Seams の間。

// opReturn は、op o の、op の形の戻り値の T（Requirement.RUST_REQ6）: returns が型なら、その型。ない（void）なら `()`。never なら
// `std::convert::Infallible`。
func (e *emitter) opReturn(o *ir.Op) string {
	if o.Returns == nil {
		return "()"
	}
	if ir.IsNever(o.Returns) {
		return "std::convert::Infallible"
	}
	return e.rustType(o.Returns, o.Name)
}

// opSignature は、op o のメソッドの、`fn` から戻り値まで（Requirement.RUST_REQ6）。
func (e *emitter) opSignature(o *ir.Op) string {
	return "fn " + rustlang.Ident(short(o.Name)) + "(" + e.params(o.Params, o.Name) + ") -> " + result(e.opReturn(o))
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

	// Leaves: 葉と、単位の対象でない配線。宣言順。一つもなければ出さない。メソッドごとに、作ったままの中身を持つ（Requirement.RUST_REQ7 の
	// 「作ったままの中身」）
	blocks := []string{ops}
	leaves := e.leaves()
	if len(leaves) > 0 {
		methods = nil
		for _, o := range leaves {
			methods = append(methods, doc(opComment(o), "    ")+"    "+e.leafSignature(o, "")+unwrittenBody(o.Name))
		}
		blocks = append(blocks, doc("Leaves は、人が実装する op: 本体のない op。状態には、直に触れない。export の有無によらない。\n実装は Impl::new の引数 leaves に渡す。"+unwrittenNote, "")+
			unwrittenAllow+block("pub trait Leaves", methods))
		// calls の op の口（Leaves の並び）
		for _, o := range leaves {
			if e.hasCalls(o) {
				blocks = append(blocks, e.callsTraitBlock(o))
			}
		}
	}

	// <M>Ops: 単位の対象の配線が呼ぶ、別の名前空間 M ごとに一つ（名前空間の FQN の辞書順）。メソッドは、M の op のうち、単位の対象の
	// 配線が呼ぶものだけ（M の宣言順）
	for _, d := range e.deps {
		methods = nil
		for _, o := range d.ops {
			methods = append(methods, doc(e.depOpComment(o), "    ")+"    "+e.opSignature(o)+";\n")
		}
		blocks = append(blocks, doc(d.typeName+" は名前空間 "+d.namespace+" の op のうち、この名前空間の配線と calls の op が呼ぶもの。実装は Impl::new の引数 "+d.param+" に渡す。", "")+
			block("pub trait "+d.typeName, methods))
	}

	// Seams: 継ぎ目を持つ op と、それに付いた、単位の継ぎ目にあるデコレータの適用ごとに、メソッド一つ。op の宣言順、その中は、書かれた順
	if e.seamsParam != "" {
		methods = nil
		for _, o := range e.ops {
			for _, sm := range e.seamsOf(o) {
				sig, body := e.seamSignature(o, sm)
				methods = append(methods, doc(sm.method+" は op "+o.Name+" に付いた @"+sm.decorator+" の継ぎ目（"+sm.transpiler+"）。"+body+" が op の中身で、その前後に置くものを、実装が決める。", "    ")+
					"    "+sig+";\n")
			}
		}
		blocks = append(blocks, doc("Seams は、継ぎ目: 単位のトランスパイラが継ぎ目を宣言したデコレータの、op への適用ごとに、メソッド一つ。実装は Impl::new の引数 "+e.seamsParam+" に渡す。", "")+
			block("pub trait Seams", methods))
	}

	// Impl と new: 引数（= フィールド）は、leaves、状態の単位（宣言順）、分類の述語（FQN の辞書順）、別の名前空間（名前の辞書順）、seams
	var fields, args, inits strings.Builder
	var kinds []string
	param := func(name, typ, init string) {
		fields.WriteString("    pub(super) " + name + ": std::rc::Rc<dyn " + typ + ">,\n")
		args.WriteString("        " + name + ": std::rc::Rc<dyn " + typ + ">,\n")
		if init != "" {
			name += ": " + init
		}
		inits.WriteString("            " + name + ",\n")
	}
	if len(leaves) > 0 {
		param("leaves", "Leaves", "")
		kinds = append(kinds, "leaves")
	}
	for _, u := range e.units {
		// 入口の確かめを持つ単位は、包む型で包む（Requirement.RUST_REQ7 の「Impl」の「new の本体」）
		init := ""
		if len(u.checks) > 0 {
			init = "std::rc::Rc::new(" + rustlang.CheckedUnitName(u.owner()) + " { inner: " + u.param
			for _, c := range u.checks {
				init += ", " + c.field + ": std::rc::Rc::clone(&" + c.predicate.param + ")"
			}
			init += " })"
		}
		param(u.param, u.typeName, init)
	}
	if len(e.units) > 0 {
		kinds = append(kinds, "状態の単位（宣言順）")
	}
	for _, pr := range e.predicates {
		param(pr.param, e.casesPath(pr.classify, pr.classify.Name), "")
	}
	if len(e.predicates) > 0 {
		kinds = append(kinds, "分類の述語（FQN の辞書順）")
	}
	for _, d := range e.deps {
		param(d.param, d.typeName, "")
	}
	if len(e.deps) > 0 {
		kinds = append(kinds, "別の名前空間（名前の辞書順）")
	}
	if e.seamsParam != "" {
		param(e.seamsParam, "Seams", "")
		kinds = append(kinds, "seams")
	}
	impl := doc("Impl は、この名前空間の op の実装: 受け取った実装を持ち、op ごとに、メソッドを一つ持つ。Ops を実装する。", "")
	var members []string
	if len(kinds) == 0 {
		impl += "pub struct Impl {}\n"
		members = append(members, "    /// new は Impl を組み立てる。\n    pub fn new() -> Impl {\n        Impl {}\n    }\n")
	} else {
		impl += "pub struct Impl {\n" + fields.String() + "}\n"
		members = append(members, "    /// new は Impl を組み立てる。引数の並びは、"+joinJa(kinds)+"。\n    pub fn new(\n"+args.String()+
			"    ) -> Impl {\n        Impl {\n"+inits.String()+"        }\n    }\n")
	}
	// Impl のメソッドのうち、配線の本体でないもの（op の宣言順）: 葉を呼ぶメソッドと、never を返す op と、継ぎ目を持つ op の外側。
	// コメントは Requirement.RUST_REQ14 の「Impl のメソッド」
	for _, o := range e.ops {
		names := make([]string, len(o.Params))
		for i, p := range o.Params {
			names[i] = rustlang.Ident(p.Name)
		}
		args := strings.Join(names, ", ")
		vis := "pub"
		if !o.Exported {
			vis = "pub(crate)"
		}
		place, seams := e.place(o), e.seamsOf(o)
		if len(seams) > 0 {
			// 外側: 継ぎ目に、中身を呼ぶクロージャを渡す。Op.decorators の最後（op に最も近い）のものが、最も内側
			target := "self." + bodyMethod(o)
			if place == placeLeaf {
				target = "self.leaves." + rustlang.Ident(short(o.Name))
			}
			call := target + "(" + args + ")"
			if place == placeLeaf && e.hasCalls(o) {
				call = target + "(" + joinArgs("self", args) + ")"
			}
			decorators := make([]string, len(seams))
			for i := len(seams) - 1; i >= 0; i-- {
				decorators[i] = "@" + seams[i].decorator
				first := args
				if first != "" {
					first += ", "
				}
				call = "self." + e.seamsParam + "." + seams[i].method + "(" + first + "&|" + args + "| " + call + ")"
			}
			text := rustlang.Ident(short(o.Name)) + " は、継ぎ目（" + joinJa(decorators) + "）を通して、中身（" + target + "）を呼ぶ。"
			if !o.Exported {
				text = opComment(o) + "\n\n" + text
			}
			members = append(members, doc(text, "    ")+"    "+vis+" "+e.opSignature(o)+" {\n        "+call+"\n    }\n")
			if place == placeNever {
				// never を返す op の中身は、外側のすぐ後ろ
				x := e.neverException(o)
				members = append(members, doc(bodyMethod(o)+" は op "+o.Name+" の中身（"+e.neverExceptionFQN(o)+" を投げる）。外側の "+rustlang.Ident(short(o.Name))+" が、継ぎ目を通して呼ぶ。", "    ")+
					"    pub(super) "+e.bodySignature(o)+" {\n        Err("+x+" {}.into())\n    }\n")
			}
			continue
		}
		var inner string
		switch place {
		case placeLeaf:
			inner = "self.leaves." + rustlang.Ident(short(o.Name)) + "(" + args + ")"
			if e.hasCalls(o) {
				// Impl が、口 <Op>Calls を満たす（Requirement.RUST_REQ7 の「calls の op」）
				inner = "self.leaves." + rustlang.Ident(short(o.Name)) + "(" + joinArgs("self", args) + ")"
			}
		case placeNever:
			inner = "Err(" + e.neverException(o) + " {}.into())"
		default:
			continue
		}
		text := ""
		if !o.Exported {
			text = doc(opComment(o), "    ")
		}
		members = append(members, text+"    "+vis+" "+e.opSignature(o)+" {\n        "+inner+"\n    }\n")
	}
	blocks = append(blocks, impl, "impl Impl {\n"+strings.Join(members, "\n")+"}\n")

	// impl Ops for Impl: Ops のメソッドごとに、Impl の、同じ名前のメソッドを呼ぶだけ
	var calls []string
	for _, o := range exported {
		names := []string{"self"}
		for _, p := range o.Params {
			names = append(names, rustlang.Ident(p.Name))
		}
		calls = append(calls, "    "+e.opSignature(o)+" {\n        Impl::"+rustlang.Ident(short(o.Name))+"("+strings.Join(names, ", ")+")\n    }\n")
	}
	blocks = append(blocks, block("impl Ops for Impl", calls))
	// impl <Op>Calls for Impl（<Op>Calls の並び）
	for _, o := range leaves {
		if e.hasCalls(o) {
			blocks = append(blocks, e.callsImplBlock(o))
		}
	}
	return strings.Join(blocks, "\n")
}

// joinArgs は、引数の並び rest の前に first を足す。
func joinArgs(first, rest string) string {
	if rest == "" {
		return first
	}
	return first + ", " + rest
}

// leafSignature は、Leaves のメソッドの、`fn` から戻り値まで: calls の op は、`&self` の後ろに、口 `calls: &dyn <Op>Calls` を取る
// （Requirement.RUST_REQ7 の「calls の op」）。qual は、口の trait の前に付ける道（ops.rs なら ""、テストのモジュールなら `crate::app::`）。
func (e *emitter) leafSignature(o *ir.Op, qual string) string {
	if !e.hasCalls(o) {
		return e.opSignature(o)
	}
	params := strings.Replace(e.params(o.Params, o.Name), "&self", "&self, calls: &dyn "+qual+callsTrait(o.Name), 1)
	return "fn " + rustlang.Ident(short(o.Name)) + "(" + params + ") -> " + result(e.opReturn(o))
}

// callsEntry は、口 <Op>Calls のメソッド一つ: 名前、`fn` から戻り値まで、呼ぶ先の種類と FQN、Impl の中身の式。
type callsEntry struct {
	name, sig, kind, call string
}

// callsEntries は、calls の op o の口のメソッド（Op.calls の順）。中身は、配線の本体の呼び出しと同じ式で、受け取った引数を、そのまま渡す。
func (e *emitter) callsEntries(o *ir.Op) []callsEntry {
	var out []callsEntry
	pass := func(ps []ir.OpParam) string {
		names := make([]string, len(ps))
		for i, p := range ps {
			names[i] = rustlang.Ident(p.Name)
		}
		return strings.Join(names, ", ")
	}
	for _, c := range o.Calls {
		switch x := c.(type) {
		case ir.OpCallee:
			op, ok := ir.As[ir.Op](e.lookup(x.Op))
			if !ok {
				break
			}
			name := rustlang.Ident(short(op.Name))
			recv := "self."
			if m := e.declNS[op.Name]; m != e.view.Viewer {
				if d := e.depOf[m]; d != nil {
					recv = "self." + d.param + "."
				}
			}
			out = append(out, callsEntry{name: name, sig: e.opSignature(op), kind: "op " + op.Name, call: recv + name + "(" + pass(op.Params) + ")"})
			continue
		case ir.ReadCallee:
			r, ok := ir.As[ir.Read](e.lookup(x.Read))
			u := e.unitOf[x.Read]
			if !ok || u == nil {
				break
			}
			name := rustlang.Ident(short(r.Name))
			sig := "fn " + name + "(" + e.params(r.Params, r.Name) + ") -> " + result(e.rustType(r.Returns, r.Name))
			out = append(out, callsEntry{name: name, sig: sig, kind: "read " + r.Name, call: "self." + u.param + "." + name + "(" + pass(r.Params) + ")"})
			continue
		case ir.EffectCallee:
			switch fx := x.Effect.(type) {
			case ir.NamedEffect:
				ef, ok := ir.As[ir.Effect](e.lookup(fx.Effect))
				u := e.unitOf[fx.Effect]
				if !ok || u == nil {
					break
				}
				name := rustlang.Ident(short(ef.Name))
				sig := "fn " + name + "(" + e.params(ef.Params, ef.Name) + ") -> " + result("()")
				out = append(out, callsEntry{name: name, sig: sig, kind: "効果 " + ef.Name, call: "self." + u.param + "." + name + "(" + pass(ef.Params) + ")"})
				continue
			case ir.DirectEffect:
				u := e.stateUnit(fx.State)
				if u == nil {
					break
				}
				operation := ir.Text(fx.Operation)
				name := rustlang.Ident(short(fx.State)) + "_" + operation
				ps := directParams(u.state, fx.Operation)
				sig := "fn " + name + "(" + e.params(ps, fx.State) + ") -> " + result("()")
				out = append(out, callsEntry{name: name, sig: sig, kind: "組み込みの効果 " + fx.State + "." + operation, call: "self." + u.param + "." + operation + "(" + pass(ps) + ")"})
				continue
			}
		}
		e.errorf(codeInternal, o.Name, "op %s の calls の相手 %v が Program にないか、その状態の単位が名前空間 %s にない（検査を通った IR には来ないはずの形）", o.Name, c, e.view.Viewer)
	}
	return out
}

// callsTraitBlock は、calls の op o の口 trait `<Op>Calls`。
func (e *emitter) callsTraitBlock(o *ir.Op) string {
	trait := callsTrait(o.Name)
	var b strings.Builder
	b.WriteString(doc(trait+" は、op "+o.Name+" の calls に書いた相手。Leaves::"+rustlang.Ident(short(o.Name))+" の中身が呼べるのは、これだけ。Impl が実装する。", ""))
	b.WriteString("pub trait " + trait + " {\n")
	for _, x := range e.callsEntries(o) {
		sep := ""
		if strings.HasPrefix(x.kind, "op ") || strings.HasPrefix(x.kind, "read ") {
			sep = " "
		}
		b.WriteString("    /// " + x.name + " は" + sep + x.kind + " を呼ぶ。\n    " + x.sig + ";\n")
	}
	b.WriteString("}\n")
	return b.String()
}

// callsImplBlock は、`impl <Op>Calls for Impl`: メソッドごとに、呼ぶ先を、配線と同じに呼ぶ。
func (e *emitter) callsImplBlock(o *ir.Op) string {
	var methods []string
	for _, x := range e.callsEntries(o) {
		methods = append(methods, "    "+x.sig+" {\n        "+x.call+"\n    }\n")
	}
	return "impl " + callsTrait(o.Name) + " for Impl {\n" + strings.Join(methods, "\n") + "}\n"
}

// seamSignature は、op o の継ぎ目 sm の、Seams のメソッドの `fn` から戻り値まで（Requirement.RUST_REQ10 の「Seams」）と、op の中身を
// 受ける引数の名前（body。op の引数と当たれば、末尾に _）。
func (e *emitter) seamSignature(o *ir.Op, sm seam) (sig, body string) {
	taken := map[string]bool{}
	types := make([]string, len(o.Params))
	for i, p := range o.Params {
		taken[rustlang.Ident(p.Name)] = true
		types[i] = "&" + e.rustType(p.Type, o.Name)
	}
	body = "body"
	for taken[body] {
		body += "_"
	}
	returns := result(e.opReturn(o))
	return "fn " + sm.method + "(" + e.params(o.Params, o.Name) + ", " + body + ": &dyn Fn(" + strings.Join(types, ", ") + ") -> " + returns + ") -> " + returns, body
}

// bodySignature は、継ぎ目を持つ op o の、中身のメソッド `<op>_body` の、`fn` から戻り値まで（形は、op の形のまま）。
func (e *emitter) bodySignature(o *ir.Op) string {
	return "fn " + bodyMethod(o) + "(" + e.params(o.Params, o.Name) + ") -> " + result(e.opReturn(o))
}

// neverExceptionFQN は、never を返す op o が投げる例外の FQN。
func (e *emitter) neverExceptionFQN(o *ir.Op) string {
	for _, c := range o.Throws {
		if len(c.Exceptions) > 0 {
			return c.Exceptions[0]
		}
	}
	return ""
}

// neverException は、never を返す op o が投げる例外の型（throws の例外は、ちょうど一つで、引数を持たない。THROWS_REQ1）。
func (e *emitter) neverException(o *ir.Op) string {
	for _, c := range o.Throws {
		if len(c.Exceptions) > 0 {
			return e.typePath(c.Exceptions[0], o.Name)
		}
	}
	e.errorf(codeInternal, o.Name, "never を返す op %s の throws に例外がない（検査を通った IR には来ないはずの形）", o.Name)
	return "()"
}

// depOpComment は、<M>Ops の、op o のメソッドのコメントのテキスト（Requirement.RUST_REQ14 の「<M>Ops のメソッド」）: 「op のコメント」の
// 一行目を「<メソッド名> は op <FQN>: <説明>」（説明がなければ「<メソッド名> は op <FQN>。」）に替えたもの。Throws / Reads / Effects は、
// 見る側から見た View.ops[<FQN>] の値。
func (e *emitter) depOpComment(o *ir.Op) string {
	viewed := *o
	if sig := e.view.Signature(o.Name); sig != nil {
		viewed.Signature = ir.Signature{Exceptions: sig.Exceptions, Effects: sig.Effects, Reads: sig.Reads}
	}
	first := unitMethodComment(rustlang.Ident(short(o.Name))+" は op "+o.Name, o.Description)
	rest := opComment(&viewed)
	if i := strings.Index(rest, "\n\n"); i >= 0 {
		return first + rest[i:]
	}
	return first
}

// 作ったままの中身（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「作ったままの中身」。決定 RUST_ADR83）: 人だけが実装する trait
// （Leaves と、分類の述語の <C>Cases）のメソッドの既定の中身と、trait の文書のコメントの一文と、trait の前の属性。
const (
	unwrittenNote  = "書いていないメソッドは、作ったままの中身（呼ぶと、まだ中身がないことを返す）。"
	unwrittenAllow = "#[allow(unused_variables)]\n"
)

// unwrittenBody は、メソッドの宣言の後ろに続ける、作ったままの中身。fqn は、葉の op の FQN か、<分類の FQN>.<ケース>。
func unwrittenBody(fqn string) string {
	return " {\n        Err(hozo_runtime::Error::unwritten(" + rustlang.RustString(fqn) + "))\n    }\n"
}
