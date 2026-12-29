package plugin

import (
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
)

// plugins/language/spec/plugin-protocol.hozo「マニフェスト」の形（protocol は hozoc のもの）。
const exampleManifest = `
name     = "react-router"
wasm     = "dist/plugin.wasm"
protocol = "0.43"

vocabulary = ["vocab/page.hozo"]

[[transpiler]]
name        = "react-router"
language    = "ts"
requires    = ["ts", "ts-valid", "http"]
unsupported = []
seams       = ["rate.limited"]
interprets  = ["browser.page.route", "browser.page.dialog"]

[transpiler.language_options]
fills = ["validate"]
level = 2

[read]
namespaces = ["page"]

[import]
formats = []

[coverage]
enabled = true
`

// plugins/go-cli/hozo-plugin.toml。
const goCLIManifest = `
name     = "go-cli"
wasm     = "plugin.wasm"
protocol = "0.43"

[[transpiler]]
name     = "go-cli"
language = "go"
`

// base は name = "x" の最小のマニフェスト（protocol は hozoc のもの）。後ろにテーブルを足して使う。
const base = "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"0.43\"\n"

func writeManifest(t *testing.T, dir, content string) string {
	t.Helper()
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	p := filepath.Join(dir, ManifestFileName)
	if err := os.WriteFile(p, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
	return p
}

func codes(diags []diag.Diagnostic) []string {
	var out []string
	for _, d := range diags {
		out = append(out, d.Code)
	}
	sort.Strings(out)
	return out
}

func TestLoadManifestExample(t *testing.T) {
	p := writeManifest(t, t.TempDir(), exampleManifest)
	m, diags := LoadManifest(p)
	if len(diags) != 0 {
		t.Fatalf("diags = %+v", diags)
	}
	want := &Manifest{
		Name: "react-router", Wasm: "dist/plugin.wasm", Protocol: "0.43",
		Vocabulary: []string{"vocab/page.hozo"},
		Contracts:  []string{},
		Transpilers: []Transpiler{{Name: "react-router", Language: "ts", Requires: []string{"ts", "ts-valid", "http"}, Unsupported: []string{}, Seams: []string{"rate.limited"}, Interprets: []string{"browser.page.route", "browser.page.dialog"}, RequiresPlugins: []string{},
			LanguageOptions: map[string]any{"fills": []any{"validate"}, "level": int64(2)}}},
		Read:     Read{Namespaces: []string{"page"}},
		Import:   Import{Formats: []string{}},
		Coverage: Coverage{Enabled: true},
	}
	if !reflect.DeepEqual(m, want) {
		t.Errorf("got %+v\nwant %+v", m, want)
	}
	if !m.HasEmit() || m.HasImport() {
		t.Error("HasEmit/HasImport")
	}
	if tr := m.Transpiler("react-router"); tr == nil || tr.Language != "ts" || tr.IsBase() || m.Transpiler("nope") != nil {
		t.Errorf("Transpiler: %+v", tr)
	}
}

func TestLoadManifestGoCLI(t *testing.T) {
	m, diags := LoadManifest(writeManifest(t, t.TempDir(), goCLIManifest))
	if len(diags) != 0 {
		t.Fatalf("diags = %+v", diags)
	}
	if m.Name != "go-cli" || m.Wasm != "plugin.wasm" {
		t.Errorf("%+v", m)
	}
	// requires に、トランスパイラへの依存がなければ基底（plugins/language/spec/config.hozo「基底と相乗り」）。省いた requires / unsupported / seams / interprets は []
	if !reflect.DeepEqual(m.Transpilers, []Transpiler{{Name: "go-cli", Language: "go", Requires: []string{}, Unsupported: []string{}, Seams: []string{}, Interprets: []string{}, RequiresPlugins: []string{}}}) || !m.Transpilers[0].IsBase() {
		t.Errorf("transpilers = %+v", m.Transpilers)
	}
	// 省いた [coverage] は enabled = false
	if m.Coverage.Enabled || len(m.Vocabulary) != 0 || m.Vocabulary == nil || m.HasImport() || m.HasRead() {
		t.Errorf("%+v", m)
	}
}

// リポジトリの plugins/go-cli のマニフェストが読めて、plugins/go-cli/hozo-plugin.tomlのとおりであること。
func TestLoadManifestRepoGoCLI(t *testing.T) {
	m, diags := LoadManifest(filepath.Join("..", "..", "..", "plugins", "go-cli", ManifestFileName))
	if len(diags) != 0 || m == nil {
		t.Fatalf("m=%+v diags=%+v", m, diags)
	}
	if tr := m.Transpiler("go-cli"); tr == nil || tr.Language != "go" || len(m.Transpilers) != 1 || len(m.Vocabulary) != 0 {
		t.Errorf("%+v", m)
	}
}

// plugins/language/spec/plugin-protocol.hozo「マニフェスト」の wasm: マニフェストのディレクトリからの相対パス。整えて持つ。
func TestLoadManifestWasm(t *testing.T) {
	m, diags := LoadManifest(writeManifest(t, t.TempDir(), "name = \"x\"\nwasm = \"./bin/../bin/x.wasm\"\nprotocol = \"0.43\"\n"))
	if len(diags) != 0 || m.Wasm != "bin/x.wasm" || m.HasEmit() {
		t.Errorf("m=%+v diags=%+v", m, diags)
	}
	dir := filepath.Join(string(filepath.Separator), "plugins", "x")
	if got, want := m.WasmPath(dir), filepath.Join(dir, "bin", "x.wasm"); got != want {
		t.Errorf("WasmPath = %q, want %q", got, want)
	}
}

// plugins/language/spec/plugin-protocol.hozo「診断」の MAN_REQ5: なくした書き方 command があれば、wasm に書き直すことを示す。wasm も書いてあっても、同じ。
func TestLoadManifestCommandIsGone(t *testing.T) {
	for _, body := range []string{
		"name = \"x\"\ncommand = [\"go\", \"run\", \"example.com/x\"]\nprotocol = \"0.43\"\n",
		"name = \"x\"\ncommand = \"hozoc-plugin-x\"\nprotocol = \"0.43\"\n",
		"name = \"x\"\ncommand = \"hozoc-plugin-x\"\nwasm = \"plugin.wasm\"\nprotocol = \"0.43\"\n",
	} {
		m, diags := LoadManifest(writeManifest(t, t.TempDir(), body))
		var man6 []diag.Diagnostic
		for _, d := range diags {
			if d.Code == "MAN_REQ5" {
				man6 = append(man6, d)
			}
		}
		if m != nil || len(man6) != 1 || man6[0].Severity != diag.Error || !strings.Contains(man6[0].Message, "wasm = ") {
			t.Errorf("%q: m=%+v diags=%+v", body, m, diags)
		}
	}
}

// 一つのプラグインが複数の、言語の違うトランスパイラを提供できる（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。
func TestLoadManifestTranspilers(t *testing.T) {
	m, diags := LoadManifest(writeManifest(t, t.TempDir(), base+
		"[[transpiler]]\nname = \"a\"\nlanguage = \"go\"\nunsupported = [\"http.retry\"]\n"+
		"[[transpiler]]\nname = \"b\"\nlanguage = \"ts\"\n"))
	if len(diags) != 0 {
		t.Fatalf("diags = %+v", diags)
	}
	want := []Transpiler{{Name: "a", Language: "go", Requires: []string{}, Unsupported: []string{"http.retry"}, Seams: []string{}, Interprets: []string{}, RequiresPlugins: []string{}},
		{Name: "b", Language: "ts", Requires: []string{}, Unsupported: []string{}, Seams: []string{}, Interprets: []string{}, RequiresPlugins: []string{}}}
	if !reflect.DeepEqual(m.Transpilers, want) {
		t.Errorf("transpilers = %+v", m.Transpilers)
	}
}

// plugins/language/spec/plugin-protocol.hozo「診断」の MAN_REQ1 / MAN_REQ3。
func TestLoadManifestDiagnostics(t *testing.T) {
	tr := "[[transpiler]]\nname = \"t\"\nlanguage = \"go\"\n"
	cases := []struct {
		name    string
		toml    string
		want    []string
		nilMani bool
	}{
		{"bad toml", "name = \n", []string{"MAN_REQ3"}, true},
		{"unknown key", base + "foo = 1\n", []string{"MAN_REQ3"}, true},
		{"unknown transpiler key", base + tr + "foo = 1\n", []string{"MAN_REQ3"}, true},
		{"unknown table", base + "[extra]\na = 1\n", []string{"MAN_REQ3"}, true},
		// wasm は、起動される口（[[transpiler]]、[read]、[import]）を持つマニフェストに、要る。語彙を配るだけなら、省ける
		{"no wasm (vocabulary only)", "name = \"x\"\nprotocol = \"0.43\"\nvocabulary = [\"v.hozo\"]\n", nil, false},
		{"no wasm with transpiler", "name = \"x\"\nprotocol = \"0.43\"\n[[transpiler]]\nname = \"t\"\nlanguage = \"go\"\n", []string{"MAN_REQ3"}, true},
		{"no wasm with read", "name = \"x\"\nprotocol = \"0.43\"\n[read]\nnamespaces = [\"v\"]\n", []string{"MAN_REQ3"}, true},
		{"empty wasm", "name = \"x\"\nwasm = \"\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"wasm is an array", "name = \"x\"\nwasm = [\"x.wasm\"]\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"wasm wrong type", "name = \"x\"\nwasm = 1\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"absolute wasm", "name = \"x\"\nwasm = \"/usr/lib/x.wasm\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"wasm outside the directory", "name = \"x\"\nwasm = \"../x.wasm\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"wasm outside the directory, hidden", "name = \"x\"\nwasm = \"bin/../../x.wasm\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"wasm is the directory", "name = \"x\"\nwasm = \".\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		{"command (MAN_REQ5) and no wasm", "name = \"x\"\ncommand = \"x\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ5"}, true},
		{"no name", "wasm = \"x.wasm\"\nprotocol = \"0.43\"\n", []string{"MAN_REQ3"}, true},
		// 版 0.22 でなくした [check]（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）は、知らないキー
		{"removed check table", base + "\n[check]\nenabled = true\n", []string{"MAN_REQ3"}, true},
		{"unsupported wrong type", base + tr + "unsupported = \"a\"\n", []string{"MAN_REQ3"}, true},
		// 言語を持つのはトランスパイラ。トップレベルの language と [emit]（設計書 §4.6 の decorate / entry / stop を含む）は知らないキー
		{"top-level language is unknown", base + "language = \"go\"\n", []string{"MAN_REQ3"}, true},
		{"emit table is unknown", base + "[emit]\nunsupported = []\n", []string{"MAN_REQ3"}, true},
		{"entry is unknown", base + tr + "entry = [\"cli.command\"]\n", []string{"MAN_REQ3"}, true},
		// [[transpiler]] の誤り
		{"transpiler without name", base + "[[transpiler]]\nlanguage = \"go\"\n", []string{"MAN_REQ3"}, true},
		{"transpiler without language", base + "[[transpiler]]\nname = \"t\"\n", []string{"MAN_REQ3"}, true},
		{"transpiler language empty", base + "[[transpiler]]\nname = \"t\"\nlanguage = \"\"\n", []string{"MAN_REQ3"}, true},
		// 言語の名前は基底が決める。hozoc は一覧を持たない（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）
		{"any language name", base + "[[transpiler]]\nname = \"t\"\nlanguage = \"rust\"\n", nil, false},
		// requires（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）: 自分の名前、同じ名前が二度、文字列の配列でない
		{"requires", base + tr + "requires = [\"go\", \"go-valid\"]\n", nil, false},
		{"requires itself", base + tr + "requires = [\"go\", \"t\"]\n", []string{"MAN_REQ3"}, true},
		{"requires twice", base + tr + "requires = [\"go\", \"go\"]\n", []string{"MAN_REQ3"}, true},
		{"requires wrong type", base + tr + "requires = \"go\"\n", []string{"MAN_REQ3"}, true},
		{"requires element wrong type", base + tr + "requires = [1]\n", []string{"MAN_REQ3"}, true},
		{"requires empty string", base + tr + "requires = [\"\"]\n", []string{"MAN_REQ3"}, true},
		// requires_vocabulary は、なくした鍵（MAN_REQ6。依存するプラグインの名前も、requires に書く）
		{"requires_vocabulary", base + tr + "requires_vocabulary = [\"http\"]\n", []string{"MAN_REQ6"}, true},
		// [read]（語彙のプラグイン）: namespaces は、一つ以上。空の文字列、同じ名前が二度、文字列の配列でない
		{"read", base + "[read]\nnamespaces = [\"http\"]\n", nil, false},
		{"read and transpiler", base + tr + "[read]\nnamespaces = [\"http\", \"db\"]\n", nil, false},
		{"read without namespaces", base + "[read]\n", []string{"MAN_REQ3"}, true},
		{"read with no namespace", base + "[read]\nnamespaces = []\n", []string{"MAN_REQ3"}, true},
		{"read empty string", base + "[read]\nnamespaces = [\"\"]\n", []string{"MAN_REQ3"}, true},
		{"read twice", base + "[read]\nnamespaces = [\"http\", \"http\"]\n", []string{"MAN_REQ3"}, true},
		{"read wrong type", base + "[read]\nnamespaces = \"http\"\n", []string{"MAN_REQ3"}, true},
		{"read unknown key", base + "[read]\nnamespaces = [\"http\"]\ndecorators = []\n", []string{"MAN_REQ3"}, true},
		// seams: 空の文字列、同じ FQN が二度、文字列の配列でない。基底も書ける
		{"seams", base + tr + "seams = [\"rate.limited\", \"trace.span\"]\n", nil, false},
		{"seams empty string", base + tr + "seams = [\"\"]\n", []string{"MAN_REQ3"}, true},
		{"seams twice", base + tr + "seams = [\"rate.limited\", \"rate.limited\"]\n", []string{"MAN_REQ3"}, true},
		{"seams wrong type", base + tr + "seams = \"rate.limited\"\n", []string{"MAN_REQ3"}, true},
		// interprets: 解釈するデコレータの FQN（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）
		{"interprets", base + tr + "interprets = [\"http.get\", \"http.post\"]\n", nil, false},
		{"interprets and seams", base + tr + "seams = [\"rate.limited\"]\ninterprets = [\"http.get\"]\n", nil, false},
		{"interprets empty string", base + tr + "interprets = [\"\"]\n", []string{"MAN_REQ3"}, true},
		{"interprets twice", base + tr + "interprets = [\"http.get\", \"http.get\"]\n", []string{"MAN_REQ3"}, true},
		{"interprets wrong type", base + tr + "interprets = \"http.get\"\n", []string{"MAN_REQ3"}, true},
		// language_options: 表なら、中身は確かめない（基底が読む。plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。表でなければ MAN_REQ3
		{"language_options", base + tr + "\n[transpiler.language_options]\nfills = [\"validate\"]\nother = { x = 1 }\n", nil, false},
		{"language_options empty", base + tr + "\n[transpiler.language_options]\n", nil, false},
		{"language_options wrong type", base + tr + "language_options = \"validate\"\n", []string{"MAN_REQ3"}, true},
		{"language_options array", base + tr + "language_options = [\"validate\"]\n", []string{"MAN_REQ3"}, true},
		{"interprets overlaps seams", base + tr + "seams = [\"rate.limited\"]\ninterprets = [\"rate.limited\"]\n", []string{"MAN_REQ3"}, true},
		{"transpiler twice", base + tr + tr, []string{"MAN_REQ3"}, true},
		{"transpiler is a table", base + "[transpiler]\nname = \"t\"\nlanguage = \"go\"\n", []string{"MAN_REQ3"}, true},
		// トランスパイラはなくてもよい（emit を持たない）
		{"no transpiler", base, nil, false},
		{"one transpiler", base + tr, nil, false},
		{"MAN_REQ1", "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"0.1\"\n", []string{"MAN_REQ1"}, false},
		{"MAN_REQ1 missing protocol", "name = \"x\"\nwasm = \"x.wasm\"\n", []string{"MAN_REQ1"}, false},
		{"MAN_REQ1 with transpiler", "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"9\"\n" + tr, []string{"MAN_REQ1"}, false},
		// 版の合わせ方（plugins/language/spec/plugin-protocol.hozo「版の合わせ方」。hozoc は 0.43 で、0.x の間は、ぴったり同じ版だけ）: 小さい版が違う、大きい版が違う、は MAN_REQ1
		{"MAN_REQ1 newer minor", "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"0.44\"\n", []string{"MAN_REQ1"}, false},
		{"MAN_REQ1 older minor", "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"0.23\"\n", []string{"MAN_REQ1"}, false},
		{"MAN_REQ1 newer major", "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"1.0\"\n", []string{"MAN_REQ1"}, false},
		{"MAN_REQ1 not a version", "name = \"x\"\nwasm = \"x.wasm\"\nprotocol = \"0.43.0\"\n", []string{"MAN_REQ1"}, false},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			p := writeManifest(t, t.TempDir(), c.toml)
			m, diags := LoadManifest(p)
			if got := codes(diags); !reflect.DeepEqual(got, c.want) {
				t.Errorf("codes = %v, want %v (%+v)", got, c.want, diags)
			}
			if (m == nil) != c.nilMani {
				t.Errorf("manifest nil = %v, want %v", m == nil, c.nilMani)
			}
			for _, d := range diags {
				if d.Severity != diag.Error || d.File != p || d.Message == "" {
					t.Errorf("bad diagnostic %+v", d)
				}
			}
		})
	}
}

