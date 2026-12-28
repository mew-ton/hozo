package rusttest_test

import (
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/internal/rustbase"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

func TestMain(m *testing.M) {
	code := m.Run()
	rusttest.Cleanup()
	os.Exit(code)
}

// TestBaseFiles は、BaseFiles が、基底 rust の実行ファイルを起動して得た出力が、基底の関数（rustbase.Emit）の出力と同じで、それを
// 組んだクレートが、cargo check を通ること。入力は、基底のテストの nested（source_dir は gen）。
func TestBaseFiles(t *testing.T) {
	views := hozotest.Views(t, filepath.Join("..", "internal", "rustbase", "testdata", "nested"), hozotest.Options{PluginDirs: []string{filepath.Join("..", "..")}})
	got := rusttest.BaseFiles(t, views)
	want := map[string]string{}
	for _, v := range views {
		files, diags, err := rustbase.Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: "rust", View: v})
		if err != nil {
			t.Fatal(err)
		}
		if len(diags) > 0 {
			t.Fatalf("診断 %+v", diags)
		}
		for _, f := range files {
			want[f.Path] = f.Content
		}
	}
	if len(want) == 0 || !reflect.DeepEqual(got, want) {
		t.Fatalf("BaseFiles の出力が、rustbase.Emit の出力と違う: %d と %d のファイル", len(got), len(want))
	}
	p := rusttest.Project{Crates: []rusttest.Crate{{SourceDir: "gen"}}, Files: got}
	root := rusttest.Write(t, p)
	lib, err := os.ReadFile(filepath.Join(root, "gen", "lib.rs"))
	if err != nil {
		t.Fatal(err)
	}
	if !strings.HasPrefix(string(lib), "pub mod ") {
		t.Errorf("クレートのルートのファイルが、出力のモジュールを宣言しない:\n%s", lib)
	}
	if out, err := rusttest.Check(t, root, p, "check", "--locked"); err != nil {
		t.Errorf("cargo check を通らない: %v\n%s", err, out)
	}
}
