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

// hozocCommand は、テストが走らせる hozoc のコマンド一つ（docs/testing.md「走らせる hozoc」の表の一行。決定 REPO_ADR154）。
type hozocCommand struct {
	name        string // コマンドの名前。ハーネスのテストの、サブテストの名前の頭
	module      string // main パッケージのある Go のモジュール（リポジトリのルートからの相対パス）
	pkg         string // main パッケージ（module からの相対パス）
	rules       bool   // 規則ごとのテスト（TestRules）を当てるか
	corpusCheck bool   // コーパスの check.txt（TestCorpusCheckGolden）を当てるか
	corpusEmit  bool   // コーパスの emit/（TestCorpusEmitGolden）を当てるか
	bin         string // TestMain がビルドした実行ファイルの、絶対パス
}

// hozocOld は、今の実装のコマンド hozoc-old。コマンドごとのサブテストを持たない、実行ファイルを走らせるテスト（docs/testing.md
// 「走らせる hozoc」）も、これを走らせる。
var hozocOld = &hozocCommand{name: "hozoc-old", module: "main", pkg: "./cmd/hozoc-old", rules: true, corpusCheck: true, corpusEmit: true}

// hozocCommands は、docs/testing.md「走らせる hozoc」の表のうち、当てるハーネスのあるコマンド。作り直した hozoc は、段（決定
// REPO_ADR152）が終わったら、足す（Rust なので、ビルドの仕方も、そのときに足す）。
var hozocCommands = []*hozocCommand{hozocOld}

// TestMain は、テストの初めに、hozocCommands のコマンドを実行ファイルに、このリポジトリのプラグインを、WASM に
// ビルドする（docs/testing.md「プラグインの WASM」）。hozoc が起動するのは WASM だけで、WASM はリポジトリに入れないので、コーパスの
// テストは、これが置いたものを使う。
// コーパス model と calls の、何も出さないプラグイン none の中身は、にせもののプラグイン（main/internal/fakeplugin）。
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
	tmp, err := os.MkdirTemp("", "hozo-main-tests-")
	if err != nil {
		return fail("hozoc をビルドする置き場を作れない", err)
	}
	defer os.RemoveAll(tmp)
	for _, c := range hozocCommands {
		c.bin = filepath.Join(tmp, c.name)
		cmd := exec.Command("go", "build", "-o", c.bin, c.pkg)
		cmd.Dir = filepath.Join(repo, c.module)
		if out, err := cmd.CombinedOutput(); err != nil {
			return fail(c.name+" をビルドできない", fmt.Errorf("%v\n%s", err, out))
		}
	}
	if err := wasmbuild.Repo(repo); err != nil {
		return fail("プラグインの WASM を用意できない", err)
	}
	if err := fakeplugin.PlaceAt(filepath.Join(modelCorpus, "plugins", "none", fakeplugin.WasmFile)); err != nil {
		return fail("プラグインの WASM を用意できない", err)
	}
	if err := fakeplugin.PlaceAt(filepath.Join(callsCorpus, "plugins", "none", fakeplugin.WasmFile)); err != nil {
		return fail("プラグインの WASM を用意できない", err)
	}
	return m.Run()
}
