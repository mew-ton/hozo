package ir

import (
	"bytes"
	"encoding/json"
	"fmt"
	"strconv"

	"github.com/mew-ton/hozo/runtime"
)

// このファイルは、宣言（union Decl のアーム）を、Program から引く口。Program の宣言は、値（Model、Op など）で、ポインタではない
// （plugins/language/spec/ir.hozo の union Decl）。取り出した宣言は、写し: 書き換えても、Program には、反映しない。

// Base は、宣言 d の、すべての宣言に共通の部分（名前、説明、デコレータ、位置）。
func Base(d Decl) DeclBase {
	switch x := d.(type) {
	case Model:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Scalar:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Union:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case State:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Exception:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Effect:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Read:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Classify:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Decorator:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	case Op:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span}
	}
	panic(fmt.Sprintf("ir: 宣言でない値 %T（宣言は、値で持つ。ポインタは、入れない）", d))
}

// NameOf は、宣言 d の FQN。
func NameOf(d Decl) string {
	switch x := d.(type) {
	case Model:
		return x.Name
	case Scalar:
		return x.Name
	case Union:
		return x.Name
	case State:
		return x.Name
	case Exception:
		return x.Name
	case Effect:
		return x.Name
	case Read:
		return x.Name
	case Classify:
		return x.Name
	case Decorator:
		return x.Name
	case Op:
		return x.Name
	}
	panic(fmt.Sprintf("ir: 宣言でない値 %T（宣言は、値で持つ。ポインタは、入れない）", d))
}

// As は、宣言 d が、種類 T（Model、Op など）なら、その写しへのポインタと true。そうでなければ（d が nil でも）nil と false。
func As[T Decl](d Decl) (*T, bool) {
	if v, ok := d.(T); ok {
		return &v, true
	}
	return nil, false
}

// Must は、宣言 d（種類 T）の、写しへのポインタ。種類が違えば、panic する。
func Must[T Decl](d Decl) *T {
	v := d.(T)
	return &v
}

// Lookup は FQN の宣言を引く（docs/packages.md「`ir`（公開）」）。なければ nil。戻り値は、値（Model、Op など）。
func (p *Program) Lookup(fqn string) Decl {
	if p == nil {
		return nil
	}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d != nil && NameOf(d) == fqn {
				return d
			}
		}
	}
	return nil
}

// Namespace は FQN の名前空間を引く（docs/packages.md「`ir`（公開）」）。グローバルは ""。
// なければ nil。戻り値は Namespaces の要素を指す。
func (p *Program) Namespace(fqn string) *Namespace {
	if p == nil {
		return nil
	}
	for i := range p.Namespaces {
		if p.Namespaces[i].Name == fqn {
			return &p.Namespaces[i]
		}
	}
	return nil
}

// IndexOf は、型 t が、インデックスの model（docs/types.md「インデックスの model」）への ref なら、そのインデックス。
// そうでなければ nil（optional、array、case の中は見ない: 見るのは、その型そのもの）。
func (p *Program) IndexOf(t Type) *ModelIndex {
	r, ok := t.(RefType)
	if !ok {
		return nil
	}
	if m, isModel := p.Lookup(r.Target).(Model); isModel {
		return m.Index
	}
	return nil
}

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

// Marshal は、IR の値 v を、docs/ir.md「JSON」の形の JSON にする。IR の型（と、IR の型を項目に持つ型）は、encoding/json ではなく、
// これで書く: union の見分けの印（kind）と、決まった値は、言語の基底の読み書き（パッケージ runtime）が、仕様のとおりに出す。
func Marshal(v any) ([]byte, error) { return runtime.MarshalJSON(v) }

// MarshalIndent は、Marshal の結果を、字下げしたもの（encoding/json の MarshalIndent と同じ字下げ）。
func MarshalIndent(v any, prefix, indent string) ([]byte, error) {
	data, err := runtime.MarshalJSON(v)
	if err != nil {
		return nil, err
	}
	var out bytes.Buffer
	if err := json.Indent(&out, data, prefix, indent); err != nil {
		return nil, err
	}
	return out.Bytes(), nil
}

// Unmarshal は、docs/ir.md「JSON」の形の JSON を、dst（ポインタ）の指す先に読む。IR の型は、encoding/json ではなく、これで読む。
func Unmarshal(data []byte, dst any) error { return runtime.UnmarshalJSON(data, dst) }

// Replace は、Program の、d と同じ FQN の宣言を、d に置き換える。その FQN の宣言がなければ、何もせず、false。
// 取り出した宣言（写し）に書いたことを、Program に反映するには、これで戻す。
func (p *Program) Replace(d Decl) bool {
	name := NameOf(d)
	for i := range p.Namespaces {
		for j, old := range p.Namespaces[i].Decls {
			if old != nil && NameOf(old) == name {
				p.Namespaces[i].Decls[j] = d
				return true
			}
		}
	}
	return false
}
