package tests

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"
	"testing"
)

// generatedDirs は、本体の仕様（main/spec/）からの生成物の置き場（main/hozo.toml の三つの単位 [[emit]] の out。CONTRIBUTING.md「生成するもの」）:
// 名前空間 hozo.compiler（ユースケース）、hozo.cli（コマンドの行）、hozo.lsp.server（言語サーバー自身の要求）の出力。
var generatedDirs = []string{"main/internal/gen/hozo/compiler", "main/internal/gen/hozo/cli", "main/internal/gen/hozo/lsp/server"}

// languageMixed は、語彙のプラグイン language のプロジェクト（plugins/language/hozo.toml）の置き場のうち、生成物の隣に、手で書いた
// ファイルも置いてあるもの（プロジェクトのルートからの相対パス）: IR の型の go/ir。そこでは、生成物は、置き場の一覧
// （.hozoc-outputs.json）が並べるファイルと、一覧そのものだけ。ほかの置き場（go/plugin、rust/src/generated、rust/src/plugin）は、生成物だけ。
const languageMixed = "go/ir"

// TestGeneratedLanguageUpToDate は、コミットされた plugins/language/go/ir の生成物（types.go、doc.go）と、plugins/language/go/plugin/** と、
// plugins/language/rust/src/{generated,plugin}/** が、仕様 plugins/language/spec/ から遅れていないこと（CONTRIBUTING.md「生成物の一致」）。組み立ては、TestGeneratedPluginSpecsUpToDate と同じ。
func TestGeneratedLanguageUpToDate(t *testing.T) {
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がない")
	}
	repo, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	dirs := []string{"plugins/language/" + languageMixed, "plugins/language/go/plugin", "plugins/language/rust/src/generated", "plugins/language/rust/src/plugin"}
	root := t.TempDir()
	if err := mirrorDir(repo, root, ".", dirs, []string{"spec", "plugins/design/spec", "plugins/language/spec"}); err != nil {
		t.Skipf("一時ディレクトリに写せない: %v", err)
	}
	var stdout, stderr bytes.Buffer
	if code := hozocMainIn(t, filepath.Join(root, "plugins", "language"), []string{"build"}, &stdout, &stderr); code != 0 {
		t.Fatalf("plugins/language で hozoc build の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}
	compareMixed(t, repo, root, "plugins/language", languageMixed, "plugins/language/spec/ir.hozo")
	compareGenerated(t, repo, root, dirs[1:], "plugins/language/spec/{ir,plugin}.hozo")
}

// TestGeneratedUpToDate は、コミットされた main/internal/gen/hozo/compiler/** と main/internal/gen/hozo/cli/**（main/spec/cli.hozo から）と、
// main/internal/gen/hozo/lsp/server/**（main/spec/lsp.hozo の、言語サーバー自身の要求から）が、仕様から遅れていないこと
// （CONTRIBUTING.md「生成物の一致」、spec/requirements.hozo「段階」の 3）。`make test` だけで分かるように、
// CI の `make generate && git diff --exit-code` と同じことをここでも確かめる。
//
// リポジトリを一時ディレクトリに写し（mirrorDir。プラグインの WASM と、hozoc の実行ファイルは、TestMain がビルドしたもの）、写した先の
// main/ で hozoc build を走らせ、出た置き場の中身をコミット済みのものとバイト単位で比べる。import パスは、main/hozo.toml の
// [options.go] の module から決まるので、リポジトリで生成したときと同じになる。差があれば `make generate` で生成し直してコミットする。
func TestGeneratedUpToDate(t *testing.T) {
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がない")
	}
	repo, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	root := t.TempDir()
	if err := mirrorDir(repo, root, ".", generatedDirs, []string{"spec", "plugins/design/spec", "plugins/language/spec", "main/spec"}); err != nil {
		t.Skipf("一時ディレクトリに写せない: %v", err)
	}
	var stdout, stderr bytes.Buffer
	if code := hozocMainIn(t, filepath.Join(root, "main"), []string{"build"}, &stdout, &stderr); code != 0 {
		t.Fatalf("main で hozoc build の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}

	compareGenerated(t, repo, root, generatedDirs, "main/spec/cli.hozo")
	// 置き場の外には、何も書き出さない
	for p := range readTree(t, filepath.Join(root, "main", "internal")) {
		inPlace := false
		for _, generatedDir := range generatedDirs {
			inPlace = inPlace || strings.HasPrefix("main/internal/"+p, generatedDir+"/")
		}
		if !inPlace {
			t.Errorf("置き場の外の main/internal/%s を書き出した", p)
		}
	}
}

// pluginProjects は、プラグインのプロジェクト（plugins/<名前>/hozo.toml。tools/selfgen の pluginProjects と同じ）。
// 名前 → そのプラグイン自身の要求の仕様（plugins/<名前>/spec/ の下の、ファイルの名前）: トランスパイラは <名前>.hozo、語彙のプラグイン
// （cli、db、http、valid）は requirements.hozo。置き場は plugins/<名前>/internal/spec。
var pluginProjects = map[string]string{
	"cli": "requirements.hozo", "db": "requirements.hozo", "go": "go.hozo", "go-cli": "go-cli.hozo", "go-design": "go-design.hozo", "go-http": "go-http.hozo",
	"go-sqlite": "go-sqlite.hozo", "go-valid": "go-valid.hozo", "http": "requirements.hozo", "rust": "rust.hozo", "rust-cli": "rust-cli.hozo", "rust-valid": "rust-valid.hozo", "rust-design": "rust-design.hozo", "valid": "requirements.hozo",
}

// TestGeneratedPluginSpecsUpToDate は、プラグインのプロジェクトごとに、コミットされた plugins/<名前>/internal/spec/** が、
// そのプラグイン自身の要求の仕様（pluginProjects）から遅れていないこと（CONTRIBUTING.md「生成物の一致」）。
// リポジトリの中身を一時ディレクトリに、置き場への道の上のディレクトリだけを本物にし、仕様の置き場 plugins/<名前>/spec は複製し、
// ほかをシンボリックリンクで足して（mirrorDir。置き場そのものは足さない）、その plugins/<名前> で hozoc build を走らせ、出た置き場の中身を、コミット済みのものとバイト単位で比べる。
func TestGeneratedPluginSpecsUpToDate(t *testing.T) {
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がない")
	}
	repo, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	for name, source := range pluginProjects {
		t.Run(name, func(t *testing.T) {
			dirs := []string{"plugins/" + name + "/internal/spec"}
			root := t.TempDir()
			if err := mirrorDir(repo, root, ".", dirs, []string{"plugins/" + name + "/spec"}); err != nil {
				t.Skipf("一時ディレクトリに写せない: %v", err)
			}
			var stdout, stderr bytes.Buffer
			if code := hozocMainIn(t, filepath.Join(root, "plugins", name), []string{"build"}, &stdout, &stderr); code != 0 {
				t.Fatalf("plugins/%s で hozoc build の終了コード %d\n%s%s", name, code, stdout.String(), stderr.String())
			}
			compareGenerated(t, repo, root, dirs, "plugins/"+name+"/spec/"+source)
		})
	}
}

// rustProjects は、作り直す hozoc のプロジェクトのルート（決定 REPO_ADR177。tools/selfgen の rustProjects と同じ）。仕様は <ルート>/spec、
// 置き場は <ルート>/src/generated。
var rustProjects = []string{"apps/common", "apps/config", "apps/analyzer", "apps/lint", "apps/plugin-host", "apps/transpile", "apps/coverage", "apps/language-server", "cli"}

// TestGeneratedRustProjectsUpToDate は、作り直す hozoc のプロジェクトごとに、コミットされた <ルート>/src/generated/** が、その
// プロジェクトの仕様 <ルート>/spec/ から遅れていないこと（CONTRIBUTING.md「生成物の一致」）。組み立ては、
// TestGeneratedPluginSpecsUpToDate と同じ。プロジェクトは、設定の projects で、互いの仕様を読むので、どのプロジェクトの仕様も、複製する。
func TestGeneratedRustProjectsUpToDate(t *testing.T) {
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がない")
	}
	repo, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	specs := []string{"spec"}
	for _, project := range rustProjects {
		specs = append(specs, project+"/spec")
	}
	for _, project := range rustProjects {
		t.Run(project, func(t *testing.T) {
			dirs := []string{project + "/src/generated"}
			root := t.TempDir()
			if err := mirrorDir(repo, root, ".", dirs, specs); err != nil {
				t.Skipf("一時ディレクトリに写せない: %v", err)
			}
			var stdout, stderr bytes.Buffer
			if code := hozocMainIn(t, filepath.Join(root, filepath.FromSlash(project)), []string{"build"}, &stdout, &stderr); code != 0 {
				t.Fatalf("%s で hozoc build の終了コード %d\n%s%s", project, code, stdout.String(), stderr.String())
			}
			compareGenerated(t, repo, root, dirs, project+"/spec/")
		})
	}
}

