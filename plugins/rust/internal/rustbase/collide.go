package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは plugins/rust/spec/rust.hozo の Requirement.RUST_REQ16（生成する名前は、当たらない）。基底は、名前を付け替えない:
// 当たる仕様を、断る。
//
// **数える名前の一覧**（持ち主は、ここ。決定 RUST_ADR18）: 数えるのは、実装が、いま出す名前だけ。
//
//   - N のモジュールの直下の、型の名前: model、scalar、union、exception の型。model（インデックスの model を除く）の下書き `<型>Draft`。状態の単位 `<状態>State`（基底の状態と、述語で決まる状態の
//     分類）と、入口の確かめを持つ単位を包む型 `Checked<状態>State`。述語で決まる分類の enum `<C>` と、値の分類と op の分類の、述語の trait `<C>Cases`。ops.rs を作る名前空間（N の op が
//     一つでもある）でだけ、`Ops` と `Impl`。Leaves に置く op があるときだけ、`Leaves`。継ぎ目を持つ op があるときだけ、`Seams`。単位の対象の配線が呼ぶ、別の名前空間の口 `<M>Ops`。Rust が初めから見せている名前（rustlang.PreludeNames）と、予約語 `Self`
//   - N のモジュールの直下の、値の名前: 効果の定数、述語で決まる分類の、判定の関数 `classify_<c>`。値の名前どうしが当たる仕様は、ここに届かない
//     （Requirement.RUST_REQ16 の、Rule.RES_REQ11 の段落）
//   - 一つの構造体のフィールド（model のフィールドのうち、リテラルの型でないもの、例外の引数）。フィールドどうしが当たる仕様は、ここに
//     届かない（Requirement.RUST_REQ16 の、Rule.RES_REQ12 の段落）
//   - 一つの enum のヴァリアント（union のアーム、述語で決まる分類のケース）と、予約語 `Self`。ヴァリアントどうしが当たる仕様は、ここに
//     届かない（Requirement.RUST_REQ16 の、Rule.RES_REQ12 の段落）
//   - 一つの状態の単位のメソッド: その単位に出す、形で決まる問い合わせ（`is_empty`、`get`）と、形で決まる命令（`post`、`put`、`delete` の
//     うち、単位の対象の配線が、直に呼んでいるもの）と、read と、効果。状態の分類の単位では、ケースの述語と、効果
//   - 一つの述語の trait `<C>Cases` のメソッド（ない側のケースを除く、ケースの述語）。ケースの述語どうしが当たる仕様は、ここに届かない
//     （Requirement.RUST_REQ16 の、Rule.RES_REQ12 の段落）
//   - `Ops` のメソッド（export の op）。`Leaves` のメソッド。一つの `<M>Ops` のメソッド。`Seams` のメソッド。`Impl` のメソッド（op と `new` と、継ぎ目を持つ op の、
//     基底が出す中身 `<op>_body`）
//   - 一つのメソッドの引数（op、read、効果）。引数どうしが当たる仕様は、ここに届かない（Requirement.RUST_REQ16 の、Rule.RES_REQ12 の段落）
//   - 単位の対象の配線のメソッドの、引数と、見えている val と、for の変数と、受けた例外の名前（checkLocals）。これらが当たる仕様は、ここに届かない
//     （Requirement.RUST_REQ16 の、Rule.RES_REQ12 の段落）
//   - テストのモジュール testkit の、型の名前どうしと、関数の名前どうし（作るファイルの名前だけ: 葉の `<Op>Cases`、`<Op>Case`、
//     `LeafCases`、`run_leaves`。分類の `<C>Examples`、`run_<c>`。継ぎ目の `<D>Cases`、`<D>Case`、`<Op>Call`、`SeamCases`、`run_seams`。
//     にせものの型と `With<…>`、`Fakes`、`new_ops`）。一つの trait のメソッドどうし（`<Op>Cases`、`<C>Examples`、`<D>Cases`、
//     `SeamCases`）（checkTestNames）。`<C>Examples` のメソッドどうしが当たる仕様は、ここに届かない（Requirement.RUST_REQ16 の、Rule.RES_REQ12 の段落）
//
// 配線の本体の、途中の値の名前（`v<n>`）と、状態を読んだ値の名前は、数えない: 基底が、当たらない名前を選ぶ（Requirement.RUST_REQ8 の
// 「名前」「状態の参照」）。

