package tslang

import (
	"errors"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestHomeOf は、型の定義元の選び方（TS_REQ2）: 自分の単位、同じベースの最初の単位、語彙の持ち主の、同じベースの最初の単位の順。
func TestHomeOf(t *testing.T) {
	own := ir.NamespaceConfig{Index: 2, Base: "ts", Dir: "gen/b/m"}
	view := &ir.View{
		Config: ir.NamespaceConfig{Index: 2, Base: "ts", Dir: "gen/b/n"},
		Namespaces: ir.NamespaceConfigs{
			"m":     {{Index: 1, Base: "ts", Dir: "gen/a/m"}, own},
			"other": {{Index: 3, Base: "ts", Dir: "gen/c/other"}, {Index: 1, Base: "go", Dir: "go/other"}, {Index: 4, Base: "ts", Dir: "gen/d/other"}},
		},
		Program: ir.Program{VocabularyOwners: []ir.VocabularyOwner{
			{Plugin: "first", Dir: "../voc", Namespaces: ir.NamespaceConfigs{"voc": {{Index: 1, Base: "go", Dir: "go/voc"}, {Index: 2, Base: "ts", Dir: "ts/voc"}}}},
			{Plugin: "second", Dir: "../late", Namespaces: ir.NamespaceConfigs{"voc": {{Index: 1, Base: "ts", Dir: "x"}}}},
		}},
	}
	for _, c := range []struct{ ns, dir string }{
		{"m", "gen/b/m"},
		{"other", "gen/c/other"},
		{"voc", "../voc/ts/voc"},
	} {
		home, err := HomeOf(view, c.ns)
		if err != nil || home.Dir != c.dir {
			t.Errorf("%s: home=%+v err=%v, want %s", c.ns, home, err, c.dir)
		}
	}
	if _, err := HomeOf(view, "none"); !errors.Is(err, ErrNoHome) {
		t.Errorf("none: err=%v, want ErrNoHome", err)
	}
}

// TestImport は、types.ts から別の types.ts を引く相対パス（TS_REQ2）。
func TestImport(t *testing.T) {
	for _, c := range []struct{ from, to, want string }{
		{"gen/app", "gen/app/sub", "./sub/types.js"},
		{"gen/app", "gen/shop/admin", "../shop/admin/types.js"},
		{"gen/app/sub", "gen/app", "../types.js"},
		{"gen", "../voc/ts", "../../voc/ts/types.js"},
	} {
		if got := Import(c.from, c.to); got != c.want {
			t.Errorf("Import(%s, %s) = %s, want %s", c.from, c.to, got, c.want)
		}
	}
}