// compareGenerated は、root に生成した置き場 dirs の中身が、リポジトリ repo のコミット済みのものと、バイト単位で同じこと。
// source は、メッセージに出す、生成の元の仕様。
func compareGenerated(t *testing.T, repo, root string, dirs []string, source string) {
	t.Helper()
	for _, generatedDir := range dirs {
		want := readTree(t, filepath.Join(repo, filepath.FromSlash(generatedDir)))
		got := readTree(t, filepath.Join(root, filepath.FromSlash(generatedDir)))
		if len(want) == 0 {
			t.Fatalf("%s がコミットされていない", generatedDir)
		}
		for _, p := range sortedKeys(want, got) {
			w, inWant := want[p]
			g, inGot := got[p]
			switch {
			case !inGot:
				t.Errorf("%s/%s はコミットされているが、%s からは生成されない（make generate で消える）", generatedDir, p, source)
			case !inWant:
				t.Errorf("%s/%s は %s から生成されるが、コミットされていない（make generate）", generatedDir, p, source)
			case !bytes.Equal(w, g):
				t.Errorf("%s/%s が %s から遅れている（make generate）:\n%s", generatedDir, p, source, firstDiff(string(w), string(g)))
			}
		}
	}
}

// compareMixed は、プロジェクト project（リポジトリのルートからの相対パス）の、手で書いたファイルも置いてある置き場 in（プロジェクトの
// ルートからの相対パス）について、root に生成されたもの（すべて）と、repo にコミットされた生成物（置き場の一覧 .hozoc-outputs.json が
// 並べるファイルと、一覧そのもの）を、バイト単位で比べる。手で書いたファイルは、比べない。
func compareMixed(t *testing.T, repo, root, project, in, source string) {
	t.Helper()
	dir := project + "/" + in
	got := readTree(t, filepath.Join(root, filepath.FromSlash(dir)))
	if len(got) == 0 {
		t.Fatalf("%s に、%s から、何も生成されなかった", dir, source)
	}
	want := map[string][]byte{}
	const manifest = ".hozoc-outputs.json"
	data, err := os.ReadFile(filepath.Join(repo, filepath.FromSlash(dir), manifest))
	if err != nil {
		t.Fatalf("%s/%s がコミットされていない（make generate）: %v", dir, manifest, err)
	}
	want[manifest] = data
	var listed []string
	if err := json.Unmarshal(data, &listed); err != nil {
		t.Fatalf("%s/%s: %v", dir, manifest, err)
	}
	for _, name := range listed {
		content, err := os.ReadFile(filepath.Join(repo, filepath.FromSlash(project), filepath.FromSlash(name)))
		if err != nil {
			t.Fatalf("%s/%s が並べる %s を読めない: %v", dir, manifest, name, err)
		}
		want[strings.TrimPrefix(name, in+"/")] = content
	}
	for _, p := range sortedKeys(want, got) {
		w, inWant := want[p]
		g, inGot := got[p]
		switch {
		case !inGot:
			t.Errorf("%s/%s はコミットされているが、%s からは生成されない（make generate で消える）", dir, p, source)
		case !inWant:
			t.Errorf("%s/%s は %s から生成されるが、コミットされていない（make generate）", dir, p, source)
		case !bytes.Equal(w, g):
			t.Errorf("%s/%s が %s から遅れている（make generate）:\n%s", dir, p, source, firstDiff(string(w), string(g)))
		}
	}
}