// nameSet は、一つの場所（モジュール、構造体、trait、メソッド）の名前と、それを生んだ宣言。
type nameSet struct {
	e     *emitter
	where string
	owner map[string]string // Rust の名前 → それを生んだもの（メッセージに書く。宣言か、基底の名前の説明）
	at    map[string]string // Rust の名前 → それを生んだ宣言の FQN（基底が決めた名前なら ""）
}

func (e *emitter) names(where string) *nameSet {
	return &nameSet{e: e, where: where, owner: map[string]string{}, at: map[string]string{}}
}

// add は、名前 name を足す。owner は、それを生んだもの、at は、診断の位置（宣言の FQN。基底が決めた名前なら ""）。当たれば RUST_REQ16 で、
// 位置は、後ろの宣言（後ろが宣言でなければ、前の宣言）。
func (s *nameSet) add(name, owner, at string) {
	if prev, taken := s.owner[name]; taken {
		if prev != owner {
			if at == "" {
				at = s.at[name]
			}
			s.e.errorf(codeCollision, at, "%sの名前 %s が当たる: %s と %s（直すのは仕様の名前）", s.where, name, prev, owner)
		}
		return
	}
	s.owner[name], s.at[name] = owner, at
}

// checkNames は RUST_REQ16。
func (e *emitter) checkNames() {
	defer e.checkTestNames() // テストのモジュールの名前は、ほかの名前の後ろに（ほかの名前の当たりから、続いて当たることが多い）
	// N のモジュールの直下の、型の名前どうし。Rust が初めから見せている名前と、予約語 Self
	types := e.names("モジュール " + e.modulePath() + " の型")
	for _, name := range rustlang.PreludeNames {
		types.add(name, "Rust が初めから見せている名前 "+name, "")
	}
	types.add("Self", "Rust の予約語 Self", "")
	if len(e.ops) > 0 {
		types.add("Ops", "基底の trait Ops", "")
		types.add("Impl", "基底の構造体 Impl", "")
	}
	if len(e.leaves()) > 0 {
		types.add("Leaves", "基底の trait Leaves", "")
	}
	for _, o := range e.leaves() {
		if e.hasCalls(o) {
			types.add(callsTrait(o.Name), "op "+o.Name+" の calls の口", o.Name)
		}
	}
	if e.seamsParam != "" {
		types.add("Seams", "基底の trait Seams", "")
	}
	for _, u := range e.units {
		types.add(u.typeName, u.kind()+" "+u.owner()+" の単位", u.owner())
		if len(u.checks) > 0 {
			types.add(rustlang.CheckedUnitName(u.owner()), u.kind()+" "+u.owner()+" の単位を包む型", u.owner())
		}
	}
	for _, d := range e.deps {
		types.add(d.typeName, "名前空間 "+d.namespace+" の口", "")
	}
	values := e.names("モジュール " + e.modulePath() + " の値")
	for _, c := range e.predicateClassifies() {
		types.add(e.typeName(c.Name), "classify "+c.Name, c.Name)
		values.add(rustlang.ClassifyFunc(c.Name), "classify "+c.Name+" の判定の関数", c.Name)
		variants := e.names("classify " + c.Name + " の enum のヴァリアント")
		variants.add("Self", "Rust の予約語 Self", "")
		for _, cs := range c.Cases {
			variants.add(rustlang.TypeForm(cs.Name), "ケース "+cs.Name, c.Name)
		}
		if _, ofStates := c.SubjectStates(); ofStates {
			continue // 述語は、状態の単位のメソッド（下）
		}
		types.add(e.typeName(c.Name)+"Cases", "classify "+c.Name+" の述語の trait", c.Name)
		predicates := e.names("trait " + e.typeName(c.Name) + "Cases のメソッド")
		for _, cs := range c.Cases {
			if cs.Name != absentCase(c) {
				predicates.add(rustlang.Ident(cs.Name), "ケース "+cs.Name, c.Name)
			}
		}
	}
	for _, d := range e.ns.Decls {
		if !e.typeDecl(d) {
			continue
		}
		name := ir.NameOf(d)
		if _, effect := d.(ir.Effect); effect {
			values.add(rustlang.EffectConst(name), "effect "+name, name)
			continue
		}
		types.add(e.typeName(name), ir.KindOf(d)+" "+name, name)
		if m, ok := d.(ir.Model); ok && m.Index == nil {
			types.add(rustlang.DraftName(e.typeName(name)), "model "+name+" の下書き", name)
		}
	}

	// 一つの構造体のフィールドどうし（例外の引数を含む）
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDecl(d) {
				continue
			}
			fields := e.names("model " + x.Name + " の構造体のフィールド")
			for _, f := range x.Fields {
				if !isLiteralType(f.Type) { // リテラルの型のフィールドは、構造体に、フィールドを持たない
					fields.add(rustlang.Ident(f.Name), "フィールド "+f.Name, x.Name)
				}
			}
		case ir.Union:
			if x.Variant != ir.UnionArms {
				continue
			}
			variants := e.names("union " + x.Name + " の enum のヴァリアント")
			variants.add("Self", "Rust の予約語 Self", "")
			for _, a := range x.Arms {
				variants.add(rustlang.TypeForm(a.Name), "アーム "+a.Name, x.Name)
			}
		case ir.Exception:
			fields := e.names("exception " + x.Name + " の構造体のフィールド")
			for _, p := range x.Params {
				fields.add(rustlang.Ident(p.Name), "引数 "+p.Name, x.Name)
			}
		}
	}

	// 一つの trait のメソッドどうしと、一つのメソッドの引数どうし
	for _, u := range e.units {
		methods := e.names("trait " + u.typeName + " のメソッド")
		if c := u.classify; c != nil {
			for _, cs := range c.Cases {
				methods.add(rustlang.Ident(cs.Name), "ケース "+cs.Name+" の述語", c.Name)
			}
		} else {
			if u.state.Shape != ir.StateSingle {
				methods.add("is_empty", "形で決まる問い合わせ is_empty", "")
			}
			methods.add("get", "形で決まる問い合わせ get", "")
			for _, op := range []ir.Operation{ir.OpPost, ir.OpPut, ir.OpDelete} {
				if name := ir.Text(op); e.direct[u.state.Name][name] {
					methods.add(name, "形で決まる命令 "+name, "")
				}
			}
		}
		for _, r := range u.reads {
			methods.add(rustlang.Ident(short(r.Name)), "read "+r.Name, r.Name)
			e.checkParams("read", r.Name, r.Params)
		}
		for _, x := range u.effects {
			methods.add(rustlang.Ident(short(x.Name)), "effect "+x.Name, x.Name)
			e.checkParams("effect", x.Name, x.Params)
		}
	}
	if len(e.ops) == 0 {
		return
	}
	ops := e.names("trait Ops のメソッド")
	impl := e.names("Impl のメソッド")
	impl.add("new", "基底のメソッド new", "")
	leaves := e.names("trait Leaves のメソッド")
	seams := e.names("trait Seams のメソッド")
	for _, o := range e.ops {
		if o.Exported {
			ops.add(rustlang.Ident(short(o.Name)), "op "+o.Name, o.Name)
		}
		if e.place(o) == placeLeaf {
			leaves.add(rustlang.Ident(short(o.Name)), "op "+o.Name, o.Name)
		}
		impl.add(rustlang.Ident(short(o.Name)), "op "+o.Name, o.Name)
		for i, sm := range e.seamsOf(o) {
			// 同じデコレータを、一つの op に二度付けていれば、メソッドの名前が当たる
			seams.add(sm.method, fmt.Sprintf("op %s の %d 番目の継ぎ目 @%s", o.Name, i+1, sm.decorator), o.Name)
			if i == 0 && e.place(o) != placeLeaf {
				impl.add(bodyMethod(o), "op "+o.Name+" の中身のメソッド", o.Name)
			}
		}
		e.checkParams("op", o.Name, o.Params)
		if e.place(o) == placeWiring {
			e.checkLocals(o)
		}
	}
	for _, d := range e.deps {
		methods := e.names("trait " + d.typeName + " のメソッド")
		for _, o := range d.ops {
			methods.add(rustlang.Ident(short(o.Name)), "op "+o.Name, o.Name)
		}
	}
	// calls の op の口（Requirement.RUST_REQ7 の「calls の op」）: 口の中の、呼ぶ先どうしと、Leaves のメソッドの、口 calls と op の引数 calls
	for _, o := range e.leaves() {
		if !e.hasCalls(o) {
			continue
		}
		methods := e.names("trait " + callsTrait(o.Name) + " のメソッド")
		for _, x := range e.callsEntries(o) {
			methods.add(x.name, x.kind, o.Name)
		}
		params := e.names("trait Leaves のメソッド " + rustlang.Ident(short(o.Name)) + " の引数")
		params.add("calls", "calls の口", "")
		for _, p := range o.Params {
			params.add(rustlang.Ident(p.Name), "引数 "+p.Name, o.Name)
		}
	}
}

