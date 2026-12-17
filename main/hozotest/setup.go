package hozotest

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/app"
	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/fakeplugin"
	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
)

// このファイルは、本体と、プラグインの全部を通すテスト（リポジトリのルートの tests/。CONTRIBUTING.md「テストの置き場」）の、段取りの補助:
// 設定とマニフェストを、今の hozoc と同じ読み方で読み、まだ動かせないトランスパイラの代役を置く。hozoc そのものは、そのテストが、
// 実行ファイルで走らせる（ここには、走らせる口を置かない）。

// 本体が決めている、ファイルと環境変数の名前。
const (
	// ConfigFile は、設定のファイルの名前（main/spec/config.hozo）。
	ConfigFile = config.FileName
	// ManifestFile は、プラグインのマニフェストのファイルの名前（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。
	ManifestFile = hostplugin.ManifestFileName
	// OutputsFile は、出力先ごとの記録のファイルの名前（main/spec/cli.hozo の write）。
	OutputsFile = app.OutputsFile
	// PluginPathEnv は、プラグインを探すディレクトリを渡す環境変数の名前（plugins/language/spec/plugin-protocol.hozo「探索」の 2）。
	PluginPathEnv = hostplugin.PluginPathEnv
	// Protocol は、今の hozoc の版（plugins/language/spec/ir-spec.hozo「版」）。
	Protocol = hostplugin.Protocol
	// StandInWasm は、PlaceStandIn が置く代役の、マニフェストの wasm に書く名前。
	StandInWasm = fakeplugin.WasmFile
)

// Config は、設定（hozo.toml）のうち、段取りに要るもの。
type Config struct {
	// PluginDirs は、[hozo].plugin_dirs（ルートからの相対パス、"/" 区切り）。
	PluginDirs []string
	// Units は、出力の単位（[[emit]]。設定の順）。
	Units []Unit
}

// Unit は、出力の単位一つ。
type Unit struct {
	// Index は、何番目の [[emit]] か（1 始まり）。
	Index int
	// Transpilers は、単位の transpilers（書かれた順）。
	Transpilers []string
	// Out は、単位の out（ルートからの相対パス、"/" 区切り）。
	Out string
}

// LoadConfig は、設定のファイル path を、今の hozoc と同じ読み方で読む。problems は、読めなかった理由（診断ごとに、一行）: 空で
// なければ、今の hozoc は、この設定を、まだ読めず、返した Config の単位は、欠けている。
func LoadConfig(path string) (cfg *Config, problems []string) {
	c, diags := config.Load(path)
	cfg = &Config{}
	if c != nil {
		for _, d := range c.Hozo.PluginDirs {
			cfg.PluginDirs = append(cfg.PluginDirs, config.CleanRel(d))
		}
		for _, u := range c.Units {
			cfg.Units = append(cfg.Units, Unit{Index: u.Index, Transpilers: append([]string(nil), u.Transpilers...), Out: config.CleanRel(u.Out)})
		}
	}
	return cfg, lines(diags)
}

// Manifest は、プラグインのマニフェスト（hozo-plugin.toml）のうち、段取りに要るもの。
type Manifest struct {
	// Wasm は、プラグインの WASM のファイルのパス（マニフェストのディレクトリからの相対を、解いたもの）。
	Wasm string
	// Transpilers は、提供するトランスパイラ（マニフェストの順）。
	Transpilers []Transpiler
}

// Transpiler は、プラグインが提供するトランスパイラ一つ。
type Transpiler struct {
	Name     string
	Language string
	// Base は、基底か（requires を持たない。main/spec/config.hozo「基底と相乗り」）。
	Base bool
}

// LoadManifest は、マニフェスト path を、今の hozoc と同じ読み方で読む。problems が空でなければ、今の hozoc は、このプラグインを
// 使えない（読めないか、protocol が合わない）: そのとき、Manifest は nil のことがある。
func LoadManifest(path string) (m *Manifest, problems []string) {
	loaded, diags := hostplugin.LoadManifest(path)
	if loaded == nil {
		return nil, lines(diags)
	}
	m = &Manifest{Wasm: loaded.WasmPath(filepath.Dir(path))}
	for i := range loaded.Transpilers {
		tr := &loaded.Transpilers[i]
		m.Transpilers = append(m.Transpilers, Transpiler{Name: tr.Name, Language: tr.Language, Base: tr.IsBase()})
	}
	return m, lines(diags)
}

// PlaceStandIn は、path に、代役のプラグインの WASM を置く: 頼まれたトランスパイラごとに、ファイルも warning も返さない答えを返す。
// まだ実装のないトランスパイラの代わりに使う（tests/samples/README.md「飛ばす条件」）。
func PlaceStandIn(t testing.TB, path string) {
	t.Helper()
	fakeplugin.Place(t, path)
}

// PlaceStandInPlugin は、ディレクトリ dir（プラグインを探すディレクトリ）に、トランスパイラ name だけを提供する、代役のプラグインを
// 作る: マニフェストと、代役の WASM（PlaceStandIn）。語彙も seams も持たない。requires が空なら、基底（言語 language を定める）で、
// 空でなければ、その基底に相乗りする。プラグインそのものが、まだないトランスパイラの代わりに使う（tests/samples/README.md「飛ばす条件」）。
func PlaceStandInPlugin(t testing.TB, dir, name, language string, requires []string) {
	t.Helper()
	manifest := fmt.Sprintf("# テストが置いた代役（tests/samples/README.md「飛ばす条件」）。ファイルを返さない\nname = %q\nwasm = %q\nprotocol = %q\n\n[[transpiler]]\nname = %q\nlanguage = %q\n",
		name, StandInWasm, Protocol, name, language)
	if len(requires) > 0 { // requires を持たないトランスパイラは、基底
		quoted := make([]string, len(requires))
		for i, r := range requires {
			quoted[i] = fmt.Sprintf("%q", r)
		}
		manifest += fmt.Sprintf("requires = [%s]\n", strings.Join(quoted, ", "))
	}
	p := filepath.Join(dir, name, ManifestFile)
	if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(p, []byte(manifest), 0o644); err != nil {
		t.Fatal(err)
	}
	PlaceStandIn(t, filepath.Join(filepath.Dir(p), StandInWasm))
}

// lines は、診断を、理由として読める一行ずつにする。
func lines(diags []diag.Diagnostic) []string {
	var out []string
	for _, d := range diags {
		out = append(out, d.Code+": "+strings.Join(strings.Fields(d.Message), " "))
	}
	return out
}
