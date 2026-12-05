package tests

import (
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"testing"
)

// runtimeModule は、生成した Go のコードが import するモジュール（plugins/go/runtime。自分の go.mod を持つ）。
const runtimeModule = "github.com/mew-ton/hozo/plugins/go/runtime"

// goModFor は、モジュール module の go.mod の中身: 生成したコードを go の道具で確かめられるように、runtimeModule を require し、
// リポジトリのものを replace で指す。go の版は、本体の go.mod と同じ。
func goModFor(t *testing.T, module string) string {
	t.Helper()
	repo, err := filepath.Abs("..")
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

// repoPlugins は、リポジトリの plugins/ の絶対パス（HOZO_PLUGIN_PATH として渡す）。
func repoPlugins(t *testing.T) string {
	t.Helper()
	plugins, err := filepath.Abs(repoPluginsDir)
	if err != nil {
		t.Fatal(err)
	}
	return plugins
}

// hozocCorpus は、ディレクトリ dir のプロジェクトで hozoc-old を走らせる。リポジトリの plugins/ を HOZO_PLUGIN_PATH として渡す。
// ほかの環境は渡さない。
func hozocCorpus(t *testing.T, dir string, args []string, stdout, stderr io.Writer) int {
	t.Helper()
	return hozocMainEnv(hozocBin, dir, pluginPathEnv(repoPlugins(t)), args, stdout, stderr)
}

// requireGo は `go` が PATH になければテストを飛ばす（出力の Go を、go の道具で確かめるため）。
func requireGo(t *testing.T) {
	t.Helper()
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がない")
	}
}
