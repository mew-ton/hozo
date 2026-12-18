package rustlang

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// coreTypes は核の型の Rust 型対応（RUST_REQ4）。
var coreTypes = map[ir.CoreName]string{
	ir.CoreString:   "String",
	ir.CoreBoolean:  "bool",
	ir.CoreInt:      "i64",
	ir.CoreFloat:    "f64",
	ir.CoreDatetime: "hozo_runtime::DateTime",
	ir.CoreDuration: "hozo_runtime::Duration",
	ir.CoreDate:     "hozo_runtime::Date",
	ir.CoreTime:     "hozo_runtime::TimeOfDay",
	ir.CoreUnknown:  "serde_json::Value",
}

func CoreType(name ir.CoreName) string { return coreTypes[name] }

// Types は出力 (U, N) から Rust 型パスを解決する（N の型は無修飾、他名前空間・別プロジェクトは完全パス）。
type Types struct {
	view      *ir.View
	own       *Layout
	declNS    map[string]string // 宣言の FQN → 宣言した名前空間
	decls     map[string]ir.Decl
	qualified bool
}

func NewTypes(view *ir.View, own *Layout) *Types {
	ty := &Types{view: view, own: own, declNS: map[string]string{}, decls: map[string]ir.Decl{}}
	p := &view.Program
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := ty.declNS[ir.NameOf(d)]; !dup {
				ty.declNS[ir.NameOf(d)] = p.Namespaces[i].Name
				ty.decls[ir.NameOf(d)] = d
			}
		}
	}
	return ty
}

// Qualified は自名前空間 N の型も完全パスで書く Types（テストモジュール用: RUST_REQ12）を返す。
func (ty *Types) Qualified() *Types {
	c := *ty
	c.qualified = true
	return &c
}

func (ty *Types) Namespace(fqn string) (ns string, ok bool) {
	ns, ok = ty.declNS[fqn]
	return ns, ok
}

// Module は名前空間 namespace の型置き場パスを返す。
func (ty *Types) Module(namespace string) (string, error) {
	if namespace == ty.view.Viewer {
		return ty.own.Path(), nil
	}
	home, err := HomeOf(ty.view, namespace)
	if err != nil {
		return "", err
	}
	return home.PathFrom(ty.own)
}

// Home は宣言 fqn の型置き場 Layout を返す（別プロジェクト宣言は相手単位）。
func (ty *Types) Home(fqn string) (*Layout, error) {
	m, known := ty.declNS[fqn]
	if !known {
		return nil, fmt.Errorf("型 %s の宣言がない", fqn)
	}
	if m == ty.view.Viewer && !ty.foreign(fqn) {
		return ty.own, nil
	}
	return HomeOfDecl(ty.view, m, ty.decls[fqn])
}

func (ty *Types) foreign(fqn string) bool {
	d, known := ty.decls[fqn]
	return known && ir.Base(d).Project != nil
}

// ModuleOf は宣言 fqn の型置き場パスを返す。
func (ty *Types) ModuleOf(fqn string) (string, error) {
	home, err := ty.Home(fqn)
	if err != nil {
		return "", err
	}
	if home == ty.own {
		return ty.own.Path(), nil
	}
	return home.PathFrom(ty.own)
}

// Ref は宣言 fqn の Rust 型参照を返す。
func (ty *Types) Ref(fqn string) (string, error) {
	m, known := ty.declNS[fqn]
	if !known {
		return TypeName(fqn, ""), fmt.Errorf("型 %s の宣言がない", fqn)
	}
	if m == ty.view.Viewer && !ty.qualified && !ty.foreign(fqn) {
		return TypeName(fqn, m), nil
	}
	path, err := ty.ModuleOf(fqn)
	if err != nil {
		return "crate::" + TypeName(fqn, m), err
	}
	return path + "::" + TypeName(fqn, m), nil
}

// Type は IR 型の Rust 型表記を返す（循環型用の `Box` は基底側で付与する: RUST_REQ4）。
func (ty *Types) Type(t ir.Type) (string, error) {
	switch x := t.(type) {
	case ir.CoreType:
		if s := coreTypes[x.Name]; s != "" {
			return s, nil
		}
	case ir.RefType:
		return ty.Ref(x.Target)
	case ir.OptionalType:
		of, err := ty.Type(x.Of)
		return "Option<" + of + ">", err
	case ir.ArrayType:
		of, err := ty.Type(x.Of)
		return "Vec<" + of + ">", err
	case ir.CaseType:
		return ty.Type(x.Of)
	}
	return "()", fmt.Errorf("型 %T に、Rust の型がない", t)
}
