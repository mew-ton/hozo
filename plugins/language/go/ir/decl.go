package ir

import "fmt"

// このファイルは、宣言（union Decl のアーム）を、Program から引く口。Program の宣言は、値（Model、Op など）で、ポインタではない
// （plugins/language/spec/ir.hozo の union Decl）。取り出した宣言は、写し: 書き換えても、Program には、反映しない。

// Base は、宣言 d の、すべての宣言に共通の部分（名前、説明、デコレータ、位置、読んだ相手のプロジェクト）。
func Base(d Decl) DeclBase {
	switch x := d.(type) {
	case Model:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Scalar:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Union:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case State:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Exception:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Effect:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Read:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Classify:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Decorator:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Op:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
	case Ambient:
		return DeclBase{Name: x.Name, Description: x.Description, Decorators: x.Decorators, Span: x.Span, Project: x.Project}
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
	case Ambient:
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

// Lookup は FQN の宣言を引く（plugins/language/docs/packages.md「`plugins/language/go/ir`（外へ出す）」）。なければ nil。戻り値は、値（Model、Op など）。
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

// Namespace は FQN の名前空間を引く（plugins/language/docs/packages.md「`plugins/language/go/ir`（外へ出す）」）。グローバルは ""。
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

// IndexOf は、型 t が、インデックスの model（main/docs/types.md「インデックスの model」）への ref なら、そのインデックス。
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

// ShapeFields は、例外 e の形のフィールド（main/docs/check.md「例外の形と本体」）: 形（Exception.shape）を持てば、その model の
// フィールド。形と本体を省いた例外なら、引数を、同じ名前と型のフィールドにしたもの。値を運ばない例外なら、空。
// 受けた側が読む値と、通信に載る値（plugins/http/spec/http.hozo の Wire.HTTP_REQ5）は、この形。
func (p *Program) ShapeFields(e *Exception) []Field {
	if e.Shape != nil {
		if m, ok := As[Model](p.Lookup(*e.Shape)); ok {
			return m.Fields
		}
		return nil
	}
	out := make([]Field, len(e.Params))
	for i, prm := range e.Params {
		out[i] = Field{Name: prm.Name, Decorators: []Application{}, Type: prm.Type, Span: prm.Span}
	}
	return out
}
