// Package hozotest はプラグイン統合テスト向けに hozoc と同じ解析結果（IR）を提供する。
// テストファイルからのみ import すること。
package hozotest

import (
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/project"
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
	p := load(t, dir, opts)
	var out []*ir.View
	for _, views := range p.Views() {
		names := make([]string, 0, len(views))
		for ns := range views {
			names = append(names, ns)
		}
		sort.Strings(names)
		for _, ns := range names {
			out = append(out, views[ns])
		}
	}
	if len(out) == 0 {
		t.Fatalf("%s: View が一つもない（hozo.toml に単位がない）", dir)
	}
	return out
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
	return load(t, root, opts).Spec()
}

func load(t testing.TB, root string, opts Options) *project.Project {
	t.Helper()
	dirs := make([]string, len(opts.PluginDirs))
	for i, d := range opts.PluginDirs {
		abs, err := filepath.Abs(d)
		if err != nil {
			t.Fatal(err)
		}
		dirs[i] = abs
	}
	p := project.LoadWith(project.Options{Root: root, PluginPath: strings.Join(dirs, string(filepath.ListSeparator)), NoPlugins: true})
	if n, _ := diag.Count(p.Diags); n > 0 {
		var b strings.Builder
		for _, d := range p.Diags {
			if d.Severity == diag.Error {
				b.WriteString("\n  " + d.Code + ": " + d.Message)
			}
		}
		t.Fatalf("%s: 仕様が検査を通らない:%s", root, b.String())
	}
	return p
}
