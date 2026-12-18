package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 生成する識別子の衝突検査（RUST_REQ16）。基底はリネームせず衝突する仕様を断る。
// 配線の一時変数 `v<n>` と状態読み出し変数は生成側で衝突回避するため対象外（RUST_REQ8）。

// nameSet は 1 スコープ内の生成識別子と元宣言の対応。
type nameSet struct {
	e     *emitter
	where string
	owner map[string]string // Rust の名前 → それを生んだもの（メッセージに書く。宣言か、基底の名前の説明）
	at    map[string]string // Rust の名前 → それを生んだ宣言の FQN（基底が決めた名前なら ""）
}

func (e *emitter) names(where string) *nameSet {
	return &nameSet{e: e, where: where, owner: map[string]string{}, at: map[string]string{}}
}

// add は識別子を登録し、衝突時は後ろの宣言位置で RUST_REQ16 を報告する。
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

// checkNames はモジュール・構造体・enum・trait・メソッド・局所変数・testkit 内の衝突（RUST_REQ16）を検査する。
func (e *emitter) checkNames() {
	defer e.checkTestNames() // テストのモジュールの名前は、ほかの名前の後ろに（ほかの名前の当たりから、続いて当たることが多い）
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
			// 同一 op に同一デコレータを重複適用した場合はメソッド名が衝突する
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

// checkLocals は配線内の引数・val・for 変数・catch 例外名の衝突を検査する。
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
			// match アームブロック内の名前はブロック局所で、代入先 val 名はアーム内から見えない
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

func (e *emitter) checkParams(kind, fqn string, ps []ir.OpParam) {
	params := e.names(kind + " " + fqn + " のメソッドの引数")
	for _, p := range ps {
		params.add(rustlang.Ident(p.Name), "引数 "+p.Name, fqn)
	}
}

func (e *emitter) modulePath() string { return e.layout.Path() }

// checkTestNames は testkit モジュール内の型・関数・trait メソッドの衝突を検査する（RUST_REQ16）。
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