// checkLocals は、配線 o のメソッドの、引数と、見えている val と、for の変数と、受けた例外の名前（catch (e) の e）どうし。引数どうしは、
// checkParams が見る。
func (e *emitter) checkLocals(o *ir.Op) {
	var block func(stmts []ir.Statement, outer *nameSet)
	inner := func(outer *nameSet) *nameSet {
		names := e.names(outer.where)
		for name, owner := range outer.owner {
			names.owner[name], names.at[name] = owner, outer.at[name]
		}
		return names
	}
	block = func(stmts []ir.Statement, names *nameSet) {
		for _, st := range stmts {
			// match のアームのブロックの中の名前は、そのブロックの中でだけ、見える（ブロックの値の式の match のアームも）。match を入れる
			// val の名前は、アームの中からは、まだ、見えない
			for _, b := range ir.StatementArmBlocks(st) {
				body := b.Body.Statements
				if v, ok := b.ValueStmt(); ok {
					body = append(append([]ir.Statement{}, body...), v)
				}
				block(body, inner(names))
			}
			switch s := st.(type) {
			case ir.ValStmt:
				names.add(rustlang.Ident(s.Name), "val "+s.Name, o.Name)
			case ir.ForStmt:
				body := inner(names)
				body.add(rustlang.Ident(s.Var), "for の変数 "+s.Var, o.Name)
				block(s.Body, body)
			case ir.DisjointStmt:
				for _, arm := range s.Arms {
					block(arm.Statements, inner(names))
				}
			case ir.TryStmt:
				block(s.Body, inner(names))
				body := inner(names)
				body.add(rustlang.Ident(s.Catch.Name), "受けた例外の名前 "+s.Catch.Name, o.Name)
				block(s.Catch.Body, body)
			}
		}
	}
	names := e.names("op " + o.Name + " のメソッドの、引数と val と for の変数")
	for _, p := range o.Params {
		if _, taken := names.owner[rustlang.Ident(p.Name)]; !taken {
			names.owner[rustlang.Ident(p.Name)], names.at[rustlang.Ident(p.Name)] = "引数 "+p.Name, o.Name
		}
	}
	block(o.Body.Statements, names)
}

