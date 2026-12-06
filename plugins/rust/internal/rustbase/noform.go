package rustbase

import (
	"reflect"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、要求が、もともと断ると決めている形: plugins/rust/spec/rust.hozo の Requirement.RUST_REQ22（基底が、まだ Rust の形を
// 持たない宣言は、出力しない）と、Requirement.RUST_REQ21（リテラルの型を使うのは、基底が Rust の形を持つ位置だけ）。

const noFormTail = "。トランスパイラ rust は、まだ、その Rust の形を持たない"

// checkNoForm は RUST_REQ22 のうち、宣言から分かるもの: 本体のあるデコレータを付けた、単位の対象の op。形と本体を持つ例外。ambient。
// bind。位置は、その宣言（デコレータなら、付けた op。bind なら、埋める状態: bind の宣言は、FQN を持たない）。宣言ごとに一つ。配線の本体の try と、型を unknown に
// そろえる式は、本体を書くとき（wiring.go）に断る。
func (e *emitter) checkNoForm() {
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
