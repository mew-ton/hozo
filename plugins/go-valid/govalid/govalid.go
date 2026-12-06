// Package govalid は、検証のトランスパイラ go-valid（plugins/go-valid/spec/go-valid.hozo）の形の規則の写し。go-valid と、Validate を呼ぶ相乗り
// （go-http、go-cli）が共有する: 呼ぶ側は、go-valid の出力を見ずに、ここの関数で、どの型が Validate を持つかを求める
// （plugins/language/docs/plugin-protocol.md「相乗りが基底の形を知る方法」）。
//
// 規則の持ち主は plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ1 で、API の形は plugins/go-valid/docs/packages.md「`plugins/go-valid/govalid`（外へ出す）」。
package govalid

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// HasValidate は、宣言 typeFQN（scalar か model）が Validate を持つか（plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ1）:
// 確かめる型（plugins/valid/spec/valid.hozo の Check.Targets。規則の写しは validvocab.Checked）のうち、scalar と model。union は、確かめる型でも、
// Validate を持たない（union のインターフェースには、メソッドを足せない）。scalar でも model でもない宣言、Program にない FQN は false。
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

// Transpiler は、Validate を出すトランスパイラの名前（plugins/go-valid/hozo-plugin.toml）。
const Transpiler = "go-valid"

// Unlisted は、view の単位から見た、名前空間 namespace の型の置き場（main/docs/config.md「型の置き場」）の単位が、transpilers に
// go-valid を並べていなければ、その単位が何番目の [[emit]] か（1 始まり）と true を返す。並べていれば、または置き場がなければ
// （CFG_REQ15 が通したはずのもの）、0 と false。
//
// Validate は、型の定義のパッケージにしか書けないので、別の名前空間の型の Validate を呼ぶコードは、その型の置き場の単位が go-valid を
// 並べているときにだけコンパイルできる。呼ぶ側（go-valid の GOVALID_REQ7、go-http の GOHTTP_REQ12、go-cli の GOCLI_REQ14）は、これが true なら
// 診断にする。置き場は View だけから求まる（plugins/language/docs/ir.md「その名前空間から見た IR」: View.namespaces の要素のうち、index が
// config.index と同じもの、なければ base が config.base と同じ最初のもの）。namespace が view.Viewer なら、View.config を見る。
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
