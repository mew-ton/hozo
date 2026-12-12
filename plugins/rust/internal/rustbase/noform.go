package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"reflect"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、要求が、もともと断ると決めている形: plugins/rust/spec/rust.hozo の Requirement.RUST_REQ22（基底が、まだ Rust の形を
// 持たない宣言は、出力しない）と、Requirement.RUST_REQ21（リテラルの型を使うのは、基底が Rust の形を持つ位置だけ）と、
// Requirement.RUST_REQ23（Rust の名前を出す位置の名前は、語を持つ）。

const noFormTail = "。トランスパイラ rust は、まだ、その Rust の形を持たない"

// checkNoForm は RUST_REQ22 のうち、宣言から分かるもの: 本体のあるデコレータを付けた、単位の対象の op。形と本体を持つ例外。ambient。
// bind。位置は、その宣言（デコレータなら、付けた op。bind なら、埋める状態: bind の宣言は、FQN を持たない）。宣言ごとに一つ。配線の本体の、形を持たない try（try.go の
// noFormTry）と、型を unknown にそろえる式（wiring.go の noForm）は、本体を書くときに断る。N にある、別のプロジェクトから読んだ宣言は、出力に一つで、位置は、宣言順で最初のもの
// （決定 RUST_ADR85）。
func (e *emitter) checkNoForm() {
	for _, d := range e.ns.Decls {
		if project := ir.Base(d).Project; project != nil {
			dir := ""
			if i := int(*project); i >= 0 && i < len(e.p.Projects) {
				dir = " " + e.p.Projects[i].Dir
			}
			e.errorf(codeNoForm, ir.NameOf(d), "%s %s は、別のプロジェクト%s から読んだ宣言（出力する名前空間 %s にある）%s", ir.KindOf(d), ir.NameOf(d), dir, e.view.Viewer, noFormTail)
			break
		}
	}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Exception:
			if x.Shape != nil {
				e.errorf(codeNoForm, x.Name, "exception %s は、形と本体を持つ例外%s", x.Name, noFormTail)
			}
		case ir.Ambient:
			e.errorf(codeNoForm, x.Name, "ambient %s は、ambient の宣言%s", x.Name, noFormTail)
		}
	}
	for _, o := range e.ops {
		if !e.inUnit[o.Name] {
			continue
		}
		for _, app := range o.Decorators {
			if dec, ok := ir.As[ir.Decorator](e.lookup(app.Decorator)); ok && dec.Body != nil {
				e.errorf(codeNoForm, o.Name, "op %s は、本体のあるデコレータ @%s を付けた op%s", o.Name, app.Decorator, noFormTail)
				break
			}
		}
	}
	for _, b := range e.p.Binds {
		if b.Namespace == e.view.Viewer {
			e.errorf(codeNoForm, b.State, "state %s は、bind の宣言（bind %s to %s）で埋める状態%s", b.State, short(b.State), bindTarget(b.Target), noFormTail)
		}
	}
}

// bindTarget は、bind の対象の、仕様での書き方（`api.*`、`api.**`）。
func bindTarget(t ir.BindTarget) string {
	if t.Deep {
		return t.Namespace + ".**"
	}
	return t.Namespace + ".*"
}

// checkLiteralTypes は RUST_REQ21: 名前空間 N の宣言が、基底が、まだ Rust の形を持たない、リテラルの型の使い方をしていれば、その宣言を断る。
//
//   - リテラルの型（ir.LiteralType）を、Rust の形のない位置に使う: op・read・効果・デコレータの引数と戻り値、例外の引数、状態の型、
//     optional と array の中、インデックスの model のキーと値、分類の対象。
//   - literal の絞り込み（ir.NarrowLiteral）を持つ、状態の分類。
//
// 断らないのは、model のフィールドの型そのもの、union のアームの型そのもの、分類のケースの as の型。配線の本体の中の型は、見ない。
func (e *emitter) checkLiteralTypes() {
	for _, d := range e.ns.Decls {
		name := ir.NameOf(d)
		if c, ok := ir.As[ir.Classify](d); ok && hasLiteralNarrowing(c) {
			if _, ofStates := c.SubjectStates(); ofStates {
				e.errorf(codeLiteralType, name, "classify %s は、リテラルの型で決まる絞り込み（literal）を持つ、状態の分類%s", name, noFormTail)
				continue
			}
		}
		if usesLiteralType(reflect.ValueOf(d)) {
			e.errorf(codeLiteralType, name, "%s %s は、リテラルの型を、Rust の形のない位置に使う（形があるのは、model のフィールドの型そのものと、union のアームの型そのものと、分類のケースの as の型）%s", ir.KindOf(d), name, noFormTail)
		}
	}
}

// hasLiteralNarrowing は、分類 c が、literal の絞り込みのケースを持つか。
func hasLiteralNarrowing(c *ir.Classify) bool {
	for _, cs := range c.Cases {
		for _, as := range cs.As {
			if as.By == ir.NarrowLiteral {
				return true
			}
		}
	}
	return false
}

