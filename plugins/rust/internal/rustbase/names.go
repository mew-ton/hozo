package rustbase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

// 名前の規則（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ3）の持ち主は、相乗りにも出すパッケージ plugins/rust/rustlang（決定
// RUST_ADR69）。このファイルは、その上の、基底の中だけの補助。

// short は FQN の最後のセグメント。
func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

// bodyMethod は、継ぎ目を持つ op o の、中身のメソッドの名前（`<op>_body`）。
func bodyMethod(o *ir.Op) string { return rustlang.BodyMethod(o.Name) }
