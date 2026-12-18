package ir

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"
)

// このファイルは、型（union Type）とリテラルを、作る関数、比べる関数、表示。

// String は "never"。
func (NeverType) String() string { return "never" }

// String は核の型の名前。
func (t CoreType) String() string { return Text(t.Name) }

// String は、リテラルの、仕様での綴り（"core"、0、1.5、true）。
func (t LiteralType) String() string { return LiteralString(t.Literal) }

// LiteralString は、リテラルの、仕様での綴り（main/spec/grammar.hozo「リテラル」）。文字列は、二重引用符で囲み、\\ と \" と改行などを
// エスケープする。小数は、いつも、小数点を持つ。期間は、ナノ秒の数（仕様の綴りには、戻さない）。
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

// LiteralCore は、リテラルの型が、対応する核の型（main/spec/types.hozo「互換」の 10）: 文字列は string、整数は int、小数は float、
// 真偽は boolean、期間は duration。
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

// LiteralEqual は、二つのリテラルが、同じ種類で、同じ値か。
func LiteralEqual(a, b Literal) bool {
	if a == nil || b == nil {
		return a == nil && b == nil
	}
	return a == b
}

// String は参照先の FQN。
func (t RefType) String() string { return t.Target }

// String は "T?"。中が絞り込んだ型なら "nullable<T on C.K>"（on の後ろに "?" は続けられない。main/spec/grammar.hozo「型」）。
func (t OptionalType) String() string {
	if _, narrowed := t.Of.(CaseType); narrowed {
		return "nullable<" + typeString(t.Of) + ">"
	}
	return typeString(t.Of) + "?"
}

// String は "T[]"。中が絞り込んだ型なら "list<T on C.K>"（on の後ろに "[]" は続けられない。main/spec/grammar.hozo「型」）。
func (t ArrayType) String() string {
	if _, narrowed := t.Of.(CaseType); narrowed {
		return "list<" + typeString(t.Of) + ">"
	}
	return typeString(t.Of) + "[]"
}

// String は "T on C.K"。ケースが複数なら "T on C.A | C.B"（main/spec/grammar.hozo「型」の OnType と同じ綴り）。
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

// String は核の型 string を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func String() Type { return CoreType{Name: CoreString} }

// Boolean は核の型 boolean を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Boolean() Type { return CoreType{Name: CoreBoolean} }

// Int は核の型 int を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Int() Type { return CoreType{Name: CoreInt} }

// Float は核の型 float を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Float() Type { return CoreType{Name: CoreFloat} }

// Datetime は核の型 datetime（ある瞬間）を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Datetime() Type { return CoreType{Name: CoreDatetime} }

// Date は核の型 date（日付）を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Date() Type { return CoreType{Name: CoreDate} }

// Time は核の型 time（一日の中の時刻）を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Time() Type { return CoreType{Name: CoreTime} }

// Duration は核の型 duration を作る（plugins/language/spec/ir-spec.hozo「型」の kind "core"）。
func Duration() Type { return CoreType{Name: CoreDuration} }

// LiteralOf はリテラルの型を作る（plugins/language/spec/ir-spec.hozo「型」の kind "literal"）。
func LiteralOf(l Literal) Type { return LiteralType{Literal: l} }

// Ref は宣言の FQN への参照を作る（plugins/language/spec/ir-spec.hozo「型」の kind "ref"）。
func Ref(fqn string) Type { return RefType{Target: fqn} }

// Optional は T? を作る。of がすでに optional ならそのまま返す（plugins/language/spec/ir-spec.hozo「正規化」の T?? → T?）。
func Optional(of Type) Type {
	if _, ok := of.(OptionalType); ok {
		return of
	}
	return OptionalType{Of: of}
}

// Array は T[] を作る（plugins/language/spec/ir-spec.hozo「型」の kind "array"）。
func Array(of Type) Type { return ArrayType{Of: of} }

// Never は never を作る（plugins/language/spec/ir-spec.hozo「型」の kind "never"）。Op.Returns にだけ置く。
func Never() Type { return NeverType{} }

// IsNever は t が never か。
func IsNever(t Type) bool {
	_, ok := t.(NeverType)
	return ok
}

// Case は絞り込んだ型 T on C.Ks を作る（plugins/language/spec/ir-spec.hozo「型」の kind "case"）。cases は書かれた順のまま。
func Case(classify string, cases []string, of Type) Type {
	return CaseType{Classify: classify, Cases: cases, Of: of}
}

// TypeEqual は main/spec/types.hozo「等しい」。構造が等しければ等しい。ref は FQN が等しいとき。literal は、種類と値が等しいとき。
// case は classify と cases の集合と of が等しいとき。nil 同士（void）は等しい。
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

// Duration は、期間のリテラルの値（value は、ナノ秒）。
func (l DurationLiteral) Duration() time.Duration { return time.Duration(l.Value) }
