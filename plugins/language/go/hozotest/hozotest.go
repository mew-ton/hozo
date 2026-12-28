// Package hozotest はプラグインのテスト向けに、hozoc がプラグインへ渡すのと同じ IR を提供する。
// テストファイルからのみ import すること。
package hozotest

import (
	"bytes"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"sync"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Options は解析時の追加設定。
type Options struct {
	// PluginDirs は hozo.toml の plugin_dirs に加えて探索するプラグインディレクトリ。
	// ホーム配下は探索せず、マニフェストと語彙の読み込みのみ行う（プラグインは起動しない）。
	PluginDirs []string
	// Vocabularies は Spec で読み込む語彙プラグイン名（Views では無視される）。
	Vocabularies []string
	// Sources は Spec で読み込む dir 直下のファイル名（空なら *.hozo すべて。Views では無視される）。
	// 語彙定義ファイルと同居するディレクトリで RES_REQ8 を避けて対象を絞るために使う。
	Sources []string
}

// Views は dir のプロジェクトを解析し、各単位の View を単位順・名前空間辞書順で返す。
func Views(t testing.TB, dir string, opts Options) []*ir.View {
	t.Helper()
	spec, outputs := load(t, dir, opts)
	if len(outputs) == 0 {
		t.Fatalf("%s: View が一つもない（hozo.toml に単位がない）", dir)
	}
	sort.SliceStable(outputs, func(i, j int) bool {
		a, b := &outputs[i], &outputs[j]
		return a.Config.Index < b.Config.Index || a.Config.Index == b.Config.Index && a.Viewer < b.Viewer
	})
	views := make([]*ir.View, len(outputs))
	for i := range outputs {
		views[i] = spec.View(&outputs[i])
	}
	return views
}

// Spec は dir 直下の .hozo を単位なしのプロジェクトとして解析し IR を返す。
// 親ディレクトリの hozo.toml を拾わないよう一時ディレクトリへ複製して読み込む。
func Spec(t testing.TB, dir string, opts Options) *ir.Spec {
	t.Helper()
	sources, err := filepath.Glob(filepath.Join(dir, "*.hozo"))
	if err != nil || len(sources) == 0 {
		t.Fatalf("%s に .hozo がない（%v）", dir, err)
	}
	if len(opts.Sources) > 0 {
		sources = sources[:0]
		for _, name := range opts.Sources {
			sources = append(sources, filepath.Join(dir, name))
		}
	}
	root := t.TempDir()
	for _, src := range sources {
		data, err := os.ReadFile(src)
		if err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(root, filepath.Base(src)), data, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	quoted := make([]string, len(opts.Vocabularies))
	for i, name := range opts.Vocabularies {
		quoted[i] = `"` + name + `"`
	}
	config := "[hozo]\nsources = [\"*.hozo\"]\nvocabularies = [" + strings.Join(quoted, ", ") + "]\n"
	if err := os.WriteFile(filepath.Join(root, "hozo.toml"), []byte(config), 0o644); err != nil {
		t.Fatal(err)
	}
	spec, _ := load(t, root, opts)
	return spec
}

var (
	built    sync.Once
	tool     string
	buildErr string
)

// dumper は、IR を JSON で書き出す道具（hozoc のクレートの example `ir`）をビルドして、その場所を返す。
func dumper(t testing.TB) string {
	t.Helper()
	built.Do(func() {
		// テストの作業ディレクトリは、サンプルのように、別の Cargo.toml の下のことがある
		_, here, _, _ := runtime.Caller(0)
		repo := filepath.Join(filepath.Dir(here), "..", "..", "..", "..")
		if out, err := exec.Command("cargo", "build", "--quiet", "--locked", "--manifest-path", filepath.Join(repo, "Cargo.toml"), "-p", "hozoc", "--example", "ir").CombinedOutput(); err != nil {
			buildErr = "cargo build: " + err.Error() + "\n" + string(out)
			return
		}
		tool = filepath.Join(repo, "target", "debug", "examples", "ir")
	})
	if buildErr != "" {
		t.Fatal(buildErr)
	}
	return tool
}

func load(t testing.TB, root string, opts Options) (*ir.Spec, []ir.OutputView) {
	t.Helper()
	dirs := make([]string, len(opts.PluginDirs))
	for i, d := range opts.PluginDirs {
		abs, err := filepath.Abs(d)
		if err != nil {
			t.Fatal(err)
		}
		dirs[i] = abs
	}
	home := t.TempDir()
	cmd := exec.Command(dumper(t))
	cmd.Dir = root
	cmd.Env = append(os.Environ(), "HOME="+home, "USERPROFILE="+home, "HOZO_PLUGIN_PATH="+strings.Join(dirs, string(filepath.ListSeparator)))
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	if err := cmd.Run(); err != nil {
		t.Fatalf("%s: 仕様が検査を通らない（%v）:\n%s", root, err, stderr.String())
	}
	var dumped struct {
		Spec  *ir.Spec        `json:"spec"`
		Views []ir.OutputView `json:"views"`
	}
	if err := ir.Unmarshal(stdout.Bytes(), &dumped); err != nil {
		t.Fatalf("%s: IR を読めない: %v", root, err)
	}
	return dumped.Spec, dumped.Views
}
