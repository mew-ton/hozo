package tests

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"
)

// repoRoot は、リポジトリのルート（main/tests/ からの相対パス）。本体のテストが、本体の外で読むのは、文書（docs/）と、本体が起動する
// プラグイン（plugins/）と、サンプル（tests/samples/）。
var repoRoot = filepath.Join("..", "..")

// generatedDirs は、本体の仕様（main/spec/）からの生成物の置き場（main/hozo.toml の三つの単位の out。main/ からの相対パス）。
var generatedDirs = []string{"internal/gen/hozo/compiler", "internal/gen/hozo/cli", "internal/gen/hozo/lsp/server"}

// runtimeModule は、生成した Go のコードが import するモジュール（plugins/go/runtime。自分の go.mod を持つ）。
const runtimeModule = "github.com/mew-ton/hozo/plugins/go/runtime"

// goModFor は、モジュール module の go.mod の中身: 生成したコードを go の道具で確かめられるように、runtimeModule を require し、
// リポジトリのものを replace で指す。go の版は、本体の go.mod と同じ。
func goModFor(t *testing.T, module string) string {
	t.Helper()
	repo, err := filepath.Abs(repoRoot)
	if err != nil {
		t.Fatal(err)
	}
	mainMod, err := os.ReadFile(filepath.Join(repo, "main", "go.mod"))
	if err != nil {
		t.Fatal(err)
	}
	goVersion := regexp.MustCompile(`(?m)^go (\S+)$`).FindStringSubmatch(string(mainMod))
	if goVersion == nil {
		t.Fatal("main/go.mod に、go の版がない")
	}
	return fmt.Sprintf("module %s\n\ngo %s\n\nrequire %s v0.0.0\n\nreplace %s => %s\n",
		module, goVersion[1], runtimeModule, runtimeModule, filepath.ToSlash(filepath.Join(repo, "plugins", "go", "runtime")))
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
