package tests

import (
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// hozocCommand は、テストが走らせる hozoc のコマンド一つ（CONTRIBUTING.md「走らせる hozoc」の表の一行。決定 REPO_ADR139）。
type hozocCommand struct {
	name    string // コマンドの名前。ハーネスのテストの、サブテストの名前の頭
	module  string // main パッケージのある Go のモジュール（リポジトリのルートからの相対パス）
	pkg     string // main パッケージ（module からの相対パス）
	samples bool   // サンプル（TestSamples）を当てるか
	tests   bool   // カバレッジを、求めるテストと突き合わせるコマンドを持つか
	cargo   bool   // Rust のクレート（module は使わず、pkg がパッケージの名前）。突き合わせるコマンドは coverage-analyze で、表示は text
	bin     string // TestMain がビルドした実行ファイル
}

// hozocOld は、今の実装のコマンド hozoc-old。
var hozocOld = &hozocCommand{name: "hozoc-old", module: "main", pkg: "./cmd/hozoc-old", samples: true, tests: true}

// hozocNew は、作り直した hozoc。
var hozocNew = &hozocCommand{name: "hozoc", pkg: "hozoc", samples: true, tests: true, cargo: true}

// hozocCommands は、CONTRIBUTING.md「走らせる hozoc」の表のうち、当てるハーネスのあるコマンド。
var hozocCommands = []*hozocCommand{hozocOld, hozocNew}

// hozocBin は、コマンドごとのサブテストを持たないテスト（生成物の一致、プラグインの診断）が走らせる、hozoc-old の実行ファイル。このパッケージは、
// 本体（main/）とは別の Go のモジュールで、本体の中
// （main/internal）を import できない: 本体を使うときは、利用者と同じく、実行ファイルを通す（CONTRIBUTING.md「テストの置き場」）。
var hozocBin string

// TestMain は、テストの初めに、hozocCommands のコマンドを実行ファイルに、このリポジトリのプラグインを WASM に、ビルドする
// （CONTRIBUTING.md「プラグインの WASM」）。hozoc が起動するのは WASM だけで、WASM はリポジトリに入れない。
func TestMain(m *testing.M) {
	os.Exit(run(m))
}

func run(m *testing.M) int {
	if _, err := exec.LookPath("go"); err != nil {
		return m.Run() // go がなければ、hozoc を使うテストは、自分で飛ばす
	}
	repo, err := filepath.Abs("..")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	tmp, err := os.MkdirTemp("", "hozo-tests-")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	defer os.RemoveAll(tmp)
	for _, c := range hozocCommands {
		c.bin = filepath.Join(tmp, c.name)
		build := func() ([]byte, error) { return goBuild(filepath.Join(repo, c.module), nil, c.bin, c.pkg) }
		if c.cargo {
			build = func() ([]byte, error) { return cargoBuild(repo, c) }
		}
		if out, err := build(); err != nil {
			fmt.Fprintf(os.Stderr, "%s をビルドできない: %v\n%s", c.name, err, out)
			return 1
		}
	}
	hozocBin = hozocOld.bin
	// リポジトリのプラグインと、サンプルの中のプラグイン（tests/samples/<名前>/<plugin_dirs>/<プラグイン>）
	manifests, err := filepath.Glob(filepath.Join(repo, "plugins", "*", "hozo-plugin.toml"))
	if err != nil || len(manifests) == 0 {
		fmt.Fprintln(os.Stderr, "プラグインのマニフェストが見つからない:", err)
		return 1
	}
	inSamples, err := filepath.Glob(filepath.Join(repo, "tests", "samples", "*", "*", "*", "hozo-plugin.toml"))
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	manifests = append(manifests, inSamples...)
	for _, manifest := range manifests {
		dir := filepath.Dir(manifest)
		if _, err := os.Stat(filepath.Join(dir, "main.go")); err != nil {
			continue // 宣言だけのプラグイン（実装がない）
		}
		// マニフェストの wasm は、どれも plugin.wasm（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）
		wasm := []string{"GOOS=wasip1", "GOARCH=wasm", "CGO_ENABLED=0"}
		if out, err := goBuild(dir, wasm, filepath.Join(dir, "plugin.wasm"), "."); err != nil {
			fmt.Fprintf(os.Stderr, "プラグイン %s を WASM にビルドできない: %v\n%s", filepath.Base(dir), err, out)
			return 1
		}
	}
	return m.Run()
}

// goBuild は、ディレクトリ dir（Go のモジュールの中）で、pkg を out にビルドする。
func goBuild(dir string, env []string, out, pkg string) ([]byte, error) {
	cmd := exec.Command("go", "build", "-o", out, pkg)
	cmd.Dir = dir
	cmd.Env = append(append(os.Environ(), "GOWORK=off"), env...)
	return cmd.CombinedOutput()
}

// cargoBuild は、リポジトリのワークスペースのパッケージ c.pkg の実行ファイルをビルドして、c.bin に置く。ビルドの置き場は、
// ワークスペースの target（ほかの cargo の実行と、ビルドの結果を分け合う）。
func cargoBuild(repo string, c *hozocCommand) ([]byte, error) {
	cmd := exec.Command("cargo", "build", "--locked", "-p", c.pkg, "--bin", c.name)
	cmd.Dir = repo
	if out, err := cmd.CombinedOutput(); err != nil {
		return out, err
	}
	built := filepath.Join(repo, "target", "debug", c.name)
	if dir := os.Getenv("CARGO_TARGET_DIR"); dir != "" {
		if !filepath.IsAbs(dir) {
			dir = filepath.Join(repo, dir)
		}
		built = filepath.Join(dir, "debug", c.name)
	}
	content, err := os.ReadFile(built)
	if err != nil {
		return nil, err
	}
	return nil, os.WriteFile(c.bin, content, 0o755)
}

// hozocMainIn は、dir を作業ディレクトリ（hozo.toml を探し始める場所）にして、hozoc の実行ファイルを走らせ、終了コードを返す。
// プラグインの探索が見る、プロジェクトの外の場所（plugins/language/spec/plugin-protocol.hozo「探索」の HOZO_PLUGIN_PATH とホーム）は、渡さない: 使うのは、
// hozo.toml の plugin_dirs のプラグインだけ。
func hozocMainIn(t *testing.T, dir string, args []string, stdout, stderr io.Writer) int {
	t.Helper()
	if hozocBin == "" {
		t.Skip("go がないので、hozoc をビルドできない")
	}
	return hozocRun(hozocBin, dir, []string{"HOZO_PLUGIN_PATH=", "HOZO_CONFIG="}, args, stdout, stderr)
}

// hozocRun は、hozocMainIn の本体: 実行ファイル bin を、環境変数 env（"名前=値"）を足して走らせる。ホームは、空のディレクトリに向ける（ホームのプラグインを、
// 探さない）ので、WASM を機械の言葉に直したものを覚える置き場（HOZO_CACHE_DIR。同「起動」）は、今の値を渡す。走らせられなければ、-1。
func hozocRun(bin, dir string, env []string, args []string, stdout, stderr io.Writer) int {
	if bin == "" {
		fmt.Fprintln(stderr, "go がないので、hozoc をビルドできなかった")
		return -1
	}
	home, err := os.MkdirTemp("", "hozo-tests-home-")
	if err != nil {
		fmt.Fprintln(stderr, err)
		return -1
	}
	defer os.RemoveAll(home)
	base := []string{"HOME=" + home, "USERPROFILE=" + home}
	if os.Getenv("HOZO_CACHE_DIR") == "" {
		if cache, err := os.UserCacheDir(); err == nil {
			base = append(base, "HOZO_CACHE_DIR="+filepath.Join(cache, "hozo"))
		}
	}
	cmd := exec.Command(bin, args...)
	cmd.Dir = dir
	cmd.Env = append(append(os.Environ(), base...), env...)
	cmd.Stdout, cmd.Stderr = stdout, stderr
	err = cmd.Run()
	if exit, ok := err.(*exec.ExitError); ok {
		return exit.ExitCode()
	}
	if err != nil {
		fmt.Fprintf(stderr, "hozoc %s を走らせられない: %v\n", strings.Join(args, " "), err)
		return -1
	}
	return 0
}
