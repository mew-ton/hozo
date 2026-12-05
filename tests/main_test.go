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

// hozocEnv は、テストが走らせる hozoc の実行ファイルを、名指しする環境変数（docs/testing.md「走らせる hozoc」）。空なら、TestMain が、
// 今の実装（main/cmd/hozoc）をビルドして使う。
const hozocEnv = "HOZO_TEST_HOZOC"

// hozocBin は、テストが走らせる hozoc の実行ファイル（TestMain が決める）。このパッケージは、本体（main/）とは別の Go のモジュールで、本体の中
// （main/internal）を import できない: 本体を使うときは、利用者と同じく、実行ファイルを通す（docs/testing.md「テストの置き場」）。
var hozocBin string

// TestMain は、テストの初めに、走らせる hozoc の実行ファイルを決め（hozocEnv。名指しがなければ、本体をビルドする）、このリポジトリの
// プラグインを WASM に、ビルドする
// （docs/testing.md「プラグインの WASM」）。hozoc が起動するのは WASM だけで、WASM はリポジトリに入れない。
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
	if named := os.Getenv(hozocEnv); named != "" {
		if hozocBin, err = filepath.Abs(named); err == nil {
			_, err = os.Stat(hozocBin)
		}
		if err != nil {
			fmt.Fprintf(os.Stderr, "%s の実行ファイルを使えない: %v\n", hozocEnv, err)
			return 1
		}
	} else {
		hozocBin = filepath.Join(tmp, "hozoc")
		if out, err := goBuild(filepath.Join(repo, "main"), nil, hozocBin, "./cmd/hozoc"); err != nil {
			fmt.Fprintf(os.Stderr, "hozoc をビルドできない: %v\n%s", err, out)
			return 1
		}
	}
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
		// マニフェストの wasm は、どれも plugin.wasm（plugins/language/docs/plugin-protocol.md「マニフェスト」）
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

// hozocMainIn は、dir を作業ディレクトリ（hozo.toml を探し始める場所）にして、hozoc の実行ファイルを走らせ、終了コードを返す。
// プラグインの探索が見る、プロジェクトの外の場所（plugins/language/docs/plugin-protocol.md「探索」の HOZO_PLUGIN_PATH とホーム）は、渡さない: 使うのは、
// hozo.toml の plugin_dirs のプラグインだけ。
func hozocMainIn(t *testing.T, dir string, args []string, stdout, stderr io.Writer) int {
	t.Helper()
	if hozocBin == "" {
		t.Skip("go がないので、hozoc をビルドできない")
	}
	return hozocRun(dir, []string{"HOZO_PLUGIN_PATH=", "HOZO_CONFIG="}, args, stdout, stderr)
}

// hozocRun は、hozocMainIn の本体: 環境変数 env（"名前=値"）を足して走らせる。ホームは、空のディレクトリに向ける（ホームのプラグインを、
// 探さない）ので、WASM を機械の言葉に直したものを覚える置き場（HOZO_CACHE_DIR。同「起動」）は、今の値を渡す。走らせられなければ、-1。
func hozocRun(dir string, env []string, args []string, stdout, stderr io.Writer) int {
	if hozocBin == "" {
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
	cmd := exec.Command(hozocBin, args...)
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
