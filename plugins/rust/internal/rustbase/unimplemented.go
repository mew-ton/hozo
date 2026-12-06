package rustbase

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、要求（plugins/rust/spec/rust.hozo）にあるが、まだ実装していない形を、断る所（決定 RUST_ADR18）。形を当て推量して、
// 間違ったコードを黙って出さない: コード RUST-INTERNAL の診断（メッセージは「まだ実装していない: <何>」と、宣言の FQN。位置は、
// その宣言）を返す。要求が、もともと断ると決めている形（RUST_REQ21、RUST_REQ22）は、noform.go。
//
// **まだ実装していない形の一覧**（持ち主は、ここ。確かめるのは TestNotYet）:
//
// 宣言の形（checkUnimplemented）:
//   - union（arms。Requirement.RUST_REQ4 の「union」と、その JSON）
//   - インデックスの model、リテラルの型のフィールドを持つ model、フィールドのない model
//   - 型の輪（省略可能なフィールドから、自分に戻る model。Option<Box<…>>）
//   - 述語で決まる分類（値、op、状態。classify.rs と、状態の分類の単位）
//   - 宛先が分類の遷移の効果、行の遷移を持つ効果、述語で決まる分類で絞り込んだ引数を持つ効果（効果の入口の確かめ）
//   - 葉の op（Leaves）、never を返す op、bind で埋まる引数を持つ op
//   - 継ぎ目を持つ op（Seams と、op の二層。Requirement.RUST_REQ10）
//
// 配線の本体の書き方（wiring.go）:
//   - 文: val、値を入れる文、集める文、match、disjoint、for、throw。値か match を返す return。return で終わらない、値を返す配線
//   - 呼び出し: 別の名前空間の op（<M>Ops）、直に呼ぶ組み込みの効果（形で決まる命令）、「返らない」呼び出し、bind で埋まる位置
//   - 値: 配線の引数の名前そのものでない値（フィールドを辿るパス、リテラル、レコード、並び、状態の参照など）、union に入れる値、
//     型をそろえる式（T を T? に、など）
//
// 要求が、まだ形を決めていないもの（テストの口とにせもの: Requirement.RUST_REQ12、RUST_REQ13）は、出さない。

// notYet は、まだ実装していない形の診断。
func (e *emitter) notYet(d ir.Decl, what string) {
	name := ir.NameOf(d)
	e.errorf(codeInternal, name, "まだ実装していない: %s（%s %s）", what, ir.KindOf(d), name)
}

// checkUnimplemented は、名前空間 N の宣言のうち、まだ実装していない形を持つものを、断る。
func (e *emitter) checkUnimplemented() {
	seams := e.view.Config.Seams
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDecl(d) {
				continue
			}
			if x.Index != nil {
				e.notYet(d, "インデックスの model")
				continue
			}
			if len(x.Fields) == 0 {
				e.notYet(d, "フィールドのない model")
			}
			for _, f := range x.Fields {
				if isLiteralType(f.Type) {
					e.notYet(d, "リテラルの型のフィールド "+f.Name)
				}
				if o, optional := stripCase(f.Type).(ir.OptionalType); optional && e.reaches(o.Of, x.Name, map[string]bool{}) {
					e.notYet(d, "型の輪（フィールド "+f.Name+" の Option<Box<…>>）")
				}
			}
		case ir.Union:
			if x.Variant == ir.UnionArms {
				e.notYet(d, "union")
			}
		case ir.Classify:
			if x.DecidedBy == ir.DecidedPredicate {
				e.notYet(d, "述語で決まる分類（classify.rs）")
			}
		case ir.Effect:
			if _, builtin := x.Target.(ir.BuiltinTarget); !builtin {
				e.notYet(d, "宛先が分類の遷移の効果")
			}
			if x.Row != nil {
				e.notYet(d, "行の遷移を持つ効果")
			}
			for _, p := range x.Params {
				if c, isCase := p.Type.(ir.CaseType); isCase {
					if cl, ok := ir.As[ir.Classify](e.lookup(c.Classify)); ok && cl.DecidedBy == ir.DecidedPredicate {
						e.notYet(d, "効果の入口の確かめ（引数 "+p.Name+"）")
					}
				}
			}
		}
	}
	for _, o := range e.ops {
		d := ir.Decl(*o)
		if sig := e.view.Signature(o.Name); sig != nil && len(sig.Bound) > 0 {
			e.notYet(d, "bind で埋まる引数を持つ op")
		}
		switch {
		case ir.IsNever(o.Returns):
			e.notYet(d, "never を返す op")
		case o.Body == nil:
			e.notYet(d, "葉の op（Leaves）")
		}
		for _, app := range o.Decorators {
			if _, has := seams[app.Decorator]; has {
				e.notYet(d, "継ぎ目（Seams。@"+app.Decorator+"）")
				break
			}
		}
	}
}

// reaches は、型 t から、辿る辺（Requirement.RUST_REQ4 の「型の輪」: model から、フィールドの型へ。union から、アームの型へ。optional と
// case は、中の型へ。array と、インデックスの model と、scalar は、辿らない）だけで、宣言 target に戻れるか。
func (e *emitter) reaches(t ir.Type, target string, visited map[string]bool) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return e.reaches(x.Of, target, visited)
	case ir.CaseType:
		return e.reaches(x.Of, target, visited)
	case ir.RefType:
		if x.Target == target {
			return true
		}
		if visited[x.Target] {
			return false
		}
		visited[x.Target] = true
		switch d := e.lookup(x.Target).(type) {
		case ir.Model:
			if d.Index != nil {
				return false
			}
			for _, f := range d.Fields {
				if e.reaches(f.Type, target, visited) {
					return true
				}
			}
		case ir.Union:
			for _, a := range d.Arms {
				if e.reaches(a.Type, target, visited) {
					return true
				}
			}
		}
	}
	return false
}