func TestLoadManifestMissing(t *testing.T) {
	m, diags := LoadManifest(filepath.Join(t.TempDir(), ManifestFileName))
	if m != nil || codes(diags)[0] != "MAN_REQ3" {
		t.Errorf("m=%v diags=%+v", m, diags)
	}
}

// names は入っているプラグインの「名前=最初のトランスパイラの名前」の列（Discover の順）。
func names(plugins []*Plugin) []string {
	var out []string
	for _, p := range plugins {
		t := ""
		if len(p.Manifest.Transpilers) > 0 {
			t = p.Manifest.Transpilers[0].Name
		}
		out = append(out, p.Name+"="+t)
	}
	return out
}

// plugins/language/spec/plugin-protocol.hozo「探索」: 入っているプラグインは plugin_dirs、HOZO_PLUGIN_PATH、~/.hozo/plugins の直下の、
// マニフェストを持つディレクトリのすべて。同じ名前は近いものだけを使う。HOZO_PLUGIN_PATH の値とホームは呼ぶ側が
// SearchEnv で渡す（Discover はプロセスの環境を読まない。TestDiscoverIgnoresProcessEnvironment）。
func TestDiscoverOrder(t *testing.T) {
	root := t.TempDir()
	envDir := t.TempDir()
	home := t.TempDir()
	env := SearchEnv{PluginPath: envDir + string(filepath.ListSeparator) + t.TempDir(), Home: home}
	cfg := config.Default(root)
	cfg.Path = filepath.Join(root, "hozo.toml")
	cfg.Hozo.PluginDirs = []string{"plugins", "more"}

	// where は、どこのマニフェストかをトランスパイラの名前に書いたマニフェスト
	manifest := func(name, where string) string {
		return "name = \"" + name + "\"\nwasm = \"p.wasm\"\nprotocol = \"0.43\"\n[[transpiler]]\nname = \"" + where + "\"\nlanguage = \"go\"\n"
	}
	plugins, diags := Discover(cfg, env)
	if len(plugins) != 0 || len(diags) != 0 {
		t.Fatalf("empty: %v %+v", names(plugins), diags)
	}

	homeDir := filepath.Join(home, ".hozo", "plugins", "p")
	writeManifest(t, homeDir, manifest("p", "home"))
	writeManifest(t, filepath.Join(home, ".hozo", "plugins", "z"), manifest("z", "home-z"))
	plugins, diags = Discover(cfg, env)
	if len(diags) != 0 || !reflect.DeepEqual(names(plugins), []string{"p=home", "z=home-z"}) || plugins[0].Dir != homeDir {
		t.Fatalf("home: %v diags=%+v", names(plugins), diags)
	}

	writeManifest(t, filepath.Join(envDir, "p"), manifest("p", "env"))
	plugins, _ = Discover(cfg, env)
	if !reflect.DeepEqual(names(plugins), []string{"p=env", "z=home-z"}) {
		t.Fatalf("env: %v", names(plugins))
	}

	writeManifest(t, filepath.Join(root, "more", "p"), manifest("p", "more"))
	writeManifest(t, filepath.Join(root, "more", "a"), manifest("a", "more-a"))
	plugins, _ = Discover(cfg, env)
	if !reflect.DeepEqual(names(plugins), []string{"a=more-a", "p=more", "z=home-z"}) {
		t.Fatalf("more: %v", names(plugins))
	}

	pluginsDir := filepath.Join(root, "plugins", "p")
	writeManifest(t, pluginsDir, manifest("p", "plugins"))
	// マニフェストのないディレクトリと、ディレクトリでないものは入っているプラグインではない
	if err := os.MkdirAll(filepath.Join(root, "plugins", "empty"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "plugins", "README.md"), []byte("x"), 0o644); err != nil {
		t.Fatal(err)
	}
	plugins, diags = Discover(cfg, env)
	if len(diags) != 0 || !reflect.DeepEqual(names(plugins), []string{"p=plugins", "a=more-a", "z=home-z"}) {
		t.Fatalf("plugins: %v diags=%+v", names(plugins), diags)
	}
	if plugins[0].Dir != pluginsDir || !filepath.IsAbs(plugins[0].Dir) || plugins[0].ManifestPath() != filepath.Join(pluginsDir, ManifestFileName) {
		t.Errorf("dir %q", plugins[0].Dir)
	}
}

