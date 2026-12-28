package rustdesign

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

// このファイルは、統合テストの入力と、ゴールデンの比べ方（CONTRIBUTING.md「プラグインの統合テスト」の `plugins/rust-design`）。形は、rust-valid の
// テスト（plugins/rust-valid/internal/rustvalid/fixtures_test.go）と同じで、応答の warning も集める。
//
// 入力は testdata/<名前>/ の小さなプロジェクト（hozo.toml と .hozo）。このパッケージは、.hozo を自分では解析しない: 本体の、テストの補助
// （plugins/language/go/hozotest の Views）に解析させて、hozoc がトランスパイラに渡すのと同じ View を得る（loadViews）。期待する出力は
// testdata/<名前>/expected/（プロジェクトのルートからの相対パスの木）。置き直すのは `cd plugins/rust-design && go test ./... -update`。
// 置き直した差分は、plugins/rust-design/spec/rust-design.hozo に照らして読む。
//
// rust-design の出力は、View だけから作る（基底の応答を受け取らない）。出力がコンパイルできることと、振る舞いを確かめるときだけ、基底 rust の
// 出力を、plugins/rust/rusttest の BaseFiles で得て、合わせる: 相乗りが、基底と同じ置き場と名前を、自分で求められていることの確かめになる。

var update = flag.Bool("update", false, "ゴールデン（testdata/<名前>/expected/）を書き直す")

func TestMain(m *testing.M) {
	code := m.Run()
	rusttest.Cleanup()
	os.Exit(code)
}

// repoRoot はリポジトリのルート（プラグインを、ここの plugins/ から探す）。
func repoRoot(t *testing.T) string {
	t.Helper()
	root, err := filepath.Abs(filepath.Join("..", "..", "..", ".."))
	if err != nil {
		t.Fatal(err)
	}
	return root
}

func writeFile(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

// loadViews は、入力 name（testdata/<name>/ の hozo.toml と .hozo）を解析して、hozoc がトランスパイラに渡すのと同じ View の列（単位の順、
// その中は名前空間の辞書順）を返す。プラグインは、リポジトリの plugins/ から探す。
func loadViews(t *testing.T, name string) []*ir.View {
	t.Helper()
	return hozotest.Views(t, filepath.Join("testdata", name), hozotest.Options{PluginDirs: []string{filepath.Join(repoRoot(t), "plugins")}})
}

// request は、hozoc がトランスパイラ transpiler に送る emit の要求（plugins/language/spec/plugin-protocol.hozo「emit」）。
func request(view *ir.View, transpiler string) *sdk.TranspileRequest {
	return &sdk.TranspileRequest{Protocol: ir.Version, Transpiler: transpiler, View: view}
}

// listed は、view の単位が、transpilers に rust-design を並べているか（hozoc が rust-design を起動する出力か）。
func listed(view *ir.View) bool {
	for _, name := range view.Config.Transpilers {
		if name == TranspilerName {
			return true
		}
	}
	return false
}

// emitViews は、views のうち rust-design を並べた単位のものを出力し、ファイル（パス → 内容）と、診断と、warning を集める。診断を返した
// 出力が、ファイルも warning も返さないことを確かめる。
func emitViews(t *testing.T, views []*ir.View) (map[string]string, []plugin.Diagnostic, []plugin.Warning) {
	t.Helper()
	files := map[string]string{}
	var diags []plugin.Diagnostic
	var warnings []plugin.Warning
	for _, v := range views {
		if !listed(v) {
			continue
		}
		out, err := Emit(request(v, TranspilerName))
		if err != nil {
			t.Fatalf("%s: %v", v.Viewer, err)
		}
		diags = append(diags, out.Errors...)
		warnings = append(warnings, out.Warnings...)
		if len(out.Errors) > 0 && (len(out.Files) > 0 || len(out.Warnings) > 0) {
			t.Errorf("%s: 診断があるのに、ファイルか warning を返した", v.Viewer)
		}
		for _, f := range out.Files {
			if _, dup := files[f.Path]; dup {
				t.Errorf("二つの出力が同じパス %s を返した", f.Path)
			}
			files[f.Path] = f.Content
		}
	}
	return files, diags, warnings
}

// emitFixture は、入力 name を出力する。診断があれば失敗。
func emitFixture(t *testing.T, name string) map[string]string {
	t.Helper()
	files, diags, _ := emitViews(t, loadViews(t, name))
	for _, d := range diags {
		t.Errorf("診断 %s（%s）: %s", d.Code, ir.Val(d.At), d.Message)
	}
	if t.Failed() {
		t.FailNow()
	}
	return files
}

// sortedPaths は files のパスの辞書順。
func sortedPaths(files map[string]string) []string {
	paths := make([]string, 0, len(files))
	for p := range files {
		paths = append(paths, p)
	}
	sort.Strings(paths)
	return paths
}

// readTree は dir の下のファイル（dir からの相対パス → 内容）。dir がなければ空。
func readTree(t *testing.T, dir string) map[string]string {
	t.Helper()
	out := map[string]string{}
	err := filepath.WalkDir(dir, func(p string, d os.DirEntry, err error) error {
		if err != nil {
			if os.IsNotExist(err) {
				return filepath.SkipAll
			}
			return err
		}
		if d.IsDir() {
			return nil
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		out[filepath.ToSlash(rel)] = string(data)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

// compareTree は、出力 got を、入力 name のゴールデン testdata/<name>/expected/ と比べる。-update なら、先に書き直す。
func compareTree(t *testing.T, name string, got map[string]string) {
	t.Helper()
	dir := filepath.Join("testdata", name, "expected")
	if *update {
		if err := os.RemoveAll(dir); err != nil {
			t.Fatal(err)
		}
		for p, content := range got {
			writeFile(t, filepath.Join(dir, filepath.FromSlash(p)), content)
		}
	}
	want := readTree(t, dir)
	if len(want) == 0 {
		t.Fatalf("ゴールデン %s がない（-update で作る）", dir)
	}
	for _, p := range sortedPaths(want) {
		if _, ok := got[p]; !ok {
			t.Errorf("%s を出力しなかった", p)
		}
	}
	for _, p := range sortedPaths(got) {
		w, ok := want[p]
		if !ok {
			t.Errorf("ゴールデンにない %s を出力した", p)
			continue
		}
		if got[p] != w {
			t.Errorf("%s がゴールデンと違う（-update で更新）:\n%s", p, firstDiff(w, got[p]))
		}
	}
}

// firstDiff は、want と got の最初に違う行を示す。
func firstDiff(want, got string) string {
	w, g := strings.Split(want, "\n"), strings.Split(got, "\n")
	for i := 0; i < len(w) || i < len(g); i++ {
		var wl, gl string
		if i < len(w) {
			wl = w[i]
		}
		if i < len(g) {
			gl = g[i]
		}
		if wl != gl {
			return fmt.Sprintf("  %d 行目\n    want: %q\n    got:  %q", i+1, wl, gl)
		}
	}
	return "  （違いなし）"
}
