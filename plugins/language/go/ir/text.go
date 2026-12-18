package ir

import (
	"fmt"
	"strconv"

	"github.com/mew-ton/hozo/plugins/go/runtime"
)

// KindOf は union 値の JSON での kind 文字列を返す。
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

// Text は IR 値の文字列表現を返す。
func Text(v any) string { return v.(fmt.Stringer).String() }

// Opt は空文字列を nil、非空をポインタにして返す。
func Opt(s string) *string {
	if s == "" {
		return nil
	}
	return &s
}

func Val(p *string) string {
	if p == nil {
		return ""
	}
	return *p
}

// Parse は文字列 s をリテラル union 型 T の値に変換する。
func Parse[T any](s string) (v T, ok bool) {
	err := runtime.UnmarshalJSON([]byte(strconv.Quote(s)), &v)
	return v, err == nil
}

// MustParse は Parse して失敗時に panic する。
func MustParse[T any](s string) T {
	v, ok := Parse[T](s)
	if !ok {
		panic(fmt.Sprintf("ir: %T に、値 %q は、ない", v, s))
	}
	return v
}
