package rustbase

import (
	"flag"
	"fmt"
	"os"
	"os/exec"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// このファイルは、統合テストの入力と、ゴールデンの比べ方（docs/testing.md「プラグインの統合テスト」）。形は、Go の基底のテスト
// （plugins/go/internal/gobase/fixtures_test.go）と同じ。
//
// 入力は testdata/<名前>/ の小さなプロジェクト（hozo.toml と .hozo）。このパッケージは、.hozo を自分では解析しない:
// 本体の、テストの補助（main/hozotest の Views）に解析させて、hozoc がトランスパイラに渡すのと同じ View を得る（loadViews）。
// 期待する出力は testdata/<名前>/expected/（プロジェクトのルートからの相対パスの木）。置き直すのは
// `cd plugins/rust && go test ./... -update`。置き直した差分は、plugins/rust/spec/rust.hozo に照らして読む。

var update = flag.Bool("update", false, "ゴールデン（testdata/<名前>/expected/）を書き直す")

// repoRoot はリポジトリのルート（生成したコードが使うクレート plugins/rust/runtime を、ここから指す）。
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
		out, errs := Emit(request(v))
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
// ファイルの名前は、基底のファイルの名前だけ（テストの口も、にせものも、対応表も、出さない: Requirement.RUST_REQ12、
// Requirement.RUST_REQ13 は、まだ、形を決めていない）。一行目はヘッダ。mod.rs でないファイルは、頭の五行と空行。タブを使わない。
func checkShape(t *testing.T, files map[string]string) {
	t.Helper()
	head := "// Code generated by hozoc rust " + sdk.Version + "; DO NOT EDIT.\n\n"
	for _, p := range sortedPaths(files) {
		content := files[p]
		switch path.Base(p) {
		case fileMod:
			if !strings.HasPrefix(content, head+"//! ") {
				t.Errorf("%s の頭が、ヘッダと、空行と、モジュールの説明でない", p)
			}
		case fileTypes, fileOps, fileStates, fileClassify, fileWiring:
			if !strings.HasPrefix(content, head+"#![allow(dead_code, unused_imports)]\n\nuse super::*;\n\n") {
				t.Errorf("%s の頭が、基底のファイルの頭の五行と、空行でない", p)
			}
		default:
			t.Errorf("基底のファイルでない %s を出力した", p)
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

// cargoLock は、生成したコードをコンパイルするクレートの Cargo.lock（testdata/crate/Cargo.lock。依存の版を固める）。
var cargoLock = filepath.Join("testdata", "crate", "Cargo.lock")

// rustTool は、Rust の道具 name（cargo、rustfmt）。なければ、失敗（飛ばさない: `make test` は、どのみち cargo を使う。docs/testing.md「CI」）。
func rustTool(t *testing.T, name string) string {
	t.Helper()
	bin, err := exec.LookPath(name)
	if err != nil {
		t.Fatalf("%s が PATH にない（生成した Rust のコードを、コンパイルして確かめられない）", name)
	}
	return bin
}

// writeCrate は、出力 files（source_dir は sourceDir）を中身にする Rust のクレートを、一時ディレクトリに作り、そのルートを返す: Cargo.toml
// （生成したコードが使うクレート hozo-runtime は、リポジトリのものを、path で指す）、Cargo.lock、出力のファイル、クレートのルートの
// ファイル `<sourceDir>/lib.rs`（人が書くもの: 出力先より上の mod の宣言だけ。rust は、出さない）。
func writeCrate(t *testing.T, sourceDir string, files map[string]string) string {
	t.Helper()
	root := t.TempDir()
	runtime := filepath.ToSlash(filepath.Join(repoRoot(t), "plugins", "rust", "runtime"))
	writeFile(t, filepath.Join(root, "Cargo.toml"), "[package]\nname = \"rustbase-fixture\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n[lib]\npath = \""+path.Join(sourceDir, "lib.rs")+
		"\"\n\n[dependencies]\nhozo-runtime = { path = \""+runtime+"\" }\nserde = \"1\"\nserde_json = \"1\"\n\n[workspace]\n")
	lock, err := os.ReadFile(cargoLock)
	if err != nil {
		t.Fatal(err)
	}
	writeFile(t, filepath.Join(root, "Cargo.lock"), string(lock))
	// mod.rs のあるディレクトリのうち、上に mod.rs のあるディレクトリを持たないもの（子孫の名前空間は、上の mod.rs が宣言する）
	tree := &modTree{}
	for _, p := range sortedPaths(files) {
		writeFile(t, filepath.Join(root, filepath.FromSlash(p)), files[p])
		if path.Base(p) != fileMod {
			continue
		}
		dir := path.Dir(p)
		nested := false
		for up := path.Dir(dir); up != "." && up != "/"; up = path.Dir(up) {
			_, has := files[path.Join(up, fileMod)]
			nested = nested || has
		}
		mods, ok := modulesOf(sourceDir, dir)
		if !ok {
			t.Fatalf("出力先 %s が、%s の下にない", dir, sourceDir)
		}
		if !nested {
			tree.add(mods)
		}
	}
	writeFile(t, filepath.Join(root, filepath.FromSlash(sourceDir), "lib.rs"), libModules(tree, ""))
	return root
}

// libModules は、クレートのルートのファイルの、mod の宣言（名前の辞書順）。`#[rustfmt::skip]` は、付けない: 人が書くファイルに
// 当たり、rustfmt は、ここから、出力の mod.rs を辿る（compileCrate の rustfmt --check が、mod.rs を見る）。
func libModules(t *modTree, indent string) string {
	var names []string
	for name := range t.kids {
		names = append(names, name)
	}
	sort.Strings(names)
	var b strings.Builder
	for _, name := range names {
		if k := t.kids[name]; len(k.kids) > 0 {
			b.WriteString(indent + "pub mod " + name + " {\n" + libModules(k, indent+"    ") + indent + "}\n")
			continue
		}
		b.WriteString(indent + "pub mod " + name + ";\n")
	}
	return b.String()
}

// compileCrate は、出力 files が、warning を誤りにして（RUSTFLAGS=-D warnings）、コンパイルできることと、クレートのルートのファイルに
// `rustfmt --check` を掛けても、変える所がないこと（Requirement.RUST_REQ2 の「ファイル」の「整形」: rustfmt は、ルートから、出力の
// mod.rs を辿る。mod.rs は、rustfmt を通しても変わらない形で、基底のファイルは、mod.rs の #[rustfmt::skip] で、rustfmt が触れない）を
// 確かめる。ビルドしたものは、OS の一時ディレクトリの下の、決まった場所に
// 置く（二度目から、依存をビルドし直さない）。extra は、クレートに足す、人が書くファイル（ルートからの相対パス → 内容）。
func compileCrate(t *testing.T, sourceDir string, files, extra map[string]string, cargoArgs ...string) (string, error) {
	t.Helper()
	root := writeCrate(t, sourceDir, files)
	for p, content := range extra {
		writeFile(t, filepath.Join(root, filepath.FromSlash(p)), content)
	}
	if out, err := exec.Command(rustTool(t, "rustfmt"), "--check", "--edition", "2021", filepath.Join(root, filepath.FromSlash(sourceDir), "lib.rs")).CombinedOutput(); err != nil {
		t.Errorf("生成したコードのクレートが、rustfmt --check を通らない: %v\n%s", err, out)
	}
	cmd := exec.Command(rustTool(t, "cargo"), cargoArgs...)
	cmd.Dir = root
	cmd.Env = append(os.Environ(), "RUSTFLAGS=-D warnings", "CARGO_TARGET_DIR="+filepath.Join(os.TempDir(), "hozo-rustbase-target"))
	out, err := cmd.CombinedOutput()
	return string(out), err
}
