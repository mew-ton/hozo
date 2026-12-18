package ir

import "fmt"

// Program 内の宣言は値保持（union Decl）のため、取り出した値の書き換えは Replace で戻す。

// Base は宣言の共通フィールドを返す。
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

// As は宣言 d が種類 T なら、その写しへのポインタを返す。
func As[T Decl](d Decl) (*T, bool) {
	if v, ok := d.(T); ok {
		return &v, true
	}
	return nil, false
}

// Must は宣言 d が種類 T の写しへのポインタを返す（不一致なら panic）。
func Must[T Decl](d Decl) *T {
	v := d.(T)
	return &v
}

// Lookup は FQN の宣言（値）を引く。なければ nil。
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

// Namespace は FQN の名前空間へのポインタを返す（グローバルは ""）。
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

// IndexOf は型 t 自身がインデックス model への ref ならその ModelIndex を返す（optional / array / case 内は辿らない）。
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

// Replace は d と同じ FQN の宣言を置き換える。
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

// ShapeFields は例外 e の形のフィールド列を返す（shape があればその model、なければ引数をフィールド化したもの。HTTP_REQ5）。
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
