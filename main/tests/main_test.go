package tests

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"testing"

	"github.com/mew-ton/hozo/main/internal/fakeplugin"
	"github.com/mew-ton/hozo/main/internal/wasmbuild"
)

// hozocEnv は、ハーネス（規則のテスト、コーパス）が走らせる hozoc の実行ファイルを、名指しする環境変数（docs/testing.md
// 「走らせる hozoc」）。空なら、TestMain が、今の実装（main/cmd/hozoc）をビルドして使う。
const hozocEnv = "HOZO_TEST_HOZOC"

// hozocBin は、ハーネスが走らせる hozoc の実行ファイルの、絶対パス（TestMain が決める）。
var hozocBin string

// TestMain は、テストの初めに、ハーネスが走らせる hozoc の実行ファイルを決め（hozocEnv）、このリポジトリのプラグインを、WASM に
// ビルドする（docs/testing.md「プラグインの WASM」）。hozoc が起動するのは WASM だけで、WASM はリポジトリに入れないので、コーパス、
// サンプル、生成物の一致のテストは、これが置いたものを使う。
// コーパス model の、何も出さないプラグイン none の中身は、にせもののプラグイン（main/internal/fakeplugin）。
func TestMain(m *testing.M) {
	os.Exit(run(m))
}

func run(m *testing.M) int {
	fail := func(what string, err error) int {
		fmt.Fprintln(os.Stderr, what+":", err)
		return 1
	}
	repo, err := filepath.Abs(repoRoot)
	if err != nil {
		return fail("リポジトリのルートが分からない", err)
	}
	if named := os.Getenv(hozocEnv); named != "" {
		if hozocBin, err = filepath.Abs(named); err == nil {
			_, err = os.Stat(hozocBin)
		}
		if err != nil {
			return fail(hozocEnv+" の実行ファイルを使えない", err)
		}
	} else {
		tmp, err := os.MkdirTemp("", "hozo-main-tests-")
		if err != nil {
			return fail("hozoc をビルドする置き場を作れない", err)
		}
		defer os.RemoveAll(tmp)
		hozocBin = filepath.Join(tmp, "hozoc")
		cmd := exec.Command("go", "build", "-o", hozocBin, "./cmd/hozoc")
		cmd.Dir = filepath.Join(repo, "main")
		if out, err := cmd.CombinedOutput(); err != nil {
			return fail("hozoc をビルドできない", fmt.Errorf("%v\n%s", err, out))
		}
	}
	if err := wasmbuild.Repo(repo); err != nil {
		return fail("プラグインの WASM を用意できない", err)
	}
	if err := fakeplugin.PlaceAt(filepath.Join(modelCorpus, "plugins", "none", fakeplugin.WasmFile)); err != nil {
		return fail("プラグインの WASM を用意できない", err)
	}
	return m.Run()
}