// mirrorDir は、repo の dir（"/" 区切りの相対パス）を、root に足す: 置き場（outs）への道の上のディレクトリは、本物の
// ディレクトリにして中を同じに足し、置き場そのものは足さない（hozoc build が書く）。仕様のファイルの置き場（copies）は、
// 中のファイルを複製する（hozo.toml の sources の glob は、シンボリックリンクに合わない）。ほかは、シンボリックリンク
// （CONTRIBUTING.md「自己生成の手順」の 2。tools/selfgen の mirror と同じ）。
func mirrorDir(repo, root, dir string, outs, copies []string) error {
	onPath := dir == "."
	for _, c := range copies {
		if c == dir {
			return copyDir(filepath.Join(repo, filepath.FromSlash(dir)), filepath.Join(root, filepath.FromSlash(dir)))
		}
		if strings.HasPrefix(c, dir+"/") {
			onPath = true
		}
	}
	for _, out := range outs {
		if out == dir {
			return nil
		}
		if dir == "." || strings.HasPrefix(out, dir+"/") {
			onPath = true
		}
	}
	if !onPath {
		return os.Symlink(filepath.Join(repo, filepath.FromSlash(dir)), filepath.Join(root, filepath.FromSlash(dir)))
	}
	if err := os.MkdirAll(filepath.Join(root, filepath.FromSlash(dir)), 0o755); err != nil {
		return err
	}
	entries, err := os.ReadDir(filepath.Join(repo, filepath.FromSlash(dir)))
	if err != nil {
		return err
	}
	for _, e := range entries {
		next := e.Name()
		if dir != "." {
			next = dir + "/" + e.Name()
		}
		if err := mirrorDir(repo, root, next, outs, copies); err != nil {
			return err
		}
	}
	return nil
}

