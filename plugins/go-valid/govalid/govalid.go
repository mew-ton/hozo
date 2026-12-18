// Package govalid は go-valid がどの型に Validate を生成するかの共通判定を提供する（GOVALID_REQ1）。
package govalid

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// HasValidate は typeFQN（scalar または model）が Validate を持つか返す（union はインターフェースのため非対象: GOVALID_REQ1）。
func HasValidate(p *ir.Program, typeFQN string) bool {
	if p == nil {
		return false
	}
	switch p.Lookup(typeFQN).(type) {
	case ir.Scalar, ir.Model:
		return validvocab.Checked(p)[typeFQN]
	}
	return false
}

// Transpiler は go-valid のトランスパイラ名。
const Transpiler = "go-valid"

// Unlisted は名前空間 namespace の型置き場単位が go-valid を並べていない場合、その単位番号（1 始まり）と true を返す。
// Validate は型定義パッケージにしか書けないため、他名前空間の Validate を呼ぶコードの整合検査（GOVALID_REQ7 / GOHTTP_REQ12 / GOCLI_REQ14）に使う。
func Unlisted(view *ir.View, namespace string) (unit int, ok bool) {
	if view == nil {
		return 0, false
	}
	home := &view.Config
	if namespace != view.Viewer {
		home = nil
		list := view.Namespaces[namespace]
		for i := range list {
			if int(list[i].Index) == int(view.Config.Index) {
				home = &list[i]
				break
			}
		}
		for i := range list {
			if home == nil && list[i].Base == view.Config.Base {
				home = &list[i]
			}
		}
	}
	if home == nil {
		return 0, false
	}
	for _, t := range home.Transpilers {
		if t == Transpiler {
			return 0, false
		}
	}
	return int(home.Index), true
}
