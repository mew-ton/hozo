// Package hozotest は、プラグインの統合テストの補助（docs/testing.md「プラグインの統合テスト」、main/docs/packages.md「`main/hozotest`（外へ出す）」）:
// 小さなプロジェクト（hozo.toml と .hozo）を、hozoc と同じに解析して、hozoc がプラグインに渡すのと同じ入力を返す。プラグインは、
// 起動しない。プラグインのテストは、これを import して、自分の出力の関数を、テストのコードの中で呼ぶ（hozoc の実行ファイルを通さない）。
//
// 本体が外へ出す、ただ一つのパッケージ。import してよいのは、テストのファイルだけ（docs/packages.md「依存の向き」）。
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

// Options は、解析の入力のうち、プロジェクトのディレクトリの外から決めるもの。
type Options struct {
	// PluginDirs は、プロジェクトの hozo.toml の plugin_dirs のほかに、プラグインを探すディレクトリ（環境変数 HOZO_PLUGIN_PATH と同じ。
	// plugins/language/docs/plugin-protocol.md「探索」の 2）。ホームのプラグインは、探さない。プラグインは、マニフェストと語彙を読むだけで、起動しない。
	PluginDirs []string
	// Vocabularies は、Spec が足す設定の [hozo].vocabularies（main/docs/vocab.md「読み込み」）: 仕様が使う語彙を配るプラグインの名前。
	// Views は、使わない（プロジェクトの hozo.toml が、言う）。
	Vocabularies []string
	// Sources は、Spec が読む、dir の直下のファイルの名前。空なら、直下の .hozo のすべて。同じディレクトリに、読めない .hozo（語彙のファイル。
	// 語彙の名前空間は、仕様からは足せない: RES_REQ8）があるときに、読むものを選ぶ（語彙のプラグインの、自分の要求 spec/requirements.hozo）。
	// Views は、使わない（プロジェクトの hozo.toml が、言う）。
	Sources []string
}

// Views は、ディレクトリ dir のプロジェクト（hozo.toml と .hozo）を解析して、hozoc がトランスパイラに渡すのと同じ View の列を返す
// （plugins/language/docs/ir.md「その名前空間から見た IR」）。並びは、単位の順、その中は名前空間の辞書順。仕様が検査を通らなければ、t を落とす
// （プラグインが返す診断の条件は、hozoc の検査を通る仕様で書く）。単位が一つもなければ、落とす。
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

// Spec は、ディレクトリ dir の直下の .hozo（opts.Sources があれば、その名前のファイルだけ）を、単位のないプロジェクトとして解析して、hozoc が語彙のプラグインに渡すのと同じ仕様を返す
// （plugins/language/docs/plugin-protocol.md「read」の spec）。dir の hozo.toml は、読まない: 語彙の決まりは、単位に依らないので、設定は、語彙を読むこと
// （opts.Vocabularies）だけを言う。仕様が検査を通らなければ、t を落とす。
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
	// 親のディレクトリの hozo.toml を拾わないように、一時ディレクトリに写して読む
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

// load は、root のプロジェクトを、プラグインを起動せずに解析する。error があれば、t を落とす。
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
