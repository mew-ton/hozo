package rustbase

import (
	"flag"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

// このファイルは、統合テストの入力と、ゴールデンの比べ方（docs/testing.md「プラグインの統合テスト」）。形は、Go の基底のテスト
// （plugins/go/internal/gobase/fixtures_test.go）と同じ。
//
// 入力は testdata/<名前>/ の小さなプロジェクト（hozo.toml と .hozo）。このパッケージは、.hozo を自分では解析しない:
// 本体の、テストの補助（main/hozotest の Views）に解析させて、hozoc がトランスパイラに渡すのと同じ View を得る（loadViews）。
// 期待する出力は testdata/<名前>/expected/（プロジェクトのルートからの相対パスの木）。置き直すのは
// `cd plugins/rust && go test ./... -update`。置き直した差分は、plugins/rust/spec/rust.hozo に照らして読む。

var update = flag.Bool("update", false, "ゴールデン（testdata/<名前>/expected/）を書き直す")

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
// その中は名前空間の辞書順）を返す。プラグインは、リポジトリの plugins/ から探す（rust のマニフェストは、plugins/rust/hozo-plugin.toml）。
func loadViews(t *testing.T, name string) []*ir.View {
	t.Helper()
	return hozotest.Views(t, filepath.Join("testdata", name), hozotest.Options{PluginDirs: []string{filepath.Join(repoRoot(t), "plugins")}})
}

// request は、hozoc が基底 rust に送る emit の要求（plugins/language/docs/plugin-protocol.md「emit」）。
func request(view *ir.View) *sdk.TranspileRequest {
	return &sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: view}
}

// emitViews は、views のそれぞれを出力し、ファイル（パス → 内容）と、診断を集める。
func emitViews(t *testing.T, views []*ir.View) (map[string]string, []plugin.Diagnostic) {
	t.Helper()
	files := map[string]string{}
	var diags []plugin.Diagnostic
	for _, v := range views {
		out, errs, err := Emit(request(v))
		if err != nil {
			t.Fatalf("%s: %v", v.Viewer, err)
		}
		diags = append(diags, errs...)
		if len(errs) > 0 && len(out) > 0 {
			t.Errorf("%s: 診断があるのに、ファイルを返した", v.Viewer)
		}
		for i, f := range out {
			if i > 0 && out[i-1].Path >= f.Path {
				t.Errorf("%s: ファイルがパスの辞書順でない: %s、%s", v.Viewer, out[i-1].Path, f.Path)
			}
			if _, dup := files[f.Path]; dup {
				t.Errorf("二つの出力が同じパス %s を返した", f.Path)
			}
			files[f.Path] = f.Content
		}
	}
	return files, diags
}

// emitFixture は、入力 name を出力する。診断があれば失敗。
func emitFixture(t *testing.T, name string) map[string]string {
	t.Helper()
	files, diags := emitViews(t, loadViews(t, name))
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

// checkShape は、出力のファイルの、どの入力にも言える形（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ2 の「ファイル」）:
// ファイルの名前は、基底のファイルの名前か、テストのモジュール（Requirement.RUST_REQ12、Requirement.RUST_REQ13）のファイルの名前と
// テストの対応表の名前だけ。テストの対応表は、名前だけを見る（頭も整形も見ない）。.rs のファイルは、一行目がヘッダで、タブを使わない。
// 基底の mod.rs は、ヘッダと、clippy の lint を許す属性と、モジュールの説明で始まり、基底のほかのファイルは、頭の五行と空行。
// テストのモジュールの mod.rs は、ヘッダと、モジュールの説明で始まり、テストのモジュールのほかのファイルは、頭の三行と空行で、use の行を持たない。
func checkShape(t *testing.T, files map[string]string) {
	t.Helper()
	head := "// Code generated by hozoc rust " + sdk.Version + "; DO NOT EDIT.\n\n"
	for _, p := range sortedPaths(files) {
		content := files[p]
		if path.Base(path.Dir(p)) == rustlang.TestModule {
			// テストのモジュール（Requirement.RUST_REQ12 の「テストのモジュール」）
			switch path.Base(p) {
			case fileMod:
				if !strings.HasPrefix(content, head+"//! ") {
					t.Errorf("%s の頭が、ヘッダと、モジュールの説明（間は空行）でない", p)
				}
			case fileTestLeaves, fileTestClassify, fileTestSeams, fileTestFakes:
				if !strings.HasPrefix(content, head+"#![allow(dead_code)]\n\n") || strings.Contains(content, "\nuse ") {
					t.Errorf("%s の頭が、テストのモジュールのファイルの頭の三行と、空行でないか、use の行がある", p)
				}
			case sdk.TestMapName(TranspilerName):
				continue
			default:
				t.Errorf("テストのモジュールのファイルでない %s を出力した", p)
			}
		} else {
			switch path.Base(p) {
			case fileMod:
				if !strings.HasPrefix(content, head+"#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\n\n//! ") {
					t.Errorf("%s の頭が、ヘッダと、clippy の lint を許す属性と、モジュールの説明（間は空行）でない", p)
				}
			case fileTypes, fileOps, fileStates, fileClassify, fileWiring:
				if !strings.HasPrefix(content, head+"#![allow(dead_code, unused_imports)]\n\nuse super::*;\n\n") {
					t.Errorf("%s の頭が、基底のファイルの頭の五行と、空行でない", p)
				}
			default:
				t.Errorf("基底のファイルでない %s を出力した", p)
			}
		}
		if strings.Contains(content, "\t") {
			t.Errorf("%s が、タブを含む（字下げは、空白四つ）", p)
		}
		if !strings.HasSuffix(content, "\n") || strings.HasSuffix(content, "\n\n") {
			t.Errorf("%s が、改行一つで終わっていない", p)
		}
		for i, line := range strings.Split(content, "\n") {
			if strings.TrimRight(line, " ") != line {
				t.Errorf("%s の %d 行目の終わりに、空白がある", p, i+1)
			}
		}
	}
}

// compileCrate は、出力 files（source_dir は sourceDir）と、人が書くファイル extra（クレートのルートからの相対パス → 内容）を、Rust の
// クレート一つに組み、rusttest.Build で確かめる（rustfmt --check、clippy、warning を誤りにした cargo <cargoArgs>）。
func compileCrate(t *testing.T, sourceDir string, files, extra map[string]string, cargoArgs ...string) (string, error) {
	t.Helper()
	return rusttest.Build(t, rusttest.Project{Crates: []rusttest.Crate{{SourceDir: sourceDir}}, Files: files, Extra: extra}, cargoArgs...)
}
