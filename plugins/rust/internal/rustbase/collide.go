package rustbase

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは plugins/rust/spec/rust.hozo の Requirement.RUST_REQ16（生成する名前は、当たらない）。基底は、名前を付け替えない:
// 当たる仕様を、断る。
//
// **数える名前の一覧**（持ち主は、ここ。決定 RUST_ADR18）: 数えるのは、実装が、いま出す名前だけ。
//
//   - N のモジュールの直下の、型の名前: model、scalar、exception の型。状態の単位 `<状態>State`。ops.rs を作る名前空間（N の op が
//     一つでもある）でだけ、`Ops` と `Impl`。Rust が初めから見せている名前（preludeNames）と、予約語 `Self`
//   - N のモジュールの直下の、値の名前: 効果の定数
//   - 一つの構造体のフィールド（model のフィールド、例外の引数）
//   - 一つの状態の単位のメソッド: その単位に出す、形で決まる問い合わせ（`is_empty`、`get`）と、read と、効果
//   - `Ops` のメソッド（export の op）。`Impl` のメソッド（op と `new`）
//   - 一つのメソッドの引数（op、read、効果）
//
// 要求が挙げる、ほかの名前（`Leaves`、`Seams`、`<M>Ops`、分類の enum とヴァリアントと判定の関数、形で決まる命令、ケースの述語、
// 中身のメソッド `<op>_body`、val と for の変数）は、数えない: それを出す形を持つ仕様は、unimplemented.go の一覧が、先に断る。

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

// preludeNames は、Rust が、初めから見せている名前のうち、基底のファイルが、修飾なしで書くもの（Requirement.RUST_REQ16）。
var preludeNames = []string{"Option", "Some", "None", "Result", "Ok", "Err", "Vec", "String", "Box", "Fn"}

// checkNames は RUST_REQ16。
func (e *emitter) checkNames() {
	// N のモジュールの直下の、型の名前どうし。Rust が初めから見せている名前と、予約語 Self
	types := e.names("モジュール " + e.modulePath() + " の型")
	for _, name := range preludeNames {
		types.add(name, "Rust が初めから見せている名前 "+name, "")
	}
	types.add("Self", "Rust の予約語 Self", "")
	if len(e.ops) > 0 {
		types.add("Ops", "基底の trait Ops", "")
		types.add("Impl", "基底の構造体 Impl", "")
	}
	for _, u := range e.units {
		types.add(u.typeName, "状態 "+u.state.Name+" の単位", u.state.Name)
	}
	values := e.names("モジュール " + e.modulePath() + " の値")
	for _, d := range e.ns.Decls {
		if !e.typeDecl(d) {
			continue
		}
		name := ir.NameOf(d)
		if _, effect := d.(ir.Effect); effect {
			values.add(effectConst(name), "effect "+name, name)
			continue
		}
		types.add(e.typeName(name), ir.KindOf(d)+" "+name, name)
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
				fields.add(ident(f.Name), "フィールド "+f.Name, x.Name)
			}
		case ir.Exception:
			fields := e.names("exception " + x.Name + " の構造体のフィールド")
			for _, p := range x.Params {
				fields.add(ident(p.Name), "引数 "+p.Name, x.Name)
			}
		}
	}

	// 一つの trait のメソッドどうしと、一つのメソッドの引数どうし
	for _, u := range e.units {
		methods := e.names("trait " + u.typeName + " のメソッド")
		if u.state.Shape != ir.StateSingle {
			methods.add("is_empty", "形で決まる問い合わせ is_empty", "")
		}
		methods.add("get", "形で決まる問い合わせ get", "")
		for _, r := range u.reads {
			methods.add(ident(short(r.Name)), "read "+r.Name, r.Name)
			e.checkParams("read", r.Name, r.Params)
		}
		for _, x := range u.effects {
			methods.add(ident(short(x.Name)), "effect "+x.Name, x.Name)
			e.checkParams("effect", x.Name, x.Params)
		}
	}
	if len(e.ops) == 0 {
		return
	}
	ops := e.names("trait Ops のメソッド")
	impl := e.names("Impl のメソッド")
	impl.add("new", "基底のメソッド new", "")
	for _, o := range e.ops {
		if o.Exported {
			ops.add(ident(short(o.Name)), "op "+o.Name, o.Name)
		}
		impl.add(ident(short(o.Name)), "op "+o.Name, o.Name)
		e.checkParams("op", o.Name, o.Params)
	}
}

// checkParams は、一つのメソッドの、引数どうし。
func (e *emitter) checkParams(kind, fqn string, ps []ir.OpParam) {
	params := e.names(kind + " " + fqn + " のメソッドの引数")
	for _, p := range ps {
		params.add(ident(p.Name), "引数 "+p.Name, fqn)
	}
}

// modulePath は、N のモジュールのパス（crate から）。
func (e *emitter) modulePath() string {
	out := "crate"
	for _, m := range e.mods {
		out += "::" + m
	}
	return out
}
