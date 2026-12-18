package gobase

import (
	"reflect"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checkLiteralTypes は GO_REQ23（Go 表現を持たない位置でのリテラル型、および非 boolean/boolean? 対象の literal 絞り込み）を検査する。
// model フィールド・union アーム・分類ケースの as 自体は許容し、配線本体内は対象外とする。
func (e *emitter) checkLiteralTypes() {
	const tail = "。トランスパイラ go は、まだ、その Go の形を持たない"
	for _, d := range e.ns.Decls {
		name := ir.Base(d).Name
		if c, ok := ir.As[ir.Classify](d); ok && hasLiteralNarrowing(c) && !isBooleanOrOptional(c.SubjectType()) {
			e.errorf(codeLiteralType, name, "%s %s は、リテラルの型で決まる絞り込み（literal）を持つが、対象が、型 boolean か boolean? の値でない（状態の分類は、まだ）%s", ir.KindOf(d), name, tail)
			continue
		}
		if usesLiteralType(reflect.ValueOf(d)) {
			e.errorf(codeLiteralType, name, "%s %s は、リテラルの型を、Go の形のない位置に使う（形があるのは、model のフィールドの型そのものと、union のアームの型そのもの）%s", ir.KindOf(d), name, tail)
		}
	}
}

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

func isBooleanOrOptional(t ir.Type) bool {
	if o, ok := t.(ir.OptionalType); ok {
		t = o.Of
	}
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreBoolean
}

var (
	literalTypeType = reflect.TypeOf(ir.LiteralType{})
	caseTypingType  = reflect.TypeOf(ir.CaseTyping{})
	wiringType      = reflect.TypeOf(ir.Wiring{})
	fieldType       = reflect.TypeOf(ir.Field{})
	unionArmType    = reflect.TypeOf(ir.UnionArm{})
)

// usesLiteralType はリフレクションで Go 表現を持たない位置の ir.LiteralType を探索する（IR は FQN 参照の木のため循環しない）。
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
