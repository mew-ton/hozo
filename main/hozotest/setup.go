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

// 本体が規定するファイル名・環境変数名・プロトコル版。
const (
	ConfigFile    = config.FileName
	ManifestFile  = hostplugin.ManifestFileName
	OutputsFile   = app.OutputsFile
	PluginPathEnv = hostplugin.PluginPathEnv
	Protocol      = hostplugin.Protocol
	StandInWasm   = fakeplugin.WasmFile
)

// Config は hozo.toml の読み込み結果のうちテスト準備に必要な項目。
type Config struct {
	PluginDirs []string
	Units      []Unit
}

// Unit は [[emit]] の 1 単位（Index は 1 始まり）。
type Unit struct {
	Index       int
	Transpilers []string
	Out         string
}

// LoadConfig は hozo.toml を読み込み、設定診断があれば problems に返す。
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

// Manifest は hozo-plugin.toml の読み込み結果のうちテスト準備に必要な項目。
type Manifest struct {
	Wasm        string
	Transpilers []Transpiler
}

// Transpiler はマニフェストが提供するトランスパイラ 1 件。
type Transpiler struct {
	Name     string
	Language string
	Base     bool
}

// LoadManifest は hozo-plugin.toml を読み込み、診断があれば problems に返す。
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

// PlaceStandIn はファイルも warning も返さないスタブプラグイン WASM を path に配置する。
func PlaceStandIn(t testing.TB, path string) {
	t.Helper()
	fakeplugin.Place(t, path)
}

// PlaceStandInPlugin は dir 配下にスタブプラグイン（マニフェスト + WASM）を作成する。
// requires が空なら基底トランスパイラとして登録する。
func PlaceStandInPlugin(t testing.TB, dir, name, language string, requires []string) {
	t.Helper()
	manifest := fmt.Sprintf("# テストが置いた代役（tests/samples/README.md「飛ばす条件」）。ファイルを返さない\nname = %q\nwasm = %q\nprotocol = %q\n\n[[transpiler]]\nname = %q\nlanguage = %q\n",
		name, StandInWasm, Protocol, name, language)
	if len(requires) > 0 {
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

func lines(diags []diag.Diagnostic) []string {
	var out []string
	for _, d := range diags {
		out = append(out, d.Code+": "+strings.Join(strings.Fields(d.Message), " "))
	}
	return out
}
