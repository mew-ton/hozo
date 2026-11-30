package ir

import (
	"fmt"
	"strconv"

	"github.com/mew-ton/hozo/plugins/go/runtime"
)

// このファイルは、IR の値と、文字列の行き来: 決まった値の文字列（Text、Parse）、union の印（KindOf）、省略可能な文字列の項目（Opt、Val）。

// KindOf は、印 kind で見分ける union の値 v（宣言、呼び出し先、リテラル）の、JSON での印（"model"、"op"、"string" など）。
func KindOf(v any) string {
	switch v.(type) {
	case Model:
		return "model"
	case Scalar:
		return "scalar"
	case Union:
		return "union"
	case State:
		return "state"
	case Exception:
		return "exception"
	case Effect:
		return "effect"
	case Read:
		return "read"
	case Classify:
		return "classify"
	case Decorator:
		return "decorator"
	case Op:
		return "op"
	case Ambient:
		return "ambient"
	case OpCallee:
		return "op"
	case ReadCallee:
		return "read"
	case EffectCallee:
		return "effect"
	case ProceedCallee:
		return "proceed"
	case StringLiteral:
		return "string"
	case IntLiteral:
		return "int"
	case FloatLiteral:
		return "float"
	case BooleanLiteral:
		return "boolean"
	case DurationLiteral:
		return "duration"
	}
	panic(fmt.Sprintf("ir: KindOf が知らない値 %T", v))
}

// Text は、値 v の文字列: 決まった値（CoreString など）は、JSON での値。型（Type）、reads と effects の要素、呼び出し先は、その表示。
func Text(v any) string { return v.(fmt.Stringer).String() }

// Opt は、文字列 s を、省略可能な項目に入れる形にする: 空なら、ない（nil）。
func Opt(s string) *string {
	if s == "" {
		return nil
	}
	return &s
}

// Val は、省略可能な文字列の項目 p の値。なければ ""。
func Val(p *string) string {
	if p == nil {
		return ""
	}
	return *p
}

// Parse は、文字列 s を、決まった値の集まり T（CoreName、Operation など）の値にする。その値がなければ ok は偽。
func Parse[T any](s string) (v T, ok bool) {
	err := runtime.UnmarshalJSON([]byte(strconv.Quote(s)), &v)
	return v, err == nil
}

// MustParse は、文字列 s を、決まった値の集まり T の値にする。その値がなければ、panic する（文法が、値を決めている所で使う）。
func MustParse[T any](s string) T {
	v, ok := Parse[T](s)
	if !ok {
		panic(fmt.Sprintf("ir: %T に、値 %q は、ない", v, s))
	}
	return v
}