// checkParams は、一つのメソッドの、引数どうし。
func (e *emitter) checkParams(kind, fqn string, ps []ir.OpParam) {
	params := e.names(kind + " " + fqn + " のメソッドの引数")
	for _, p := range ps {
		params.add(rustlang.Ident(p.Name), "引数 "+p.Name, fqn)
	}
}

// modulePath は、N のモジュールのパス（crate から）。
func (e *emitter) modulePath() string { return e.layout.Path() }

// checkTestNames は、テストのモジュールの名前（Requirement.RUST_REQ16 の「テストのモジュール」の行）。
func (e *emitter) checkTestNames() {
	where := "モジュール " + e.modulePath() + "::" + rustlang.TestModule
	types, values := e.names(where+" の型"), e.names(where+" の関数")
	leaves := e.leafTests()
	for _, lt := range leaves {
		types.add(lt.typ+"Cases", "葉 "+lt.op.Name+" のケースの trait", lt.op.Name)
		types.add(lt.typ+"Case", "葉 "+lt.op.Name+" のケースの構造体", lt.op.Name)
		methods := e.names("trait " + lt.typ + "Cases のメソッド")
		for _, r := range lt.results {
			methods.add(r.method, "結果 "+r.name, lt.op.Name)
		}
	}
	if len(leaves) > 0 {
		types.add("LeafCases", "基底の trait LeafCases", "")
		values.add("run_leaves", "基底の関数 run_leaves", "")
	}
	for _, c := range e.classifyTests() {
		name := e.typeName(c.Name)
		types.add(name+"Examples", "分類 "+c.Name+" の例の trait", c.Name)
		values.add(runName(c), "分類 "+c.Name+" を走らせる関数", c.Name)
		methods := e.names("trait " + name + "Examples のメソッド")
		for _, cs := range c.Cases {
			if cs.Name != absentCase(c) {
				methods.add(rustlang.Ident(cs.Name), "ケース "+cs.Name, c.Name)
			}
		}
	}
	set := e.seamTests()
	if len(set.tests) > 0 {
		types.add("SeamCases", "基底の trait SeamCases", "")
		values.add("run_seams", "基底の関数 run_seams", "")
		seamCases := e.names("trait SeamCases のメソッド")
		decs := map[string]*ir.Decorator{}
		for _, st := range set.tests {
			decs[st.seam.decorator] = st.dec
		}
		for _, fqn := range set.decorators {
			name := decoratorType(fqn)
			types.add(name+"Cases", "デコレータ "+fqn+" のケースの trait", fqn)
			types.add(name+"Case", "デコレータ "+fqn+" のケースの構造体", fqn)
			seamCases.add(rustlang.Ident(name), "デコレータ "+fqn, fqn)
			methods := e.names("trait " + name + "Cases のメソッド")
			for _, r := range e.testResults(decs[fqn].Throws, true) {
				methods.add(r.method, "結果 "+r.name, fqn)
			}
		}
		for _, o := range set.calls {
			types.add(rustlang.TypeForm(short(o.Name))+"Call", "op "+o.Name+" を呼ぶ値の構造体", o.Name)
			seamCases.add(rustlang.Ident(short(o.Name))+"_call", "op "+o.Name+" を呼ぶ値", o.Name)
		}
		for _, x := range set.caught {
			seamCases.add(caughtMethod(x), "受けさせる例外 "+x+" の値", x)
		}
	}
	if !e.fakesWanted() {
		return
	}
	types.add("Fakes", "基底の構造体 Fakes", "")
	values.add("new_ops", "基底の関数 new_ops", "")
	if len(e.leaves()) > 0 {
		types.add("LeavesFake", "葉のにせもの", "")
		types.add(withName("LeavesFake"), "葉のにせものを包む型", "")
	}
	for _, u := range e.units {
		types.add(u.typeName+"Fake", u.kind()+" "+u.owner()+" の単位のにせもの", u.owner())
	}
	for _, pr := range e.predicates {
		fake := e.typeName(pr.classify.Name) + "CasesFake"
		types.add(fake, "分類 "+pr.classify.Name+" の述語のにせもの", pr.classify.Name)
		types.add(withName(fake), "分類 "+pr.classify.Name+" の述語のにせものを包む型", pr.classify.Name)
	}
	for _, d := range e.deps {
		types.add(d.typeName+"Fake", "名前空間 "+d.namespace+" の op のにせもの", "")
	}
	if e.seamsParam != "" {
		types.add("SeamsFake", "継ぎ目のにせもの", "")
	}
}
