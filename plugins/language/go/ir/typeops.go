package ir

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"
)

func (NeverType) String() string { return "never" }

func (t CoreType) String() string { return Text(t.Name) }

func (t LiteralType) String() string { return LiteralString(t.Literal) }

// LiteralString はリテラルの表記を返す（小数は常に小数点付き、期間はナノ秒整数）。
func LiteralString(l Literal) string {
	switch v := l.(type) {
	case StringLiteral:
		return strconv.Quote(v.Value)
	case IntLiteral:
		return strconv.FormatInt(v.Value, 10)
	case FloatLiteral:
		s := strconv.FormatFloat(v.Value, 'f', -1, 64)
		if !strings.ContainsAny(s, ".eEnN") {
			s += ".0"
		}
		return s
	case BooleanLiteral:
		return strconv.FormatBool(v.Value)
	case DurationLiteral:
		return strconv.FormatInt(v.Value, 10) + "ns"
	}
	return ""
}

func LiteralCore(l Literal) CoreType {
	switch l.(type) {
	case StringLiteral:
		return CoreType{Name: CoreString}
	case IntLiteral:
		return CoreType{Name: CoreInt}
	case FloatLiteral:
		return CoreType{Name: CoreFloat}
	case BooleanLiteral:
		return CoreType{Name: CoreBoolean}
	}
	return CoreType{Name: CoreDuration}
}

func LiteralEqual(a, b Literal) bool {
	if a == nil || b == nil {
		return a == nil && b == nil
	}
	return a == b
}

func (t RefType) String() string { return t.Target }

// String は "T?"（内部が CaseType なら "nullable<T on C.K>"）。
func (t OptionalType) String() string {
	if _, narrowed := t.Of.(CaseType); narrowed {
		return "nullable<" + typeString(t.Of) + ">"
	}
	return typeString(t.Of) + "?"
}

// String は "T[]"（内部が CaseType なら "list<T on C.K>"）。
func (t ArrayType) String() string {
	if _, narrowed := t.Of.(CaseType); narrowed {
		return "list<" + typeString(t.Of) + ">"
	}
	return typeString(t.Of) + "[]"
}

func (t CaseType) String() string {
	cases := make([]string, len(t.Cases))
	for i, c := range t.Cases {
		cases[i] = t.Classify + "." + c
	}
	return typeString(t.Of) + " on " + strings.Join(cases, " | ")
}

func typeString(t Type) string {
	if t == nil {
		return "void"
	}
	return Text(t)
}

func String() Type { return CoreType{Name: CoreString} }

func Boolean() Type { return CoreType{Name: CoreBoolean} }

func Int() Type { return CoreType{Name: CoreInt} }

func Float() Type { return CoreType{Name: CoreFloat} }

func Datetime() Type { return CoreType{Name: CoreDatetime} }

func Date() Type { return CoreType{Name: CoreDate} }

func Time() Type { return CoreType{Name: CoreTime} }

func Duration() Type { return CoreType{Name: CoreDuration} }

func LiteralOf(l Literal) Type { return LiteralType{Literal: l} }

func Ref(fqn string) Type { return RefType{Target: fqn} }

// Optional は T? を返す（既に OptionalType なら重ねずそのまま返す）。
func Optional(of Type) Type {
	if _, ok := of.(OptionalType); ok {
		return of
	}
	return OptionalType{Of: of}
}

func Array(of Type) Type { return ArrayType{Of: of} }

func Never() Type { return NeverType{} }

func IsNever(t Type) bool {
	_, ok := t.(NeverType)
	return ok
}

func Case(classify string, cases []string, of Type) Type {
	return CaseType{Classify: classify, Cases: cases, Of: of}
}

// TypeEqual は二つの型が構造的に等しいか返す（case はケース集合で比較、nil 同士は true）。
func TypeEqual(a, b Type) bool {
	if a == nil || b == nil {
		return a == nil && b == nil
	}
	switch x := a.(type) {
	case CoreType:
		y, ok := b.(CoreType)
		return ok && x.Name == y.Name
	case LiteralType:
		y, ok := b.(LiteralType)
		return ok && LiteralEqual(x.Literal, y.Literal)
	case RefType:
		y, ok := b.(RefType)
		return ok && x.Target == y.Target
	case OptionalType:
		y, ok := b.(OptionalType)
		return ok && TypeEqual(x.Of, y.Of)
	case ArrayType:
		y, ok := b.(ArrayType)
		return ok && TypeEqual(x.Of, y.Of)
	case CaseType:
		y, ok := b.(CaseType)
		return ok && x.Classify == y.Classify && sameSet(x.Cases, y.Cases) && TypeEqual(x.Of, y.Of)
	case NeverType:
		_, ok := b.(NeverType)
		return ok
	}
	panic(fmt.Sprintf("ir: unknown Type %T", a))
}

func sameSet(a, b []string) bool {
	as := uniqueSorted(a)
	bs := uniqueSorted(b)
	if len(as) != len(bs) {
		return false
	}
	for i := range as {
		if as[i] != bs[i] {
			return false
		}
	}
	return true
}

func uniqueSorted(s []string) []string {
	out := append([]string(nil), s...)
	sort.Strings(out)
	n := 0
	for i, v := range out {
		if i == 0 || v != out[i-1] {
			out[n] = v
			n++
		}
	}
	return out[:n]
}

func (l DurationLiteral) Duration() time.Duration { return time.Duration(l.Value) }
