package rustbase

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、要求（plugins/rust/spec/rust.hozo）にあるが、まだ実装していない形を、断る所（決定 RUST_ADR18）。形を当て推量して、
// 間違ったコードを黙って出さない: コード RUST-INTERNAL の診断（メッセージは「まだ実装していない: <何>」と、宣言の FQN。位置は、
// その宣言）を返す。要求が、もともと断ると決めている形（RUST_REQ21、RUST_REQ22）は、noform.go。
//
// **まだ実装していない形の一覧**（持ち主は、ここ）。確かめるのは、TestNotYet の入力（括弧の中が、入力の名前）。
//
// 宣言の形（checkUnimplemented。入力 notyet）:
//   - フィールドのない model（未決: #444）
//
// checkUnimplemented と wiring.go は、次の形も断るが、検査を通る仕様では、ほかの診断が先に出るので、入力を持たない:
//   - return で終わらない、値を返す配線: 検査（WIRE_REQ3）が通さない
//   - 型の決まらない val（Statement の type がない。`val x = none;`）: 検査（TYPE_REQ23）が通さない
//   - bind で埋まる引数を持つ op と、bind で埋まる位置を持つ呼び出し: 位置を持つのは、bind の宣言を持つ名前空間から見たときだけで、
//     その名前空間は、RUST_REQ22 が断る
//
// 要求が、まだ形を決めていないもの（テストの口とにせもの: Requirement.RUST_REQ12、RUST_REQ13）は、出さない。

// notYet は、まだ実装していない形の診断。
func (e *emitter) notYet(d ir.Decl, what string) {
	name := ir.NameOf(d)
	e.errorf(codeInternal, name, "まだ実装していない: %s（%s %s）", what, ir.KindOf(d), name)
}

// checkUnimplemented は、名前空間 N の宣言のうち、まだ実装していない形を持つものを、断る。
func (e *emitter) checkUnimplemented() {
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDecl(d) {
				continue
			}
			if x.Index == nil && len(x.Fields) == 0 {
				e.notYet(d, "フィールドのない model")
			}
		}
	}
	for _, o := range e.ops {
		d := ir.Decl(*o)
		if sig := e.view.Signature(o.Name); sig != nil && len(sig.Bound) > 0 {
			e.notYet(d, "bind で埋まる引数を持つ op")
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