// copyDir は、ディレクトリ src の下を、dst に複製する（ディレクトリと普通のファイルだけ。tools/selfgen の copyTree と同じ）。
func copyDir(src, dst string) error {
	return filepath.WalkDir(src, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(src, p)
		if err != nil {
			return err
		}
		target := filepath.Join(dst, rel)
		if d.IsDir() {
			return os.MkdirAll(target, 0o755)
		}
		if !d.Type().IsRegular() {
			return nil
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		return os.WriteFile(target, data, 0o644)
	})
}

// readTree は dir の下の普通のファイルを、dir からの相対パス（"/" 区切り）→ 内容で返す。dir がなければ空。
func readTree(t *testing.T, dir string) map[string][]byte {
	t.Helper()
	out := map[string][]byte{}
	err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		if !d.Type().IsRegular() { // シンボリックリンク（main/tests/corpus_emit_test.go の copyCorpusAsModule）は読まない
			return nil
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		b, err := os.ReadFile(p)
		out[filepath.ToSlash(rel)] = b
		return err
	})
	if err != nil && !os.IsNotExist(err) {
		t.Fatal(err)
	}
	return out
}

func sortedKeys(maps ...map[string][]byte) []string {
	seen := map[string]bool{}
	var keys []string
	for _, m := range maps {
		for k := range m {
			if !seen[k] {
				seen[k] = true
				keys = append(keys, k)
			}
		}
	}
	sort.Strings(keys)
	return keys
}

// firstDiff は最初に違う行の前後を示す。
func firstDiff(want, got string) string {
	wl, gl := strings.Split(want, "\n"), strings.Split(got, "\n")
	for i := 0; i < len(wl) || i < len(gl); i++ {
		var w, g string
		if i < len(wl) {
			w = wl[i]
		}
		if i < len(gl) {
			g = gl[i]
		}
		if w != g {
			return fmt.Sprintf("line %d\n  want: %q\n  got:  %q", i+1, w, g)
		}
	}
	return "(no difference)"
}