// Discover はプロセスの環境変数とホームディレクトリを読まない。
func TestDiscoverIgnoresProcessEnvironment(t *testing.T) {
	root, hostile := t.TempDir(), t.TempDir()
	writeManifest(t, filepath.Join(hostile, "broken"), "name = \n")
	writeManifest(t, filepath.Join(hostile, ".hozo", "plugins", "broken-home"), "name = \n")
	t.Setenv(PluginPathEnv, hostile)
	t.Setenv("HOME", hostile)
	t.Setenv("USERPROFILE", hostile)
	cfg := config.Default(root)
	cfg.Hozo.PluginDirs = []string{"plugins"}
	if dirs := SearchDirs(cfg, SearchEnv{}); !reflect.DeepEqual(dirs, []string{filepath.Join(root, "plugins")}) {
		t.Errorf("SearchDirs = %v", dirs)
	}
	if plugins, diags := Discover(cfg, SearchEnv{}); len(plugins) != 0 || len(diags) != 0 {
		t.Errorf("plugins=%v diags=%+v", names(plugins), diags)
	}
	// 渡せば読む
	if _, diags := Discover(cfg, SearchEnv{PluginPath: hostile, Home: hostile}); !reflect.DeepEqual(codes(diags), []string{"MAN_REQ3", "MAN_REQ3"}) {
		t.Errorf("diags=%+v", diags)
	}
}

