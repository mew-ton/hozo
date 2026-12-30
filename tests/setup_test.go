package tests

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"strings"
	"testing"

	"github.com/BurntSushi/toml"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const (
	configFile    = "hozo.toml"
	manifestFile  = "hozo-plugin.toml"
	outputsFile   = ".hozoc-outputs.json"
	pluginPathVar = "HOZO_PLUGIN_PATH"
	standInWasm   = "plugin.wasm"
)

// standInBin は、TestMain がビルドした、代役の WASM（tests/standin）。
var standInBin string

// projectConfig は hozo.toml のうち、サンプルのテストが使う項目。
type projectConfig struct {
	PluginDirs []string
	Units      []projectUnit
}

// projectUnit は [[emit]] の 1 単位（Index は 1 始まり）。
type projectUnit struct {
	Index       int
	Transpilers []string
	Out         string
}

// cleanRel は、プロジェクトのルートからの相対パスを、"/" 区切りの、整えた形にする（ルートは空）。
func cleanRel(p string) string {
	p = strings.TrimPrefix(path.Clean(filepath.ToSlash(p)), "/")
	if p == "." {
		return ""
	}
	return p
}

// loadConfig は hozo.toml を読む。TOML として読めなければ problems に返す。
func loadConfig(file string) (cfg *projectConfig, problems []string) {
	var raw struct {
		Hozo struct {
			PluginDirs []string `toml:"plugin_dirs"`
		} `toml:"hozo"`
		Emit []struct {
			Transpilers []string `toml:"transpilers"`
			Out         string   `toml:"out"`
		} `toml:"emit"`
	}
	cfg = &projectConfig{}
	if _, err := toml.DecodeFile(file, &raw); err != nil {
		return cfg, []string{err.Error()}
	}
	for _, d := range raw.Hozo.PluginDirs {
		cfg.PluginDirs = append(cfg.PluginDirs, cleanRel(d))
	}
	for i, u := range raw.Emit {
		cfg.Units = append(cfg.Units, projectUnit{Index: i + 1, Transpilers: u.Transpilers, Out: cleanRel(u.Out)})
	}
	return cfg, nil
}

// pluginManifest は hozo-plugin.toml のうち、サンプルのテストが使う項目。
type pluginManifest struct {
	Wasm        string
	Transpilers []manifestTranspiler
}

type manifestTranspiler struct {
	Name     string
	Language string
	Base     bool
}

// loadManifest は hozo-plugin.toml を読む。TOML として読めないか、protocol が今の IR の版でなければ、problems に返す。
func loadManifest(file string) (m *pluginManifest, problems []string) {
	var raw struct {
		Wasm       string `toml:"wasm"`
		Protocol   string `toml:"protocol"`
		Transpiler []struct {
			Name     string   `toml:"name"`
			Language string   `toml:"language"`
			Requires []string `toml:"requires"`
		} `toml:"transpiler"`
	}
	if _, err := toml.DecodeFile(file, &raw); err != nil {
		return nil, []string{err.Error()}
	}
	if raw.Protocol != ir.Version {
		problems = append(problems, fmt.Sprintf("MAN_REQ1: protocol が %q（今の版は %q）", raw.Protocol, ir.Version))
	}
	m = &pluginManifest{Wasm: filepath.Join(filepath.Dir(file), filepath.FromSlash(raw.Wasm))}
	for _, tr := range raw.Transpiler {
		m.Transpilers = append(m.Transpilers, manifestTranspiler{Name: tr.Name, Language: tr.Language, Base: len(tr.Requires) == 0})
	}
	return m, problems
}

func placeStandIn(t testing.TB, file string) {
	t.Helper()
	data, err := os.ReadFile(standInBin)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, data, 0o644); err != nil {
		t.Fatal(err)
	}
}

// placeStandInPlugin は dir の下に、代役のプラグイン（マニフェストと WASM）を作る。requires が空なら、基底。
func placeStandInPlugin(t testing.TB, dir, name, language string, requires []string) {
	t.Helper()
	manifest := fmt.Sprintf("# テストが置いた代役（tests/samples/README.md「飛ばす条件」）。ファイルを返さない\nname = %q\nwasm = %q\nprotocol = %q\n\n[[transpiler]]\nname = %q\nlanguage = %q\n",
		name, standInWasm, ir.Version, name, language)
	if len(requires) > 0 {
		quoted := make([]string, len(requires))
		for i, r := range requires {
			quoted[i] = fmt.Sprintf("%q", r)
		}
		manifest += fmt.Sprintf("requires = [%s]\n", strings.Join(quoted, ", "))
	}
	p := filepath.Join(dir, name, manifestFile)
	if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(p, []byte(manifest), 0o644); err != nil {
		t.Fatal(err)
	}
	placeStandIn(t, filepath.Join(filepath.Dir(p), standInWasm))
}

// TestLoadManifest は、本物のマニフェストを読めることを確かめる: ここが読めないと、サンプルのテストは、落ちずに飛ぶ。
func TestLoadManifest(t *testing.T) {
	dir := filepath.Join(repoPlugins(t), "go-http-server")
	m, problems := loadManifest(filepath.Join(dir, manifestFile))
	if len(problems) > 0 {
		t.Fatalf("problems = %v", problems)
	}
	if want := filepath.Join(dir, standInWasm); m.Wasm != want {
		t.Errorf("Wasm = %q、want %q", m.Wasm, want)
	}
	if len(m.Transpilers) != 1 || m.Transpilers[0] != (manifestTranspiler{Name: "go-http-server", Language: "go"}) {
		t.Errorf("Transpilers = %+v", m.Transpilers)
	}
}
