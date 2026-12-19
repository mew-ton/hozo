package tests

import (
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"
)

// repoRoot は、リポジトリのルート（main/tests/ からの相対パス）。本体のテストが、本体の外で読むのは、文書（docs/）と、本体が起動する
// プラグイン（plugins/）と、サンプル（tests/samples/）と、規則ごとのテストの例（apps/lint/tests/rules/）。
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

// repoPluginsDir は、リポジトリのプラグインの置き場（main/tests/ からの相対パス）。hozoc には HOZO_PLUGIN_PATH として渡す。
var repoPluginsDir = filepath.Join(repoRoot, "plugins")

// samplesDir はサンプルの置き場（リポジトリの tests/samples/。main/tests/ からの相対パス）。
var samplesDir = filepath.Join(repoRoot, "tests", "samples")

// hozocRun は、tests/main_test.go の hozocRun と同じ組み立て: dir を作業ディレクトリ（hozo.toml を探し始める場所）にして、コマンド c の実行ファイルを走らせ、終了コードを返す
// （走らせられなければ -1）。プラグインの探索が見る、プロジェクトの外の場所（plugins/language/spec/plugin-protocol.hozo「探索」）のうち、
// HOZO_PLUGIN_PATH は pluginPath（空なら、空にする: 実行する人の値は、引き継がない）、ホームは、空のディレクトリに向ける（CONTRIBUTING.md「環境からの独立」）。
// HOZO_CONFIG は、渡さない。WASM を機械の言葉に直したものを覚える置き場（HOZO_CACHE_DIR。同「起動」）は、実行する人の、ふだんの
// 置き場を渡す（答えは、変わらない）。
func hozocRun(c *hozocCommand, dir, pluginPath string, args []string, stdout, stderr io.Writer) int {
	home, err := os.MkdirTemp("", "hozo-main-tests-home-")
	if err != nil {
		fmt.Fprintln(stderr, err)
		return -1
	}
	defer os.RemoveAll(home)
	env := append(os.Environ(), "HOME="+home, "USERPROFILE="+home, "HOZO_PLUGIN_PATH="+pluginPath, "HOZO_CONFIG=")
	if os.Getenv("HOZO_CACHE_DIR") == "" {
		if cache, err := os.UserCacheDir(); err == nil {
			env = append(env, "HOZO_CACHE_DIR="+filepath.Join(cache, "hozo"))
		}
	}
	cmd := exec.Command(c.bin, args...)
	cmd.Dir = dir
	cmd.Env = env
	cmd.Stdout, cmd.Stderr = stdout, stderr
	err = cmd.Run()
	if exit, ok := err.(*exec.ExitError); ok {
		return exit.ExitCode()
	}
	if err != nil {
		fmt.Fprintf(stderr, "%s %s を走らせられない: %v\n", c.name, strings.Join(args, " "), err)
		return -1
	}
	return 0
}
