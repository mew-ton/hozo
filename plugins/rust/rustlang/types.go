package rustlang

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、型の書き方（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ4 の表と、Requirement.RUST_REQ2 の「モジュールとパス」の、
// 別の名前空間の型の完全なパス）。

// coreTypes は、核の型の Rust の型（Requirement.RUST_REQ4 の表）。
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

// CoreType は、核の型 name の Rust の型。知らない名前なら ""。
func CoreType(name ir.CoreName) string { return coreTypes[name] }

// Types は、一つの出力 (U, N) のファイルから、型を書く道具。N の型は、修飾なし（基底のファイルは `use super::*;` で引く。相乗りの
// ファイルは、自分で `use super::*;` を書くか、Module(N) で修飾する）。別の名前空間の型と、別のプロジェクトから読んだ宣言の型は、
// その型の置き場の出力のパスで、完全なパス。
type Types struct {
	view   *ir.View
	own    *Layout
	declNS map[string]string // 宣言の FQN → 宣言した名前空間
	decls  map[string]ir.Decl
	// qualified なら、N の型も、完全なパスで書く（Qualified）。
	qualified bool
}

// NewTypes は、view の出力（置き場 own）のファイルから、型を書く道具。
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

// Qualified は、N の型も、完全なパス（この出力の Path）で書く道具: テストのモジュールのファイルが使う（Requirement.RUST_REQ12 の
// 「テストのモジュール」）。
func (ty *Types) Qualified() *Types {
	c := *ty
	c.qualified = true
	return &c
}

// Namespace は、宣言 fqn を宣言した名前空間。宣言がなければ、ok は偽。
func (ty *Types) Namespace(fqn string) (ns string, ok bool) {
	ns, ok = ty.declNS[fqn]
	return ns, ok
}

// Module は、名前空間 namespace の、型の置き場の出力のパス（N なら、この出力の Path）。置き場がなければ ErrNoHome、パスを書けなければ *Error。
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

// Home は、宣言 fqn の型の置き場（HomeOfDecl）: N の宣言なら、この出力。別のプロジェクトから読んだ宣言なら、相手の単位の出力。
// 宣言がなければ誤り。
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

// foreign は、宣言 fqn が、別のプロジェクトから読んだ宣言か。
func (ty *Types) foreign(fqn string) bool {
	d, known := ty.decls[fqn]
	return known && ir.Base(d).Project != nil
}

// ModuleOf は、宣言 fqn の、型の置き場の出力のパス（N の宣言なら、この出力の Path）: 述語で決まる分類の、判定の関数を指すときに使う。
// 置き場がなければ ErrNoHome、パスを書けなければ *Error。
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

// Ref は、宣言 fqn の型の書き方: N の型は、修飾なしの名前。別の名前空間 M の型と、別のプロジェクトから読んだ宣言の型は、その型の
// 置き場の出力のパスで、完全なパス（`crate::type_::User`）。宣言がなければ誤り。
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

// Type は、型 t の書き方（Requirement.RUST_REQ4 の表）: 核の型、宣言への ref（Ref）、`Option<T>`、`Vec<T>`、case は、その of。
// リテラルの型と never は、型の位置に書けない（誤り）。型の輪の `Box`（同「型の輪」）は、書かない: 置く位置を知る、基底が足す。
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
