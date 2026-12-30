package govalid

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// このファイルは plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ1（Validate を持つ型）と Requirement.GOVALID_REQ7 の規則の写しを、
// 手で組み立てた小さな IR で確かめる（CONTRIBUTING.md「単体テスト」の `plugins/go-valid/govalid`）。確かめる型の規則の各行は、
// plugins/valid/validvocab の checked_test.go。

// Validate を持つのは、確かめる型（validvocab.Checked）の scalar と model だけ。確かめる union も、持たない。
func TestHasValidate(t *testing.T) {
	email := ir.Scalar{Name: "type.Email", Base: ir.String(), Decorators: []ir.Application{{Decorator: "valid.format"}}}
	p := &ir.Program{Namespaces: []ir.Namespace{{Name: "app", Decls: []ir.Decl{
		email,
		ir.Scalar{Name: "type.Plain", Base: ir.String()},
		ir.Model{Name: "app.User", Fields: []ir.Field{{Name: "email", Type: ir.Ref("type.Email")}}},
		ir.Model{Name: "app.Bare", Fields: []ir.Field{{Name: "name", Type: ir.String()}}},
		ir.Union{Name: "app.Contact", Variant: ir.UnionArms, Arms: []ir.UnionArm{{Name: "Mail", Type: ir.Ref("type.Email")}}},
		ir.Model{Name: "app.Holder", Fields: []ir.Field{{Name: "contact", Type: ir.Ref("app.Contact")}}},
		ir.Exception{Name: "app.Bad", Params: []ir.OpParam{{Name: "email", Type: ir.Ref("type.Email")}}},
	}}}}
	if !validvocab.Checked(p)["app.Contact"] {
		t.Fatal("app.Contact が、確かめる型でない（入力の前提）")
	}
	want := map[string]bool{
		"type.Email": true, "type.Plain": false, "app.User": true, "app.Bare": false,
		"app.Contact": false, "app.Holder": true, "app.Bad": false, "app.Nowhere": false, "": false,
	}
	for fqn, w := range want {
		if got := HasValidate(p, fqn); got != w {
			t.Errorf("HasValidate(%q) = %v, want %v", fqn, got, w)
		}
	}
	if HasValidate(nil, "type.Email") {
		t.Error("Program が nil なのに true")
	}
}

// plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ2 の GOVALID_REQ7 と、それを前提にする相乗り（GOHTTP_REQ12、GOCLI_REQ14）が共有する規則: 別の名前空間の型の
// Validate を呼べるのは、その名前空間の型の置き場（plugins/language/spec/config.hozo「型の置き場」）の単位が go-valid を並べているときだけ。
func TestUnlisted(t *testing.T) {
	conf := func(index int, base string, transpilers ...string) ir.NamespaceConfig {
		return ir.NamespaceConfig{Index: int64(index), Language: "go", Base: base, Transpilers: transpilers}
	}
	view := &ir.View{
		Viewer: "app",
		Config: conf(3, "go", "go", "go-valid", "go-http-server"),
		Namespaces: map[string][]ir.NamespaceConfig{
			"app": {conf(3, "go", "go", "go-valid", "go-http-server")},
			// 置き場は、基底が同じ最初の単位（2 番目。1 番目は基底が違う）
			"plain":   {conf(1, "ts", "ts", "go-valid"), conf(2, "go", "go"), conf(4, "go", "go", "go-valid")},
			"checked": {conf(2, "go", "go", "go-valid")},
			// 自分の単位も出力しているなら、置き場は自分の単位（設定の順で前に、並べていない単位があっても）
			"own": {conf(2, "go", "go"), conf(3, "go", "go", "go-valid", "go-http-server")},
			// 基底の違う単位だけ: 置き場がない
			"other": {conf(1, "ts", "ts")},
		},
	}
	for ns, want := range map[string]int{"plain": 2, "checked": 0, "own": 0, "other": 0, "nowhere": 0, "app": 0} {
		unit, ok := Unlisted(view, ns)
		if unit != want || ok != (want != 0) {
			t.Errorf("Unlisted(%s) = %d, %v, want %d", ns, unit, ok, want)
		}
	}
	// 見る側の名前空間は、View.config で見る
	view.Config = conf(3, "go", "go")
	if unit, ok := Unlisted(view, "app"); unit != 3 || !ok {
		t.Errorf("Unlisted(viewer) = %d, %v, want 3", unit, ok)
	}
	if unit, ok := Unlisted(nil, "app"); unit != 0 || ok {
		t.Errorf("Unlisted(nil) = %d, %v", unit, ok)
	}
}