func TestDiscoverNameMismatch(t *testing.T) {
	root := t.TempDir()
	env := SearchEnv{}
	cfg := config.Default(root)
	cfg.Hozo.PluginDirs = []string{"plugins"}
	p := writeManifest(t, filepath.Join(root, "plugins", "p"), "name = \"q\"\nwasm = \"q.wasm\"\nprotocol = \"0.43\"\n")
	plugins, diags := Discover(cfg, env)
	if len(plugins) != 0 || !reflect.DeepEqual(codes(diags), []string{"MAN_REQ2"}) || diags[0].File != p {
		t.Errorf("plugins=%v diags=%+v", names(plugins), diags)
	}
}

func TestDiscoverBadManifest(t *testing.T) {
	// 同じ名前は最初に見つかったものだけを使う: plugin_dirs のマニフェストが壊れていても HOME のものには進まない。
	// 読めないマニフェスト（MAN_REQ3）は、使っていなくても報告する
	root := t.TempDir()
	home := t.TempDir()
	env := SearchEnv{Home: home}
	cfg := config.Default(root)
	cfg.Hozo.PluginDirs = []string{"plugins"}
	writeManifest(t, filepath.Join(root, "plugins", "p"), "name = \n")
	writeManifest(t, filepath.Join(home, ".hozo", "plugins", "p"), "name = \"p\"\nwasm = \"p.wasm\"\nprotocol = \"0.43\"\n")
	plugins, diags := Discover(cfg, env)
	if len(plugins) != 0 || !reflect.DeepEqual(codes(diags), []string{"MAN_REQ3"}) {
		t.Errorf("plugins=%v diags=%+v", names(plugins), diags)
	}
	// protocol の不一致（MAN_REQ1）はプラグインを返し、診断は Mismatch に置く（使うプラグインにだけ報告する）
	writeManifest(t, filepath.Join(root, "plugins", "p"), "name = \"p\"\nwasm = \"p.wasm\"\nprotocol = \"0.1\"\n")
	plugins, diags = Discover(cfg, env)
	if len(plugins) != 1 || len(diags) != 0 || !reflect.DeepEqual(codes(plugins[0].Mismatch), []string{"MAN_REQ1"}) {
		t.Errorf("plugins=%v diags=%+v", names(plugins), diags)
	}
}

