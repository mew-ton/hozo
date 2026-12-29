package godesign

import (
	"flag"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

var update = flag.Bool("update", false, "ゴールデン（testdata/<名前>/expected/）を書き直す")

// modulePath は、テストが作るプロジェクトのモジュールのパス（import パスに現れる）。
const modulePath = "example.com/app"

// repoRoot はリポジトリのルート（生成したコードが import する runtime のモジュールの置き場 plugins/go/runtime を、ここから指す）。
func repoRoot(t *testing.T) string {
	t.Helper()
	root, err := filepath.Abs(filepath.Join("..", "..", "..", ".."))
	if err != nil {
		t.Fatal(err)
	}
	return root
}

// newRoot は、go.mod だけを持つプロジェクトのルートを作る。生成したコードが import する runtime は、リポジトリのものを replace で指す。
func newRoot(t *testing.T) string {
	t.Helper()
	root := t.TempDir()
	gomod := fmt.Sprintf("module %s\n\ngo 1.24\n\nrequire github.com/mew-ton/hozo/plugins/go/runtime v0.0.0\n\nreplace github.com/mew-ton/hozo/plugins/go/runtime => %s\n", modulePath, filepath.ToSlash(filepath.Join(repoRoot(t), "plugins", "go", "runtime")))
	writeFile(t, filepath.Join(root, "go.mod"), gomod)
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
// その中は名前空間の辞書順）を返す（CONTRIBUTING.md「プラグインの統合テスト」）。プラグインは、リポジトリの plugins/ から探す。
func loadViews(t *testing.T, name string) []*ir.View {
	t.Helper()
	return hozotest.Views(t, filepath.Join("testdata", name), hozotest.Options{PluginDirs: []string{filepath.Join(repoRoot(t), "plugins")}})
}

// request は、hozoc がトランスパイラ transpiler に送る emit の要求（plugins/language/spec/plugin-protocol.hozo「emit」）。
func request(view *ir.View, transpiler string) *sdk.TranspileRequest {
	return &sdk.TranspileRequest{Protocol: ir.Version, Transpiler: transpiler, View: view}
}

// listed は、view の単位が、transpilers に transpiler を並べているか（hozoc が、その出力に transpiler を起動するか）。
func listed(view *ir.View, transpiler string) bool {
	for _, name := range view.Config.Transpilers {
		if name == transpiler {
			return true
		}
	}
	return false
}

// emitViews は、views のうち go-design を並べた単位のものを、root のプロジェクトとして出力し、ファイル（パス → 内容）と、
// 診断と、warning を集める。
func emitViews(t *testing.T, root string, views []*ir.View) (map[string]string, []plugin.Diagnostic, []plugin.Warning) {
	t.Helper()
	files := map[string]string{}
	var diags []plugin.Diagnostic
	var warnings []plugin.Warning
	for _, v := range views {
		if !listed(v, TranspilerName) {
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

// emitFixture は、入力 name を新しいプロジェクトのルートで出力する。診断があれば失敗。
func emitFixture(t *testing.T, name string) (root string, files map[string]string) {
	t.Helper()
	root = newRoot(t)
	files, diags, _ := emitViews(t, root, loadViews(t, name))
	for _, d := range diags {
		t.Errorf("診断 %s（%s）: %s", d.Code, ir.Val(d.At), d.Message)
	}
	if t.Failed() {
		t.FailNow()
	}
	return root, files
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

// isTestMap は、パス p が、このトランスパイラのテストの対応表（plugins/go-design/spec/go-design.hozo の Requirement.GODESIGN_REQ2（出力））か。
func isTestMap(p string) bool { return path.Base(p) == sdk.TestMapName(TranspilerName) }

// scanTestRuns は、Go のソース src（置き場は file）の、いちばん内側の `t.Run(<名前>, func(t *testing.T) {` … `})` を、
// 字下げだけを頼りに探す（go/parser を使う golang.TestMap とは、別の読み方）: 名前は、外の段から / でつなぎ、行は、
// 開く行の次の行から、閉じる行の前の行まで（plugins/go/spec/go.hozo の Requirement.GO_REQ12 の「テストの対応表」）。
func scanTestRuns(t *testing.T, file, src string) []plugin.RequiredTest {
	t.Helper()
	type run struct {
		indent, start int
		name          string
		parent        bool
	}
	var stack []run
	var out []plugin.RequiredTest
	for i, l := range strings.Split(src, "\n") {
		body := strings.TrimLeft(l, "\t")
		indent := len(l) - len(body)
		if strings.HasPrefix(body, "t.Run(") {
			rest := strings.TrimPrefix(body, "t.Run(")
			if !strings.HasSuffix(rest, ", func(t *testing.T) {") {
				t.Fatalf("%s の %d 行目の t.Run が、その場の関数で、行の終わりに { を持つ形でない: %s", file, i+1, l)
			}
			name, err := strconv.Unquote(strings.TrimSuffix(rest, ", func(t *testing.T) {"))
			if err != nil {
				t.Fatalf("%s の %d 行目の t.Run の名前を読めない: %s", file, i+1, l)
			}
			if len(stack) > 0 {
				stack[len(stack)-1].parent = true
			}
			stack = append(stack, run{indent: indent, start: i + 1, name: name})
			continue
		}
		if len(stack) > 0 && body == "})" && indent == stack[len(stack)-1].indent {
			r := stack[len(stack)-1]
			stack = stack[:len(stack)-1]
			if r.parent {
				continue
			}
			names := make([]string, 0, len(stack)+1)
			for _, s := range stack {
				names = append(names, s.name)
			}
			out = append(out, plugin.RequiredTest{Name: strings.Join(append(names, r.name), "/"), File: file, Lines: plugin.LineRange{Start: int64(r.start + 1), End: int64(i)}})
		}
	}
	if len(stack) > 0 {
		t.Fatalf("%s の t.Run が、閉じていない", file)
	}
	return out
}

// checkTestMaps は、出力のテストの対応表を、出力の Go のテキストに当てて確かめる: テストのパッケージのファイル（design.go）の
// ディレクトリごとに、一つあり、中身は、そのファイルの、いちばん内側の t.Run を、行の順に、テスト一つを一行で並べたもの
// （plugins/go/spec/go.hozo の Requirement.GO_REQ12 の「テストの対応表」）。design.go が t.Run を持たない（並べた分類のケースが、どれも
// なくした要求）ときも、テストのない対応表を一つ出す（plugins/go-design/spec/go-design.hozo の Requirement.GODESIGN_REQ2（出力））。
func checkTestMaps(t *testing.T, files map[string]string) {
	t.Helper()
	want := map[string]string{} // 対応表のパス → 中身
	for p, content := range files {
		if isTestMap(p) || filepath.Base(p) != FileName {
			continue
		}
		var tests []plugin.RequiredTest
		if strings.Contains(content, "t.Run(") {
			if tests = scanTestRuns(t, p, content); len(tests) == 0 {
				t.Errorf("%s が t.Run を持つが、テストが一つもない", p)
				continue
			}
		}
		f := sdk.TestMapFile(path.Dir(p), TranspilerName, tests)
		want[f.Path] = f.Content
	}
	for _, p := range sortedPaths(files) {
		if !isTestMap(p) {
			continue
		}
		expected, ok := want[p]
		delete(want, p)
		if !ok {
			t.Errorf("%s: %s のないディレクトリに、対応表を出した", p, FileName)
			continue
		}
		if files[p] != expected {
			t.Errorf("%s が、出力の Go のテキストの t.Run と合わない:\n%s", p, firstDiff(expected, files[p]))
		}
	}
	for p := range want {
		t.Errorf("%s を出していない（同じディレクトリに、%s がある）", p, FileName)
	}
}