func isLiteralType(t ir.Type) bool {
	_, ok := t.(ir.LiteralType)
	return ok
}

var (
	literalTypeType = reflect.TypeOf(ir.LiteralType{})
	caseTypingType  = reflect.TypeOf(ir.CaseTyping{})
	wiringType      = reflect.TypeOf(ir.Wiring{})
	fieldType       = reflect.TypeOf(ir.Field{})
	unionArmType    = reflect.TypeOf(ir.UnionArm{})
)

// usesLiteralType は、値 v の中（構造体の項目、並び、ポインタとインターフェースの先）に、Rust の形のない位置の、リテラルの型があるか。
// 見ないもの: 配線の本体（ir.Wiring）、分類のケースの as の型（ir.CaseTyping）、型がリテラルの型そのものの、model のフィールド（ir.Field）と
// union のアーム（ir.UnionArm）。IR は木（宣言は、ほかの宣言を、FQN の文字列で指す）なので、辿り切れる。
func usesLiteralType(v reflect.Value) bool {
	switch v.Kind() {
	case reflect.Interface, reflect.Pointer:
		return !v.IsNil() && usesLiteralType(v.Elem())
	case reflect.Slice, reflect.Array:
		for i := 0; i < v.Len(); i++ {
			if usesLiteralType(v.Index(i)) {
				return true
			}
		}
	case reflect.Map:
		for it := v.MapRange(); it.Next(); {
			if usesLiteralType(it.Value()) {
				return true
			}
		}
	case reflect.Struct:
		switch v.Type() {
		case literalTypeType:
			return true
		case wiringType, caseTypingType:
			return false
		case fieldType:
			if isLiteralType(v.Interface().(ir.Field).Type) {
				return false
			}
		case unionArmType:
			if isLiteralType(v.Interface().(ir.UnionArm).Type) {
				return false
			}
		}
		for i := 0; i < v.NumField(); i++ {
			if v.Type().Field(i).IsExported() && usesLiteralType(v.Field(i)) {
				return true
			}
		}
	}
	return false
}

// checkWords は RUST_REQ23: 名前空間 N の宣言が、Rust の名前を出す位置（宣言の名前、フィールド、引数、union のアーム、述語で決まる分類の
// ケース、単位の対象の配線の val と for の変数と、受けた例外の名前、配線が op を呼ぶ別の名前空間の名前）に持つ名前のうち、語が一つもないもの（`_` だけでできた名前。語の切り方は
// Requirement.RUST_REQ3）を、断る。位置は、その名前を持つ宣言。名前ごとに一つ。断ったものがあれば、真。
func (e *emitter) checkWords() bool {
	found := false
	check := func(d ir.Decl, what, name string) {
		if len(rustlang.Words(name)) == 0 {
			found = true
			e.errorf(codeNoWord, ir.NameOf(d), "%s %s の%s %s は、語を持たない（Rust の名前を作れない）", ir.KindOf(d), ir.NameOf(d), what, name)
		}
	}
	e.wordCheck = check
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
			if x.SynthesizedFrom == nil {
				// その場で書いた model の名前は、持ち主の位置（union の名前とアーム、model の名前とフィールド）の名前をつないだもの:
				// その位置で見る（名前ごとに、診断は一つ）
				e.checkDeclName(d)
			}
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
	calledNS := map[string]bool{} // もう見た、呼ぶ先の名前空間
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
				check(d, " val", s.Name) // 英字で始まる位置の名前は、「の」との間を空ける（`の val _`）
			case ir.ForStmt:
				check(d, " for の変数", s.Var)
			case ir.TryStmt:
				check(d, "受けた例外の名前", s.Catch.Name)
			}
		})
		// 配線が op を呼ぶ、別の名前空間の名前（口の trait `<M>Ops` と、Impl::new の引数の名前を作る。決定 RUST_ADR66）: セグメントごと。
		// 名前空間ごとに一度で、位置は、最初に呼ぶ op
		eachCall(o.Body, func(c *ir.Call) {
			callee, isOp := c.Callee.(ir.OpCallee)
			if !isOp {
				return
			}
			m, known := e.declNS[callee.Op]
			if !known || m == e.view.Viewer || calledNS[m] {
				return
			}
			calledNS[m] = true
			for _, seg := range strings.Split(m, ".") {
				check(d, "配線が呼ぶ名前空間 "+m+" のセグメント", seg)
			}
		})
	}
	e.wordCheck = nil
	return found
}

// checkDeclName は、宣言 d の名前（宣言した名前空間より後ろの、セグメントごと）。
func (e *emitter) checkDeclName(d ir.Decl) {
	name := ir.NameOf(d)
	for _, seg := range strings.Split(strings.TrimPrefix(name, e.view.Viewer+"."), ".") {
		e.wordCheck(d, "宣言の名前", seg)
	}
}