// 語彙のプラグインのマニフェスト（plugins/language/spec/plugin-protocol.hozo「語彙のプラグイン」）: [read] の namespaces と、トランスパイラの
// requires に書いた、語彙のプラグインの名前。リポジトリの http と go-http のマニフェストが、その組になっている。
func TestLoadManifestRead(t *testing.T) {
	m, diags := LoadManifest(writeManifest(t, t.TempDir(), base+"[read]\nnamespaces = [\"http\", \"db\"]\n"))
	if len(diags) != 0 {
		t.Fatalf("diags = %+v", diags)
	}
	if !m.HasRead() || !m.Reads("http") || !m.Reads("db") || m.Reads("valid") || m.HasEmit() {
		t.Errorf("Read = %+v, HasEmit = %v", m.Read, m.HasEmit())
	}
	plain, _ := LoadManifest(writeManifest(t, t.TempDir(), base))
	if plain.HasRead() || plain.Reads("http") {
		t.Errorf("[read] のないマニフェストが、語彙のプラグインになった: %+v", plain.Read)
	}
	reader, diags := LoadManifest(filepath.Join("..", "..", "..", "plugins", "http", ManifestFileName))
	if len(diags) != 0 || !reader.Reads("http") || reader.HasEmit() {
		t.Fatalf("plugins/http のマニフェスト = %+v（%+v）", reader, diags)
	}
	gohttp, diags := LoadManifest(filepath.Join("..", "..", "..", "plugins", "go-http", ManifestFileName))
	if len(diags) != 0 || gohttp.Transpiler("go-http") == nil || !reflect.DeepEqual(gohttp.Transpiler("go-http").Requires, []string{"go", "go-valid", "http"}) {
		t.Fatalf("plugins/go-http のマニフェスト = %+v（%+v）", gohttp, diags)
	}
}
