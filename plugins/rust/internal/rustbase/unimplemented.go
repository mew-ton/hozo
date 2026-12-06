package rustbase

import (
	"strings"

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
// 名前（checkIdentifiers。入力 notyetnames）:
//   - 語が一つもない名前（`_`）と、数字で始まる語になる名前（`_1`）: Rust の識別子にならない（未決: #443）。見るのは、Rust の名前を出す位置
//     （宣言の名前、フィールド、引数、union のアーム、述語で決まる分類のケース、単位の対象の配線の val と for の変数）。リテラルの型の
//     フィールドは、見ない
//
// 配線の本体の書き方（wiring.go。入力 notyetwiring）:
//   - match: match の文、match を返す return、match を入れる val の文と、値を入れる文、match を集める文
//     （Requirement.RUST_REQ8 の「match」の、分け方と、アームの本体のすべて。アームの throw を含む）
//   - 型の決まらない val（`val x = none;`: Statement の type がない。Rust の let に書く型がない。未決: #451）
//
// checkUnimplemented と wiring.go は、次の形も断るが、検査を通る仕様では、ほかの診断が先に出るので、入力を持たない:
//   - throw の文: 書けるのは、match のアームと catch の中だけ（match は、上の「match」。catch は、RUST_REQ22）
//   - return で終わらない、値を返す配線: 検査（WIRE_REQ3）が通さない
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

// rustIdentifier は、仕様の名前 name が、Rust の識別子になるか（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ3 の語の切り方で、語が
// 一つ以上あり、最初の語が、数字で始まらない）。ならない名前の扱いは、未決: #443。
func rustIdentifier(name string) bool {
	ws := words(name)
	return len(ws) > 0 && !(ws[0][0] >= '0' && ws[0][0] <= '9')
}

// checkIdentifiers は、名前空間 N の宣言が出す名前（宣言の名前、フィールド、引数、union のアーム、分類のケース、配線の val と for の変数）のうち、Rust の識別子にならないものを、断る。
func (e *emitter) checkIdentifiers() {
	check := func(d ir.Decl, what, name string) {
		if !rustIdentifier(name) {
			e.notYet(d, "Rust の識別子にならない名前 "+name+"（"+what+"。未決: #443）")
		}
	}
	params := func(d ir.Decl, ps []ir.OpParam) {
		for _, p := range ps {
			check(d, "引数", p.Name)
		}
	}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDecl(d) {
				continue
			}
			e.checkDeclName(d)
			for _, f := range x.Fields {
				if isLiteralType(f.Type) {
					continue // リテラルの型のフィールドは、Rust の名前を出さない（コメントの行に、仕様の名前を写すだけ）
				}
				check(d, "フィールド", f.Name)
			}
		case ir.Union:
			if x.Variant != ir.UnionArms {
				continue
			}
			e.checkDeclName(d)
			for _, a := range x.Arms {
				check(d, "アーム", a.Name)
			}
		case ir.Scalar:
			e.checkDeclName(d)
		case ir.Exception:
			e.checkDeclName(d)
			params(d, x.Params)
		case ir.State:
			e.checkDeclName(d)
		case ir.Classify:
			if x.DecidedBy != ir.DecidedPredicate {
				continue // 型で決まる分類と、対象のない分類は、何も出さない
			}
			e.checkDeclName(d)
			for _, cs := range x.Cases {
				check(d, "ケース", cs.Name)
			}
		case ir.Read:
			e.checkDeclName(d)
			params(d, x.Params)
		case ir.Effect:
			e.checkDeclName(d)
			params(d, x.Params)
		}
	}
	for _, o := range e.ops {
		d := ir.Decl(*o)
		e.checkDeclName(d)
		params(d, o.Params)
		if e.place(o) != placeWiring {
			continue
		}
		ir.WalkStatements(o.Body.Statements, func(st ir.Statement) {
			switch s := st.(type) {
			case ir.ValStmt:
				check(d, "val", s.Name)
			case ir.ForStmt:
				check(d, "for の変数", s.Var)
			}
		})
	}
}

// checkDeclName は、宣言 d の名前（宣言した名前空間より後ろの、セグメントごと）。
func (e *emitter) checkDeclName(d ir.Decl) {
	name := ir.NameOf(d)
	for _, seg := range strings.Split(strings.TrimPrefix(name, e.view.Viewer+"."), ".") {
		if !rustIdentifier(seg) {
			e.notYet(d, "Rust の識別子にならない名前 "+seg+"（宣言の名前。未決: #443）")
		}
	}
}
