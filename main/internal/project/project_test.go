package project

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"strconv"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/fakeplugin"
	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/vocab/vocabtest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const corpusDir = "../../../cli/tests/corpus/design"

// repoPlugins は、リポジトリの plugins/（基底 go のマニフェストがある）。コーパスの単位のトランスパイラは、ここから
// HOZO_PLUGIN_PATH として渡して探す（CONTRIBUTING.md「コーパス」）。検査では起動しない。
func repoPlugins(t *testing.T) string {
	t.Helper()
	abs, err := filepath.Abs("../../../plugins")
	if err != nil {
		t.Fatal(err)
	}
	return abs
}

// loadCorpus は dir のプロジェクトを、リポジトリの plugins/ を HOZO_PLUGIN_PATH にして解析する。プラグインは、起動しない:
// ここのテストが見るのは、読み込みと設定で、リポジトリのプラグインの WASM は、このパッケージのテストでは、ビルドしない。
// プラグインの起動は、TestPluginAnswers と TestPluginAnswersPerOutput が、代役のプラグインで確かめる。
func loadCorpus(t *testing.T, dir, configPath string, overlay map[string][]byte) *Project {
	t.Helper()
	return LoadWith(Options{Root: dir, ConfigPath: configPath, Overlay: overlay, PluginPath: repoPlugins(t), NoPlugins: true})
}

// codes は診断のコードの列。
func codes(diags []diag.Diagnostic) []string {
	var out []string
	for _, d := range diags {
		out = append(out, d.Code)
	}
	return out
}

func text(p *Project) string {
	var b strings.Builder
	_ = diag.WriteText(&b, p.Diags, p.Files)
	return b.String()
}

// write はディレクトリを作りながらファイルを書く。
func write(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

// copyCorpus は設計書のコーパスを一時ディレクトリに写す: 直下のファイルと、hozo.toml の単位のトランスパイラを提供する
// プラグインのマニフェスト（plugins/。検査では起動しない）。ゴールデン（testdata/）は写さない。
func copyCorpus(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	err := filepath.WalkDir(corpusDir, func(p string, d os.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(corpusDir, p)
		if err != nil {
			return err
		}
		if d.IsDir() {
			if rel != "." && rel != "plugins" && !strings.HasPrefix(filepath.ToSlash(rel), "plugins/") {
				return filepath.SkipDir
			}
			return nil
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		write(t, filepath.Join(dir, rel), string(data))
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return dir
}

// TestDesignCorpus は設計書のコーパス（CONTRIBUTING.md「コーパス」）: error はなく、warning は CFG_REQ19 だけ（単位のトランスパイラは
// 基底 go だけで、語彙のデコレータを、どのトランスパイラも解釈しない。一覧は、ゴールデン testdata/expected/check.txt が持つ。
// cli/tests/corpus/design/README.md の想定。§7.3 の placeOrder を配線に直した経緯はその表の 14）。
func TestDesignCorpus(t *testing.T) {
	p := loadCorpus(t, corpusDir, "", nil)
	if p.NoConfig {
		t.Fatal("NoConfig = true")
	}
	if p.Errors() != 0 {
		t.Fatalf("errors:\n%s", text(p))
	}
	for _, d := range p.Diags {
		if d.Code != "CFG_REQ19" || d.Severity != diag.Warning {
			t.Fatalf("codes = %v, want CFG_REQ19 の warning だけ\n%s", strings.Join(codes(p.Diags), ","), text(p))
		}
	}
	if len(p.Diags) == 0 {
		t.Fatal("CFG_REQ19 が一つも出ていない（基底 go だけの単位で、語彙のデコレータは、解釈されない）")
	}
	if got := strings.Join(p.Sources, ","); got != "client.hozo,server.hozo" {
		t.Fatalf("Sources = %v", p.Sources)
	}
	// 単位は四つ（server、client と、使う型の置き場の http、page）。どれも基底 go で、in を省いているので
	// Files は Sources のすべてと、語彙のファイル
	if len(p.Units) != 4 || p.Units[0].Namespace != "server" || p.Units[0].Language != "go" || p.Units[0].Base != "go" ||
		len(p.Units[0].Transpilers) != 1 || p.Units[0].Transpilers[0].Name != "go" || p.Units[0].Transpilers[0].Plugin.Name != "go" ||
		!strings.HasPrefix(strings.Join(p.Units[0].Files, ","), "client.hozo,server.hozo,hozo:plugin/browser/") {
		t.Fatalf("Units = %+v", p.Units)
	}
	views := p.Views()
	if len(views) != 4 || views[0]["server"] == nil || views[1]["client"] == nil || len(views[0]) != 1 {
		t.Fatalf("Views = %v", views)
	}
	if d := views[0]["server"].Config.Dir; d != "gen/server" {
		t.Fatalf("Dir(server) = %q", d)
	}
}

// TestConfigPath は --config に相当する configPath。相対パスは root からの相対。ルートは hozo.toml のディレクトリ。
func TestConfigPath(t *testing.T) {
	dir := copyCorpus(t)
	sub := filepath.Join(dir, "sub")
	if err := os.MkdirAll(sub, 0o755); err != nil {
		t.Fatal(err)
	}
	p := loadCorpus(t, sub, "../hozo.toml", nil)
	if p.NoConfig || p.Errors() != 0 {
		t.Fatalf("NoConfig=%v errors:\n%s", p.NoConfig, text(p))
	}
	if abs, _ := filepath.EvalSymlinks(dir); filepath.Clean(p.Root) != filepath.Clean(abs) && filepath.Clean(p.Root) != filepath.Clean(dir) {
		t.Fatalf("Root = %q, want %q", p.Root, dir)
	}
	// 読めない configPath は CFG_REQ3
	p = Load(dir, "nope.toml", nil)
	if p.NoConfig || !strings.Contains(strings.Join(codes(p.Diags), ","), "CFG_REQ3") {
		t.Fatalf("want CFG_REQ3, got %v (NoConfig=%v)", codes(p.Diags), p.NoConfig)
	}
	// 設定を読めないので、語彙のプラグインの語彙（vocabularies）も読めず、RES_REQ1 も出る。見るのは、CFG_REQ3 の File
	for _, d := range p.Diags {
		if d.Code == "CFG_REQ3" && d.File != "nope.toml" {
			t.Fatalf("File = %q, want ルートからの相対パス", d.File)
		}
	}
}

// TestNoConfig は hozo.toml がないとき: 既定の設定で解析し、CFG_REQ* を除く。プラグインも探さない。
func TestNoConfig(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	p := Load(dir, "", nil)
	if !p.NoConfig {
		t.Fatal("NoConfig = false")
	}
	for _, c := range codes(p.Diags) {
		if strings.HasPrefix(c, "CFG_REQ") {
			t.Fatalf("CFG_REQ* が残っている: %v", codes(p.Diags))
		}
	}
	if p.Errors() != 0 {
		t.Fatalf("errors:\n%s", text(p))
	}
	if len(p.Sources) != 1 || p.Sources[0] != "a.hozo" {
		t.Fatalf("Sources = %v", p.Sources)
	}
	// 設定なしでは何も出力しない（plugins/language/spec/config.hozo「置き場と探し方」）。入っているプラグインも探さない
	if n := len(p.Views()); n != 0 || len(p.Units) != 0 || len(p.Plugins) != 0 {
		t.Fatalf("Views = %d, Units = %d, Plugins = %d, want 0", n, len(p.Units), len(p.Plugins))
	}
	// 設定なしでも検査は掛かる（CFG_REQ* 以外の診断はそのまま）。名前空間の名前に使えない名前はない（out も language も書ける）
	write(t, filepath.Join(dir, "b.hozo"), "namespace out {\n  fn g(): Nope;\n}\nnamespace language { fn h(); }\n")
	p = Load(dir, "", nil)
	if got := strings.Join(codes(p.Diags), ","); !p.NoConfig || got != "RES_REQ1" {
		t.Fatalf("codes = %v, want [RES_REQ1]（NoConfig=%v）\n%s", got, p.NoConfig, text(p))
	}
	if err := os.Remove(filepath.Join(dir, "b.hozo")); err != nil {
		t.Fatal(err)
	}
	// 単位を書けば設定の検査が掛かる: out のない単位は CFG_REQ5
	write(t, filepath.Join(dir, "hozo.toml"), "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"t\"]\n")
	p = Load(dir, "", nil)
	if p.NoConfig || strings.Join(codes(p.Diags), ",") != "CFG_REQ5" {
		t.Fatalf("want CFG_REQ5, got %v", codes(p.Diags))
	}
	if p.Diags[0].File != "hozo.toml" {
		t.Fatalf("File = %q, want hozo.toml", p.Diags[0].File)
	}
}

// unit は namespace と out とトランスパイラ t の単位一つ分の hozo.toml。
func unit(namespace, out string, transpilers ...string) string {
	if len(transpilers) == 0 {
		transpilers = []string{"t"}
	}
	return "[[emit]]\nnamespace = \"" + namespace + "\"\ntranspilers = [\"" + strings.Join(transpilers, "\", \"") + "\"]\nout = \"" + out + "\"\n"
}

// pluginDirs は [hozo] plugin_dirs = ["plugins"]。
const pluginDirs = "[hozo]\nplugin_dirs = [\"plugins\"]\n\n"

// TestUncoveredNamespace は plugins/language/spec/config.hozo「単位の対象」: どの単位の対象でもない名前空間は、state や op を
// 持っていても診断なしで、View を持たない。検査は同じに掛かり、単位の対象の名前空間の op を呼べる。
func TestUncoveredNamespace(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("app", "gen/app"))
	fakePlugin(t, dir, "t", "go", "", okResult, 0)
	write(t, filepath.Join(dir, "app.hozo"), "namespace app {\n  export exception Busy;\n  export fn save(text: string): throws Busy;\n}\n")
	write(t, filepath.Join(dir, "user.hozo"), "/** 利用者 */\nnamespace user {\n  state memo: nullable<string>;\n  fn write(text: string): throws app.Busy {\n    app.save(text);\n  }\n}\nfn globalOp();\n")
	p := Load(dir, "", nil)
	if p.NoConfig || len(p.Diags) != 0 {
		t.Fatalf("NoConfig=%v diags:\n%s", p.NoConfig, text(p))
	}
	views := p.Views()
	if len(views) != 1 || len(views[0]) != 1 || views[0]["app"] == nil {
		t.Fatalf("Views = %v, want app だけ", views)
	}
	if len(p.Config.Covering("user")) != 0 || len(views[0]["app"].Namespaces) != 1 {
		t.Fatal("user を対象にする単位がある（どの単位の対象でもない名前空間は出力先を持たない）")
	}
	if vs, ok := views[0]["app"].Ops["user.write"]; !ok || strings.Join(vs.Exceptions, ",") != "app.Busy" {
		t.Fatalf("View(app).ops[user.write] = %+v", vs)
	}
	// 単位の対象でない名前空間にも検査は同じに掛かる: 効果の後に投げる例外を prevents effects と書けば REL_REQ3
	write(t, filepath.Join(dir, "user.hozo"), "namespace user {\n  state memo: list<string>;\n  effect fn keep(text: string): effects memo.post;\n"+
		"  fn write(text: string): throws app.Busy prevents effects {\n    keep(text);\n    app.save(text);\n  }\n}\n")
	p = Load(dir, "", nil)
	if got := strings.Join(codes(p.Diags), ","); got != "REL_REQ3" {
		t.Fatalf("codes = %v, want [REL_REQ3]\n%s", got, text(p))
	}
}

// TestOverlay は overlay がディスクの内容より優先し、ディスクにないファイルも足すこと。
func TestOverlay(t *testing.T) {
	dir := copyCorpus(t)
	broken := "namespace server {\n  model Broken { x: \n}\n"
	p := loadCorpus(t, dir, "", map[string][]byte{
		"server.hozo":                      []byte(broken),
		filepath.Join(dir, "extra.hozo"):   []byte("namespace extra {\n  model E { x: string; }\n}\n"),
		"gen/server/ignored.hozo":          []byte("garbage"), // out の下は除く
		filepath.Join(dir, "..", "x.hozo"): []byte("garbage"), // ルートの外
	})
	if got := strings.Join(p.Sources, ","); got != "client.hozo,extra.hozo,server.hozo" {
		t.Fatalf("Sources = %v", p.Sources)
	}
	if p.Errors() == 0 || !strings.Contains(strings.Join(codes(p.Diags), ","), "SYN_REQ3") {
		t.Fatalf("overlay の構文エラーが出ていない: %v", codes(p.Diags))
	}
	for i := 0; i < p.Files.Len(); i++ {
		if p.Files.Path(source.FileID(i)) == "server.hozo" && string(p.Files.Content(source.FileID(i))) != broken {
			t.Fatal("server.hozo の内容が overlay でない")
		}
	}
}

// TestExcludesOutAndPluginDirs は各単位の out と plugin_dirs の下の .hozo を読まないこと、
// sources の glob（** とメタ文字なし）に従うこと。
func TestExcludesOutAndPluginDirs(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a")+unit("a.b", "gen/b"))
	fakePlugin(t, dir, "p", "go", "", okResult, 0, "t")
	write(t, filepath.Join(dir, "spec", "a.hozo"), "namespace a {\n  fn f();\n  namespace b { fn g(); }\n}\n")
	write(t, filepath.Join(dir, "gen", "a", "x.hozo"), "garbage")
	write(t, filepath.Join(dir, "gen", "b", "deep", "x.hozo"), "garbage")
	write(t, filepath.Join(dir, "plugins", "p", "v.hozo"), "garbage")
	write(t, filepath.Join(dir, "other.txt"), "garbage")
	p := Load(dir, "", nil)
	if got := strings.Join(p.Sources, ","); got != "spec/a.hozo" {
		t.Fatalf("Sources = %v", p.Sources)
	}
	if p.Errors() != 0 {
		t.Fatalf("errors:\n%s", text(p))
	}
	// a.b は自分を namespace に書いた単位の対象で、a の単位の対象からは外れる（plugins/language/spec/config.hozo「単位の対象」）
	views := p.Views()
	if len(views[0]) != 1 || views[0]["a"] == nil || views[1]["a.b"] == nil || views[1]["a.b"].Config.Dir != "gen/b" {
		t.Fatalf("Views = %v", views)
	}

	// メタ文字のない sources はそのファイルだけ
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nsources = [\"spec/a.hozo\"]\nplugin_dirs = [\"plugins\"]\n\n"+unit("a", "gen/a"))
	write(t, filepath.Join(dir, "spec", "z.hozo"), "garbage")
	p = Load(dir, "", nil)
	if got := strings.Join(p.Sources, ","); got != "spec/a.hozo" {
		t.Fatalf("Sources = %v", p.Sources)
	}
}

// TestSymlinksNotRead は、sources が、シンボリックリンクに、glob でも決まったパスでも合わないこと（plugins/language/spec/config.hozo「in」。決定 LANG_ADR517）。
func TestSymlinksNotRead(t *testing.T) {
	dir := t.TempDir()
	outside := t.TempDir()
	write(t, filepath.Join(dir, "spec", "a.hozo"), "namespace a { fn f(); }\n")
	write(t, filepath.Join(outside, "b.hozo"), "namespace b { fn g(); }\n")
	write(t, filepath.Join(outside, "deep", "c.hozo"), "namespace c { fn h(); }\n")
	if err := os.Symlink(filepath.Join(outside, "b.hozo"), filepath.Join(dir, "spec", "b.hozo")); err != nil {
		t.Skipf("シンボリックリンクを作れない: %v", err)
	}
	if err := os.Symlink(filepath.Join(outside, "deep"), filepath.Join(dir, "spec", "deep")); err != nil {
		t.Fatal(err)
	}
	for _, sources := range []string{`["**/*.hozo"]`, `["spec/a.hozo", "spec/b.hozo", "spec/deep/c.hozo"]`} {
		write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nsources = "+sources+"\n")
		p := Load(dir, "", nil)
		if got := strings.Join(p.Sources, ","); got != "spec/a.hozo" {
			t.Fatalf("sources = %s: Sources = %v", sources, p.Sources)
		}
	}
}

func TestMatchGlob(t *testing.T) {
	tests := []struct {
		pattern, name string
		want          bool
	}{
		{"**/*.hozo", "a.hozo", true},
		{"**/*.hozo", "x/y/a.hozo", true},
		{"**/*.hozo", "a.txt", false},
		{"spec/**", "spec/a/b", true},
		{"spec/**", "other/a", false},
		{"spec/*.hozo", "spec/a.hozo", true},
		{"spec/*.hozo", "spec/x/a.hozo", false},
		{"./a.hozo", "a.hozo", true},
		{"a/**/b.hozo", "a/b.hozo", true},
		{"a/**/b.hozo", "a/x/y/b.hozo", true},
	}
	for _, tt := range tests {
		if got := matchGlob(tt.pattern, tt.name); got != tt.want {
			t.Errorf("matchGlob(%q, %q) = %v, want %v", tt.pattern, tt.name, got, tt.want)
		}
	}
}

// okResult は、何も返さない、トランスパイラ一つの答え。
const okResult = `{"files":[],"warnings":[]}`

// fakePlugin は、にせもののプラグイン（main/internal/fakeplugin）を plugins/<name> に置く。result は、トランスパイラ一つの、出力一つへの
// 答えの JSON（@DIR@ と @NS@ は、その出力の Dir(U, N) と名前空間に置き換わる。にせものは、要求の出力とトランスパイラの組ごとに、
// これを並べて、応答にする: plugins/language/spec/plugin-protocol.hozo「emit」）、exit は終了コード。
// transpilers は提供するトランスパイラの名前（どれも言語は lang）。省けばプラグインと同じ名前の一つ。
// extra はマニフェストに足す行（トップレベルのキーと、テーブル）。
func fakePlugin(t *testing.T, dir, name, lang, extra, result string, exit int, transpilers ...string) {
	t.Helper()
	if len(transpilers) == 0 {
		transpilers = []string{name}
	}
	pluginDir := filepath.Join(dir, "plugins", name)
	fakeplugin.Install(t, pluginDir)
	write(t, filepath.Join(pluginDir, "response.json"), result)
	write(t, filepath.Join(pluginDir, "exit"), string(rune('0'+exit)))
	manifest := "name = \"" + name + "\"\nwasm = " + fakeplugin.WasmTOML + "\nprotocol = \"0.43\"\n" + extra
	for _, tr := range transpilers {
		manifest += "\n[[transpiler]]\nname = \"" + tr + "\"\nlanguage = \"" + lang + "\"\n"
	}
	write(t, filepath.Join(pluginDir, "hozo-plugin.toml"), manifest)
}

// launches は、プラグイン name が、これまでに起動された回数。数えたら、記録を消す。
func launches(t *testing.T, dir, name string) int {
	t.Helper()
	path := filepath.Join(dir, "plugins", name, "launches")
	data, _ := os.ReadFile(path)
	_ = os.Remove(path)
	return strings.Count(string(data), "\n")
}

// asked は、プラグイン name が受け取った頼みごと（出力とトランスパイラの組ごとに一つ）を、`<名前空間>:<単位の番号>:<トランスパイラ>`
// で、受け取った順に並べたもの。読んだら、記録を消す。
func asked(t *testing.T, dir, name string) string {
	t.Helper()
	path := filepath.Join(dir, "plugins", name, "requests.jsonl")
	data, _ := os.ReadFile(path)
	_ = os.Remove(path)
	var out []string
	for _, line := range strings.Split(strings.TrimSpace(string(data)), "\n") {
		if line == "" {
			continue
		}
		var r struct {
			Transpiler string `json:"transpiler"`
			View       struct {
				Viewer string `json:"viewer"`
				Config struct {
					Index int `json:"index"`
				} `json:"config"`
			} `json:"view"`
		}
		if err := json.Unmarshal([]byte(line), &r); err != nil {
			t.Fatalf("%s: %v", path, err)
		}
		out = append(out, r.View.Viewer+":"+strconv.Itoa(r.View.Config.Index)+":"+r.Transpiler)
	}
	return strings.Join(out, ",")
}

// TestPluginAnswers はプラグインの探索、使うプラグインの語彙の読み込み、プラグインへの頼みごと（direction "emit"）と、その答えと
// 診断（main/spec/cli.hozo の check の手順の 4、plugins/language/spec/plugin-protocol.hozo「起動」「emit」）: errors は error の診断、warnings は warning の診断
// （コードは、warning の code。code がなければ、PLG_REQ4 で、メッセージの先頭に、トランスパイラの名前）。
// 答え（files を含む）は、Project.Answers に残る。
func TestPluginAnswers(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "server.hozo"), "namespace server {\n  model M { id: string; }\n  /** 注文する */\n  fn placeOrder(m: M);\n}\n")
	write(t, filepath.Join(dir, "client.hozo"), "namespace client {\n  fn open();\n}\n")
	fakePlugin(t, dir, "pick", "go", "", `{"files":[{"path":"@DIR@/pick.txt","content":"@NS@"}],"warnings":[]}`, 0)
	config := func(serverTranspilers ...string) string {
		return pluginDirs + unit("server", "gen/server", serverTranspilers...) + unit("client", "gen/client", "pick")
	}
	write(t, filepath.Join(dir, "hozo.toml"), config("chk"))
	resp := `{"files":[],"warnings":[{"at":"server.placeOrder","message":"by fqn"},{"code":"CHK_REQ7","at":"server.placeOrder","message":"coded"},{"code":"","message":"empty code"}],"errors":[{"code":"CHK-2","at":"server.hozo:3:5","message":"by pos"},{"severity":"warning","code":"CHK-3","at":"nowhere","message":"unknown"}]}`
	fakePlugin(t, dir, "chk", "go", "vocabulary = [\"v.hozo\"]\n", resp, 0)
	write(t, filepath.Join(dir, "plugins", "chk", "v.hozo"), "/** 語彙 */\nnamespace chk {\n  decorator fn mark();\n}\n")
	// hozoc 自身の warning（NAME_REQ1）を一つ足し、プラグインの診断と一緒に出ることを確かめる
	write(t, filepath.Join(dir, "extra.hozo"), "namespace server {\n  model lowerName { id: string; }\n}\n")
	hasFile := func(p *Project, path string) bool {
		for i := 0; i < p.Files.Len(); i++ {
			if p.Files.Path(source.FileID(i)) == path {
				return true
			}
		}
		return false
	}

	p := LoadWith(Options{Root: dir})
	if p.RunErr != nil {
		t.Fatalf("RunErr = %v", p.RunErr)
	}
	// 入っているプラグインは chk と pick。どちらも使うプラグイン
	if len(p.Plugins) != 2 || p.Plugins[0].Name != "chk" || p.Plugins[1].Name != "pick" || p.Units[0].Transpilers[0].Plugin != p.Plugins[0] {
		t.Fatalf("Plugins = %+v（%v）", p.Plugins, codes(p.Diags))
	}
	got := text(p)
	for _, want := range []string{
		"server.hozo:4:3: warning[PLG_REQ4]: chk: by fqn", // code のない warning は PLG_REQ4（トランスパイラの名前を付ける）。FQN → 宣言の位置
		"server.hozo:4:3: warning[CHK_REQ7]: coded",       // code のある warning は、そのコード（名前を付けない。errors と同じ）
		"hozoc: warning[PLG_REQ4]: chk: empty code",       // 空の code は、ないのと同じ
		"server.hozo:3:5: error[CHK-2]: by pos",           // errors は error。file:line:col
		"hozoc: error[CHK-3]: unknown",                    // 位置なし。errors の severity は、読まない（いつも error）
		"extra.hozo:2:9: warning[NAME_REQ1]",              // hozoc の診断と一緒に並ぶ
	} {
		if !strings.Contains(got, want) {
			t.Errorf("want %q in:\n%s", want, got)
		}
	}
	// 答えは、単位の設定の順（server の chk、client の pick）。files も、残る（書き出す実行が、使う）
	if len(p.Answers) != 2 || p.Answers[0].Transpiler.Name != "chk" || p.Answers[0].Namespace != "server" || p.Answers[1].Unit != 1 {
		t.Fatalf("Answers = %+v", p.Answers)
	}
	if r := p.Answer(1, "client", "pick"); r == nil || len(r.Files) != 1 || r.Files[0].Path != "gen/client/pick.txt" || r.Files[0].Content != "client" {
		t.Errorf("client の pick の答え = %+v", r)
	}
	if r := p.Answer(0, "server", "chk"); r == nil || len(r.Errors) != 2 || p.Answer(0, "server", "pick") != nil || p.Answer(1, "server", "chk") != nil {
		t.Errorf("server の chk の答え = %+v", r)
	}
	if a, b := launches(t, dir, "chk"), launches(t, dir, "pick"); a != 1 || b != 1 {
		t.Errorf("起動: chk %d 回、pick %d 回（want 1、1）", a, b)
	}
	if !hasFile(p, "hozo:plugin/chk/v.hozo") {
		t.Error("使うプラグインの語彙 hozo:plugin/chk/v.hozo が読まれていない")
	}
	// 語彙のファイルは、どの単位の Files にも入る（in によらず、いつも合ったものとして扱う。plugins/language/spec/config.hozo「in」）
	if files := strings.Join(p.Units[1].Files, ","); !strings.Contains(files, "hozo:plugin/chk/v.hozo") {
		t.Errorf("Units[1].Files = %v", files)
	}

	// 同じ名前空間の単位が二つあって、同じ診断が、出力ごとに返っても、報告は一度だけ（plugins/language/spec/plugin-protocol.hozo「emit」）。
	// 起動は、一回（TestPluginAnswersPerOutput）で、答えは、出力ごとに、残る
	write(t, filepath.Join(dir, "hozo.toml"), config("chk")+unit("server", "gen/server2", "chk"))
	p = LoadWith(Options{Root: dir})
	for _, code := range []string{"warning[PLG_REQ4]: chk: by fqn", "warning[PLG_REQ4]: chk: empty code", "warning[CHK_REQ7]", "error[CHK-2]", "error[CHK-3]"} {
		if n := strings.Count(text(p), code); n != 1 {
			t.Errorf("%s が %d 回出た（want 1）:\n%s", code, n, text(p))
		}
	}
	if len(p.Answers) != 3 || p.Answer(2, "server", "chk") == nil || launches(t, dir, "chk") != 1 {
		t.Errorf("Answers = %d 個（want 3）", len(p.Answers))
	}
	launches(t, dir, "pick")

	// 入っているだけのプラグイン（どの単位もそのトランスパイラを書いていない）: 語彙を読まず、起動もしない
	write(t, filepath.Join(dir, "hozo.toml"), config("pick"))
	p = LoadWith(Options{Root: dir})
	if hasFile(p, "hozo:plugin/chk/v.hozo") || strings.Contains(text(p), "CHK-") || p.Errors() != 0 || launches(t, dir, "chk") != 0 {
		t.Errorf("使っていないプラグインの語彙か、答えが効いている:\n%s", text(p))
	}
	if len(p.Plugins) != 2 {
		t.Errorf("Plugins = %d, want 2（入っているプラグインは探す）", len(p.Plugins))
	}
	// pick は、server と client の二つの出力を受け持つが、起動は一回
	if n := launches(t, dir, "pick"); n != 1 || len(p.Answers) != 2 {
		t.Errorf("pick の起動 %d 回、Answers %d 個（want 1、2）", n, len(p.Answers))
	}

	// Load（短い形）は、プラグインを起動しない
	if p = Load(dir, "", nil); launches(t, dir, "pick") != 0 || len(p.Answers) != 0 || p.RunErr != nil {
		t.Errorf("Load が、プラグインを起動した（Answers %d 個、RunErr %v）", len(p.Answers), p.RunErr)
	}

	// 異常終了は RunErr
	write(t, filepath.Join(dir, "hozo.toml"), config("chk"))
	fakePlugin(t, dir, "chk", "go", "", "", 3)
	p = LoadWith(Options{Root: dir})
	if !errors.Is(p.RunErr, hostplugin.ErrCrashed) {
		t.Fatalf("RunErr = %v, want hozo.compiler.Crashed", p.RunErr)
	}
	// 応答の数が、要求と合わないのは、形の誤り（hozo.compiler.MalformedOutput。plugins/language/spec/plugin-protocol.hozo「応答の形」）
	fakePlugin(t, dir, "chk", "go", "", okResult, 0)
	for raw, want := range map[string]string{
		`{"outputs":[]}`:               "応答の outputs が 0 個（要求の outputs は 1 個）",
		`{"outputs":[{"results":[]}]}`: "outputs[0].results が 0 個",
		`{"outputs":[{"results":[` + okResult + `,` + okResult + `]}]}`: "outputs[0].results が 2 個",
		`{"files":[],"warnings":[]}`:                                    "outputs がない",
	} {
		write(t, filepath.Join(dir, "plugins", "chk", "raw-response"), raw)
		p = LoadWith(Options{Root: dir})
		if !errors.Is(p.RunErr, hostplugin.ErrMalformedOutput) || !strings.Contains(p.RunErr.Error(), want) {
			t.Errorf("応答 %s: RunErr = %v, want hozo.compiler.MalformedOutput（%s）", raw, p.RunErr, want)
		}
	}
	// 終了コード 2 の unsupported は MAN_REQ4 の診断（RunErr ではない）。ほかのプラグインは、起動する
	write(t, filepath.Join(dir, "plugins", "chk", "raw-response"), `{"error":{"code":"unsupported","message":"no such transpiler"}}`)
	write(t, filepath.Join(dir, "plugins", "chk", "exit"), "2")
	launches(t, dir, "pick")
	p = LoadWith(Options{Root: dir})
	if p.RunErr != nil || !strings.Contains(text(p), "error[MAN_REQ4]") || launches(t, dir, "pick") != 1 || p.Answer(1, "client", "pick") == nil || p.Answer(0, "server", "chk") != nil {
		t.Errorf("unsupported: RunErr = %v\n%s", p.RunErr, text(p))
	}
}

// TestPluginAnswersPerOutput は、プラグインへの頼みごとの、相手と回数（plugins/language/spec/plugin-protocol.hozo「起動」）: プラグインごとに一回で、
// 一つの要求に、そのプラグインが受け持つ出力（単位と名前空間の組）を、単位の設定の順に並べ、出力ごとに、頼むトランスパイラ
// （その単位の transpilers のうち、そのプラグインのもの）を並べる。仕様の検査に error があれば、起動しない。
// Options.NoPlugins でも、起動しない。
func TestPluginAnswersPerOutput(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\nnamespace b {\n  fn g();\n}\n")
	fakePlugin(t, dir, "chk", "go", "", `{"files":[{"path":"@DIR@/@T@.txt","content":"@NS@"}],"warnings":[]}`, 0)
	m := "name = \"chk\"\nwasm = " + fakeplugin.WasmTOML + "\nprotocol = \"0.43\"\n" +
		"\n[[transpiler]]\nname = \"chk\"\nlanguage = \"go\"\n\n[[transpiler]]\nname = \"chk2\"\nlanguage = \"go\"\nrequires = [\"chk\"]\n"
	write(t, filepath.Join(dir, "plugins", "chk", "hozo-plugin.toml"), m)

	// 単位は三つ: a を二つの単位に（一つは、同じプラグインのトランスパイラを二つ並べる）、b を一つに
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a1", "chk", "chk2")+unit("a", "gen/a2", "chk")+unit("b", "gen/b", "chk"))
	p := LoadWith(Options{Root: dir})
	if p.RunErr != nil || p.Errors() != 0 {
		t.Fatalf("RunErr = %v\n%s", p.RunErr, text(p))
	}
	if n := launches(t, dir, "chk"); n != 1 {
		t.Errorf("起動が %d 回（want 1: 三つの出力を、一つの要求に並べる）", n)
	}
	if got, want := asked(t, dir, "chk"), "a:1:chk,a:1:chk2,a:2:chk,b:3:chk"; got != want {
		t.Errorf("頼みごと = %q（期待は %q: 出力ごとに、その単位の、このプラグインのトランスパイラ）", got, want)
	}
	// 答えは、頼んだ並びで、出力とトランスパイラに結ばれる
	var answers []string
	for _, a := range p.Answers {
		answers = append(answers, a.Response.Files[0].Path)
	}
	if got, want := strings.Join(answers, ","), "gen/a1/chk.txt,gen/a1/chk2.txt,gen/a2/chk.txt,gen/b/chk.txt"; got != want {
		t.Errorf("Answers = %q, want %q", got, want)
	}
	// 要求は、仕様を一度だけ持つ: いちばん上の spec に program、出力の view には、ない
	raw, err := os.ReadFile(filepath.Join(dir, "plugins", "chk", "raw.jsonl"))
	if err != nil || strings.Count(string(raw), `"program":`) != 1 || strings.Count(string(raw), `"viewer":`) != 3 {
		t.Errorf("要求が、仕様を一度、出力を三つ、持っていない (%v)", err)
	}

	// NoPlugins: 起動しない
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if n := launches(t, dir, "chk"); n != 0 || p.Errors() != 0 || len(p.Answers) != 0 {
		t.Errorf("NoPlugins なのに、起動した: %d 回\n%s", n, text(p))
	}

	// 仕様の検査に error があれば、起動しない（warning だけなら、起動する: TestPluginAnswers）
	write(t, filepath.Join(dir, "bad.hozo"), "namespace a {\n  fn h(): Missing;\n}\n")
	p = LoadWith(Options{Root: dir})
	if n := launches(t, dir, "chk"); n != 0 || p.Errors() == 0 || p.RunErr != nil {
		t.Errorf("仕様に error があるのに、起動した: %d 回（errors = %d, RunErr = %v）", n, p.Errors(), p.RunErr)
	}
}

// TestPluginContext は、Options.Context で、プラグインの起動を、やめさせられること（言語サーバーの、裏の check。
// main/spec/lsp.hozo の Requirement.PluginDiagnostics）: やめるのは、プラグインの起動と起動の間。やめたら、RunErr が、その誤りで、そこまでの
// プラグインは、起動している。はじめから、やめてあれば、一つも、起動しない。Context が nil なら、やめさせない。
func TestPluginContext(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\nnamespace b {\n  fn g();\n}\n")
	// プラグインは二つ（起動は、プラグインごとに一回）: 単位 a の one、単位 b の two
	fakePlugin(t, dir, "one", "go", "", okResult, 0)
	fakePlugin(t, dir, "two", "go", "", okResult, 0)
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a", "one")+unit("b", "gen/b", "two"))
	calls := func() int { return launches(t, dir, "one") + launches(t, dir, "two") }

	// はじめから、やめてある: 一つも、起動しない
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	p := LoadWith(Options{Root: dir, Context: ctx})
	if n := calls(); n != 0 || !errors.Is(p.RunErr, context.Canceled) {
		t.Errorf("やめてあるのに: 起動 %d 回、RunErr = %v（期待は、0 回と context.Canceled）", n, p.RunErr)
	}
	if p.Errors() != 0 {
		t.Errorf("やめたことが、診断になっている:\n%s", text(p))
	}

	// 一つ目の起動の後で、やめる: 二つ目は、起動しない
	ctx, cancel = context.WithCancel(context.Background())
	defer cancel()
	p = LoadWith(Options{Root: dir, Context: &cancelAfterFirst{Context: ctx, cancel: cancel, calls: filepath.Join(dir, "plugins", "one", "launches")}})
	if n := calls(); n != 1 || !errors.Is(p.RunErr, context.Canceled) {
		t.Errorf("一つ目の後で、やめたのに: 起動 %d 回、RunErr = %v（期待は、1 回と context.Canceled）", n, p.RunErr)
	}

	// Context が nil: 二つとも、起動する
	p = LoadWith(Options{Root: dir})
	if n := calls(); n != 2 || p.RunErr != nil {
		t.Errorf("Context なし: 起動 %d 回、RunErr = %v（期待は、2 回と nil）", n, p.RunErr)
	}
}

// cancelAfterFirst は、プラグインが一度起動した後（calls ができた後）に、Err を聞かれたら、やめる Context。
type cancelAfterFirst struct {
	context.Context
	cancel func()
	calls  string
}

func (c *cancelAfterFirst) Err() error {
	if _, err := os.Stat(c.calls); err == nil {
		c.cancel()
	}
	return c.Context.Err()
}

// manifest は、起動しないプラグイン name のマニフェストを plugins/<name> に置く。transpilers は [[transpiler]] の中身
// （name と language のほかの行: requires、seams など）を、トランスパイラの名前 → 行で。
func manifest(t *testing.T, dir, name string, transpilers ...[2]string) {
	t.Helper()
	m := "name = \"" + name + "\"\nwasm = \"plugin.wasm\"\nprotocol = \"0.43\"\n"
	for _, tr := range transpilers {
		lang := "go"
		if strings.HasPrefix(tr[0], "ts") {
			lang = "ts"
		}
		m += "\n[[transpiler]]\nname = \"" + tr[0] + "\"\nlanguage = \"" + lang + "\"\n" + tr[1]
	}
	write(t, filepath.Join(dir, "plugins", name, "hozo-plugin.toml"), m)
}

// TestResolveTranspilers は plugins/language/spec/config.hozo「単位」「基底と相乗り」と plugins/language/spec/plugin-protocol.hozo「探索」: 単位の transpilers の名前を、
// 入っているすべてのプラグインのトランスパイラから探す。CFG_REQ7（どのプラグインも提供していない）、CFG_REQ8（二つ以上の
// プラグインが提供している）、CFG_REQ9（一つの単位の言語がそろっていない）、CFG_REQ12（requires の名前が transpilers にない）、
// CFG_REQ13（基底がちょうど一つでない）。
func TestResolveTranspilers(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	// kit は基底 go と、それに相乗りする go-x（requires = ["go"]）、go と go-x に相乗りする go-y を提供する。
	// kit2 は、もう一つの基底 go-b。ts-kit は言語の違う基底 ts と、それに相乗りする ts-x、言語の違う基底に相乗りする ts-on-go
	manifest(t, dir, "kit", [2]string{"go", ""}, [2]string{"go-x", "requires = [\"go\"]\n"}, [2]string{"go-y", "requires = [\"go\", \"go-x\"]\n"})
	manifest(t, dir, "kit2", [2]string{"go-b", ""})
	manifest(t, dir, "ts-kit", [2]string{"ts", ""}, [2]string{"ts-x", "requires = [\"ts\"]\n"}, [2]string{"ts-on-go", "requires = [\"go\"]\n"})
	load := func(units string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+units)
		return Load(dir, "", nil)
	}
	want := func(p *Project, wantCodes string) {
		t.Helper()
		if got := strings.Join(codes(p.Diags), ","); got != wantCodes {
			t.Errorf("codes = %v, want %v\n%s", got, wantCodes, text(p))
		}
		for _, d := range p.Diags {
			if strings.HasPrefix(d.Code, "CFG_REQ") && d.File != "hozo.toml" {
				t.Errorf("%s の File = %q, want hozo.toml", d.Code, d.File)
			}
		}
	}

	// トランスパイラの名前はプラグインの名前と別。一つのプラグインの二つのトランスパイラを同じ単位に書ける。
	// 単位の基底は、requires に、トランスパイラへの依存がない、ただ一つのトランスパイラで、単位の言語は、その language。書いた順にはよらない
	p := load(unit("a", "gen/a", "go-y", "go-x", "go"))
	want(p, "")
	if u := p.Units[0]; u.Language != "go" || u.Base != "go" || len(u.Transpilers) != 3 || u.Transpilers[0].Plugin.Name != "kit" || u.Transpilers[1].Decl.Name != "go-x" {
		t.Errorf("Units[0] = %+v", u)
	}
	// CFG_REQ7: プラグインの名前（kit）はトランスパイラの名前ではない。解決できない名前のある単位では、CFG_REQ13 を出さない
	p = load(unit("a", "gen/a", "kit", "go-x", "nope"))
	want(p, "CFG_REQ12,CFG_REQ7,CFG_REQ7")
	if !strings.Contains(text(p), `1 番目の [[emit]]（namespace = "a"、out = "gen/a"）の transpilers の kit を提供するプラグインが入っていない`) {
		t.Errorf("CFG_REQ7 のメッセージ:\n%s", text(p))
	}
	if len(p.Units[0].Transpilers) != 1 || p.Units[0].Base != "" { // 解決できたものだけが残る。基底は決まらない
		t.Errorf("Units[0] = %+v", p.Units[0])
	}
	// CFG_REQ9: 一つの単位に go と ts
	p = load(unit("a", "gen/a", "go", "ts-on-go"))
	want(p, "CFG_REQ9")
	if !strings.Contains(text(p), `go は "go"、ts-on-go は "ts"`) {
		t.Errorf("CFG_REQ9 のメッセージ:\n%s", text(p))
	}
	// 単位が違えば言語が違ってよい。言語の名前の一覧は持たない（plugins/language/spec/config.hozo「診断」の、前の ID の CFG-11）
	p = load(unit("a", "gen/a", "go") + unit("a", "gen/ts", "ts", "ts-x"))
	want(p, "")
	if p.Units[1].Language != "ts" || p.Units[1].Base != "ts" {
		t.Errorf("Units[1] = %+v", p.Units[1])
	}
	// CFG_REQ12: requires の名前が transpilers にない。足りない名前ごとに一つで、要るトランスパイラを示す
	p = load(unit("a", "gen/a", "go-y"))
	want(p, "CFG_REQ12,CFG_REQ12,CFG_REQ13")
	if !strings.Contains(text(p), "go-y は go-x を要るが、transpilers にない") || !strings.Contains(text(p), "go-y は go を要るが、transpilers にない") {
		t.Errorf("CFG_REQ12 のメッセージ:\n%s", text(p))
	}
	p = load(unit("a", "gen/a", "go", "go-y"))
	want(p, "CFG_REQ12")
	// CFG_REQ13: 基底がない（相乗りだけ）、基底が二つ
	p = load(unit("a", "gen/a", "go-b", "go-x"))
	want(p, "CFG_REQ12")
	p = load(unit("a", "gen/a", "go", "go-b"))
	want(p, "CFG_REQ13")
	if !strings.Contains(text(p), "基底（マニフェストの requires に、トランスパイラへの依存がないトランスパイラ）が二つ以上ある: go、go-b") || p.Units[0].Base != "" {
		t.Errorf("CFG_REQ13 のメッセージ:\n%s", text(p))
	}
	// CFG_REQ8: 同じ名前のトランスパイラを二つのプラグインが提供している。使っていなければ出ない
	manifest(t, dir, "other", [2]string{"go-x", "requires = [\"missing\"]\n"})
	want(load(unit("a", "gen/a", "go")), "")
	p = load(unit("a", "gen/a", "go", "go-x"))
	want(p, "CFG_REQ8") // 解決できなかったトランスパイラの requires は見ず（CFG_REQ12 なし）、CFG_REQ13 も出さない
	if !strings.Contains(text(p), "kit（plugins/kit/hozo-plugin.toml）、other（plugins/other/hozo-plugin.toml）") {
		t.Errorf("CFG_REQ8 のメッセージ:\n%s", text(p))
	}
	if p.Units[0].Transpilers[1].Plugin.Name != "kit" { // 以降の処理は、探した順で最初のプラグインのもの
		t.Errorf("Plugin = %s", p.Units[0].Transpilers[1].Plugin.Name)
	}
}

// TestSeams は plugins/language/spec/config.hozo「継ぎ目」: 単位の継ぎ目は、単位のトランスパイラのマニフェストの seams を合わせたもの。
// 同じ単位の二つのトランスパイラが同じデコレータを宣言していれば CFG_REQ16（単位とデコレータの組ごとに一つ）。別の単位なら
// 重なってよい。解決できなかったトランスパイラの seams は見ない。View の config に、単位ごとの継ぎ目が載る。
func TestSeams(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	manifest(t, dir, "kit", [2]string{"go", ""},
		[2]string{"go-rate", "requires = [\"go\"]\nseams = [\"rate.limited\", \"rate.slow\"]\n"},
		[2]string{"go-trace", "requires = [\"go\"]\nseams = [\"trace.span\", \"rate.limited\"]\n"},
		[2]string{"go-base-seam", "seams = [\"own.dec\"]\n"})
	load := func(units string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+units)
		return Load(dir, "", nil)
	}
	// 宣言されているか（rate.limited というデコレータがあるか）、付いているかは確かめない
	p := load(unit("a", "gen/a", "go", "go-rate") + unit("a", "gen/b", "go", "go-trace") + unit("a", "gen/c", "go-base-seam"))
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	if got := p.Units[0].Seams; len(got) != 2 || got["rate.limited"] != "go-rate" || got["rate.slow"] != "go-rate" {
		t.Errorf("Units[0].Seams = %v", got)
	}
	if got := p.Units[1].Seams; len(got) != 2 || got["rate.limited"] != "go-trace" { // 別の単位なら、別のトランスパイラが宣言してよい
		t.Errorf("Units[1].Seams = %v", got)
	}
	if got := p.Units[2].Seams; got["own.dec"] != "go-base-seam" { // 基底も宣言できる
		t.Errorf("Units[2].Seams = %v", got)
	}
	views := p.Views()
	if got := views[0]["a"].Config.Seams; len(got) != 2 || got["rate.limited"] != "go-rate" {
		t.Errorf("View.config.seams = %v", got)
	}
	// namespaces[N] の要素ごとに、その単位の継ぎ目を持つ
	if got := views[0]["a"].Namespaces["a"]; len(got) != 3 || got[1].Seams["rate.limited"] != "go-trace" || len(got[2].Seams) != 1 {
		t.Errorf("View.namespaces[a] = %+v", got)
	}
	// CFG_REQ16: 同じ単位の二つのトランスパイラが rate.limited を宣言している。継ぎ目は、設定の順で最初のもの
	p = load(unit("a", "gen/a", "go", "go-trace", "go-rate"))
	if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ16" || p.Diags[0].File != "hozo.toml" {
		t.Fatalf("codes = %v, want [CFG_REQ16]\n%s", got, text(p))
	}
	if !strings.Contains(text(p), "デコレータ rate.limited の継ぎ目を宣言している: go-trace、go-rate") || p.Units[0].Seams["rate.limited"] != "go-trace" {
		t.Errorf("CFG_REQ16 のメッセージ:\n%s（Seams = %v）", text(p), p.Units[0].Seams)
	}
	// 解決できなかった（CFG_REQ8 の）トランスパイラの seams は見ない
	manifest(t, dir, "other", [2]string{"go-rate", "requires = [\"go\"]\nseams = [\"trace.span\"]\n"})
	p = load(unit("a", "gen/a", "go", "go-trace", "go-rate"))
	if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ8" {
		t.Fatalf("codes = %v, want [CFG_REQ8]\n%s", got, text(p))
	}
}

// TestLanguageOptions は plugins/language/spec/plugin-protocol.hozo「マニフェスト」の language_options（決定 LANG_ADR17）: 単位の
// 言語固有のオプションは、単位のトランスパイラのうち、マニフェストに表 language_options を書いたものの表を、トランスパイラの
// 名前ごとに集めたもの。中身は確かめず、そのまま渡す。書いていないトランスパイラの鍵はない。解決できなかったトランスパイラの表は見ない。
// View の config と、namespaces[N] の要素ごとに、その単位のものが載る。
func TestLanguageOptions(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	manifest(t, dir, "kit", [2]string{"go", ""},
		[2]string{"go-fill", "requires = [\"go\"]\n\n[transpiler.language_options]\nfills = [\"validate\"]\nlevel = 2\n"},
		[2]string{"go-plain", "requires = [\"go\"]\n"})
	load := func(units string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+units)
		return Load(dir, "", nil)
	}
	p := load(unit("a", "gen/a", "go", "go-fill", "go-plain") + unit("a", "gen/b", "go", "go-plain"))
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	want := map[string]map[string]any{"go-fill": {"fills": []any{"validate"}, "level": int64(2)}}
	if got := p.Units[0].LanguageOptions; !reflect.DeepEqual(got, want) {
		t.Errorf("Units[0].LanguageOptions = %v", got)
	}
	if got := p.Units[1].LanguageOptions; got == nil || len(got) != 0 { // 書いたトランスパイラがない単位は、空（null ではない）
		t.Errorf("Units[1].LanguageOptions = %#v", got)
	}
	views := p.Views()
	wantIR := ir.TranspilerOptions{"go-fill": ir.Options(want["go-fill"])}
	if got := views[0]["a"].Config.LanguageOptions; !reflect.DeepEqual(got, wantIR) {
		t.Errorf("View.config.languageOptions = %v", got)
	}
	// namespaces[N] の要素ごとに、その単位の言語固有のオプションを持つ
	if got := views[0]["a"].Namespaces["a"]; len(got) != 2 || !reflect.DeepEqual(got[0].LanguageOptions, wantIR) || got[1].LanguageOptions == nil || len(got[1].LanguageOptions) != 0 {
		t.Errorf("View.namespaces[a] = %+v", got)
	}
	// 解決できなかった（CFG_REQ8 の）トランスパイラの表は見ない
	manifest(t, dir, "other", [2]string{"go-fill", "requires = [\"go\"]\n"})
	p = load(unit("a", "gen/a", "go", "go-fill"))
	if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ8" || len(p.Units[0].LanguageOptions) != 0 {
		t.Fatalf("codes = %v, want [CFG_REQ8], LanguageOptions = %v\n%s", got, p.Units[0].LanguageOptions, text(p))
	}
}

// TestViewConfig は View の config（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）: index、base、options、seams。
// オプションの値は hozo.toml のテーブルのままで、書いていないトランスパイラのキーはない。
func TestViewConfig(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	manifest(t, dir, "kit", [2]string{"go", ""}, [2]string{"go-x", "requires = [\"go\"]\nseams = [\"a.dec\"]\n"})
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/first")+
		unit("a", "gen/a", "go-x", "go")+"\n[emit.options.go-x]\nvalidate = true\nmax = 3\n")
	p := LoadWith(Options{Root: dir})
	if len(p.Diags) != 1 || p.Diags[0].Code != "CFG_REQ7" { // 一つ目の単位のトランスパイラ t はない
		t.Fatalf("diags:\n%s", text(p))
	}
	c := p.Views()[1]["a"].Config
	if int(c.Index) != 2 || c.Base != "go" || c.Language != "go" || c.Out != "gen/a" || c.Dir != "gen/a" ||
		strings.Join(c.Transpilers, ",") != "go-x,go" || c.Seams["a.dec"] != "go-x" || len(c.Options) != 1 ||
		c.Options["go-x"]["validate"] != true || c.Options["go-x"]["max"] != int64(3) {
		t.Errorf("config = %+v", c)
	}
}

// TestHomes は CFG_REQ15（plugins/language/spec/config.hozo「型の置き場」）: 出力が使う宣言の名前空間が、その単位の基底の出力を持たない。
// 語彙の名前空間の型も同じ規則で、使うなら、その名前空間の単位を置く。表の各行は main/internal/check の TestCfg22。
func TestHomes(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "type.hozo"), "namespace type {\n  export model User { id: string; }\n}\n")
	write(t, filepath.Join(dir, "server.hozo"), "namespace server {\n  @http.status(404)\n  export exception Gone;\n  export fn get(): type.User throws Gone, http.BadRequest;\n}\n")
	// go は @http.status を解釈する（解釈するトランスパイラがいなければ CFG_REQ19: このテストが見るものではない）
	manifest(t, dir, "kit", [2]string{"go", "interprets = [\"http.status\"]\n"}, [2]string{"go-b", "interprets = [\"http.status\"]\n"})
	// 語彙 http の宣言は、語彙を配るだけのプラグインから読む（plugins/language/spec/vocab.hozo「読み込み」）
	vocabtest.Install(t, filepath.Join(dir, "plugins"), "http")
	load := func(units string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\n\n"+units)
		return Load(dir, "", nil)
	}
	p := load(unit("server", "gen/server", "go"))
	if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ15,CFG_REQ15" {
		t.Fatalf("codes = %v, want [CFG_REQ15 CFG_REQ15]\n%s", got, text(p))
	}
	for _, want := range []string{
		`1 番目の [[emit]]（namespace = "server"）は type.User を使うが、type を出力する go の単位がない。[[emit]] namespace = "type"、transpilers = ["go"] の単位を足す`,
		`http.BadRequest を使うが、http を出力する go の単位がない`,
	} {
		if !strings.Contains(text(p), want) {
			t.Errorf("want %q in:\n%s", want, text(p))
		}
	}
	// 型だけの名前空間と、語彙の名前空間に単位を置けば通る（plugins/language/spec/config.hozo「単位の対象」）
	p = load(unit("server", "gen/server", "go") + unit("type", "gen/type", "go") + unit("http", "gen/http", "go"))
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	if v := p.Views()[2]["http"]; v == nil || !v.InUnit("http.BadRequest") {
		t.Error("語彙の名前空間の単位が出力を持たない")
	}
	// 基底の違う単位は、置き場にならない
	p = load(unit("server", "gen/server", "go") + unit("type", "gen/type", "go-b") + unit("http", "gen/http", "go"))
	if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ15" {
		t.Fatalf("codes = %v, want [CFG_REQ15]\n%s", got, text(p))
	}
}

// TestDiscoveryEnvironmentComesFromCaller は plugins/language/spec/plugin-protocol.hozo「探索」の 2 と 3: プロジェクトの外でプラグインを探す場所
// （HOZO_PLUGIN_PATH とホーム）は、呼ぶ側が Options で渡したものだけ。プロセスの環境変数とホームディレクトリは読まない
// （読めば、テストや検査の結果が実行する人の環境に入っているプラグインに左右される）。
func TestDiscoveryEnvironmentComesFromCaller(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	fakePlugin(t, dir, "t", "go", "", okResult, 0)
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a"))

	// プロセスの環境に、壊れたマニフェストのあるディレクトリを向ける。読めば MAN_REQ3 が出る
	hostilePath, hostileHome := t.TempDir(), t.TempDir()
	write(t, filepath.Join(hostilePath, "broken", "hozo-plugin.toml"), "name = \n")
	write(t, filepath.Join(hostileHome, ".hozo", "plugins", "broken-home", "hozo-plugin.toml"), "name = \n")
	t.Setenv("HOZO_PLUGIN_PATH", hostilePath)
	t.Setenv("HOME", hostileHome)
	t.Setenv("USERPROFILE", hostileHome)
	for name, p := range map[string]*Project{
		"Load":     Load(dir, "", nil),
		"LoadWith": LoadWith(Options{Root: dir}),
	} {
		if len(p.Diags) != 0 || len(p.Plugins) != 1 || p.Plugins[0].Name != "t" {
			t.Errorf("%s がプロセスの環境を読んだ: plugins = %d\n%s", name, len(p.Plugins), text(p))
		}
	}

	// 渡せば探す。順は plugin_dirs、PluginPath、Home（同じ名前は近いものだけ）
	envDir, home := t.TempDir(), t.TempDir()
	// env-t と home-t は、基底 t に相乗りする（一つの単位は、基底をちょうど一つ持つ）
	manifest := func(name, transpiler string) string {
		return "name = \"" + name + "\"\nwasm = \"plugin.wasm\"\nprotocol = \"0.43\"\n\n[[transpiler]]\nname = \"" + transpiler + "\"\nlanguage = \"go\"\nrequires = [\"t\"]\n"
	}
	write(t, filepath.Join(envDir, "from-env", "hozo-plugin.toml"), manifest("from-env", "env-t"))
	write(t, filepath.Join(envDir, "t", "hozo-plugin.toml"), "name = \n") // plugin_dirs の t が先なので読まない
	write(t, filepath.Join(home, ".hozo", "plugins", "from-home", "hozo-plugin.toml"), manifest("from-home", "home-t"))
	write(t, filepath.Join(home, ".hozo", "plugins", "from-env", "hozo-plugin.toml"), "name = \n") // PluginPath の from-env が先
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+
		"[[emit]]\nnamespace = \"a\"\ntranspilers = [\"t\", \"env-t\", \"home-t\"]\nout = \"gen/a\"\n")
	p := LoadWith(Options{Root: dir, PluginPath: t.TempDir() + string(filepath.ListSeparator) + envDir, Home: home})
	var names []string
	for _, pl := range p.Plugins {
		names = append(names, pl.Name)
	}
	if len(p.Diags) != 0 || strings.Join(names, ",") != "t,from-env,from-home" || len(p.Units) != 1 || len(p.Units[0].Transpilers) != 3 {
		t.Errorf("plugins = %v\n%s", names, text(p))
	}
	// 渡さなければ、env-t と home-t を提供するプラグインは入っていない（CFG_REQ7）
	if got := strings.Join(codes(Load(dir, "", nil).Diags), ","); got != "CFG_REQ7,CFG_REQ7" {
		t.Errorf("codes = %v, want CFG_REQ7,CFG_REQ7", got)
	}
	// 渡した場所の壊れたマニフェストは、使っていなくても報告する（MAN_REQ3）
	p = LoadWith(Options{Root: dir, PluginPath: hostilePath, Home: hostileHome})
	if got := strings.Join(codes(p.Diags), ","); !strings.Contains(got, "MAN_REQ3,MAN_REQ3") {
		t.Errorf("codes = %v, want MAN_REQ3 が二つ\n%s", got, text(p))
	}
}

// TestManifestDiagnosticsOfInstalledPlugins は plugins/language/spec/plugin-protocol.hozo「探索」: 読めないマニフェスト（MAN_REQ3）と name の違う
// マニフェスト（MAN_REQ2）は使っていなくても報告し、protocol の不一致（MAN_REQ1）は使うプラグインにだけ報告する。
func TestManifestDiagnosticsOfInstalledPlugins(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	fakePlugin(t, dir, "t", "go", "", okResult, 0)
	write(t, filepath.Join(dir, "plugins", "old", "hozo-plugin.toml"), "name = \"old\"\nwasm = \"plugin.wasm\"\nprotocol = \"0.1\"\n\n[[transpiler]]\nname = \"old\"\nlanguage = \"go\"\n")
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a"))
	// 古いプラグインは入っているだけなら何も言わない
	p := Load(dir, "", nil)
	if len(p.Diags) != 0 {
		t.Fatalf("使っていない古いプラグインに診断が出た:\n%s", text(p))
	}
	// 使えば MAN_REQ1（CFG_REQ7 ではない: 名前は解決できている）
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a", "old"))
	p = Load(dir, "", nil)
	if got := strings.Join(codes(p.Diags), ","); got != "MAN_REQ1" || p.Diags[0].File != "plugins/old/hozo-plugin.toml" {
		t.Fatalf("codes = %v, want [MAN_REQ1]\n%s", got, text(p))
	}
	// 読めないマニフェストと name の違うマニフェストは、使っていなくても報告する
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a"))
	write(t, filepath.Join(dir, "plugins", "broken", "hozo-plugin.toml"), "name = \n")
	write(t, filepath.Join(dir, "plugins", "renamed", "hozo-plugin.toml"), "name = \"other\"\nwasm = \"plugin.wasm\"\nprotocol = \"0.43\"\n")
	p = Load(dir, "", nil)
	if got := strings.Join(codes(p.Diags), ","); got != "MAN_REQ3,MAN_REQ2" {
		t.Fatalf("codes = %v, want [MAN_REQ3 MAN_REQ2]\n%s", got, text(p))
	}
	// なくした書き方 command のマニフェスト（MAN_REQ5）も、使っていなくても報告する。メッセージは、新しい書き方（wasm）を示す
	write(t, filepath.Join(dir, "plugins", "legacy", "hozo-plugin.toml"), "name = \"legacy\"\ncommand = [\"go\", \"run\", \"example.com/legacy\"]\nwasm = \"plugin.wasm\"\nprotocol = \"0.43\"\n")
	p = Load(dir, "", nil)
	if got := strings.Join(codes(p.Diags), ","); got != "MAN_REQ3,MAN_REQ5,MAN_REQ2" {
		t.Fatalf("codes = %v, want [MAN_REQ3 MAN_REQ5 MAN_REQ2]\n%s", got, text(p))
	}
	if d := p.Diags[1]; d.File != "plugins/legacy/hozo-plugin.toml" || !strings.Contains(d.Message, "wasm = ") || p.Errors() != 3 {
		t.Errorf("MAN_REQ5 = %+v（errors = %d）", d, p.Errors())
	}
}

// TestUnitIn は plugins/language/spec/config.hozo「in」: in は読むファイルを変えず、単位の対象の宣言（Unit.Files、View.files）だけを絞る。
// in に合うファイルに宣言を持たない名前空間は、その単位では出力しない。どのファイルにも合わなければ CFG_REQ11。
func TestUnitIn(t *testing.T) {
	dir := t.TempDir()
	fakePlugin(t, dir, "t", "go", "", okResult, 0)
	write(t, filepath.Join(dir, "shop", "api.hozo"), "namespace shop {\n  model Item { id: string; }\n  fn open(item: Item);\n}\n")
	// batch.hozo は同じ名前空間 shop の続きと、子の名前空間 shop.jobs。検査は in によらず全体に掛かる（Item を参照できる）
	// 語彙のファイル（語彙を配るだけのプラグイン fs を、設定の vocabularies で読む）
	vocabtest.Install(t, filepath.Join(dir, "plugins"), "fs")
	write(t, filepath.Join(dir, "shop", "batch.hozo"), "namespace shop {\n  fn nightly(item: Item);\n}\nnamespace shop.jobs {\n  fn sweep();\n}\n")
	in := func(globs string) string {
		return "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"fs\"]\n\n" + "[[emit]]\nin = [" + globs + "]\nnamespace = \"shop\"\ntranspilers = [\"t\"]\nout = \"gen/api\"\n" + unit("shop", "gen/all")
	}
	write(t, filepath.Join(dir, "hozo.toml"), in(`"shop/api.hozo"`))
	p := Load(dir, "", nil)
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	if got := strings.Join(p.Sources, ","); got != "shop/api.hozo,shop/batch.hozo" {
		t.Fatalf("Sources = %v（in は読むファイルを変えない）", got)
	}
	// Files は、in に合ったユーザーのファイルの後に、語彙のファイル（in によらず、いつも合ったものとして扱う）
	if got := userFiles(p.Units[0].Files); got != "shop/api.hozo" {
		t.Errorf("Units[0].Files = %v", got)
	}
	if got := userFiles(p.Units[1].Files); got != "shop/api.hozo,shop/batch.hozo" {
		t.Errorf("Units[1].Files = %v（in を省けば読み込んだすべてのファイル）", got)
	}
	if all := strings.Join(p.Units[0].Files, ","); all != "shop/api.hozo,hozo:plugin/fs/spec/fs.hozo" {
		t.Errorf("Units[0].Files = %v（語彙のファイルがない）", all)
	}
	views := p.Views()
	// 単位 0 は shop だけ（shop.jobs は in に合うファイルに宣言がない）。単位 1 は両方
	if len(views[0]) != 1 || views[0]["shop"] == nil || len(views[1]) != 2 {
		t.Fatalf("Views = %v", views)
	}
	v := views[0]["shop"]
	if userFiles(v.Files) != "shop/api.hozo" || !v.InUnit("shop.open") || v.InUnit("shop.nightly") {
		t.Errorf("View.files = %v, InUnit(open) = %v, InUnit(nightly) = %v", v.Files, v.InUnit("shop.open"), v.InUnit("shop.nightly"))
	}
	if v.Program.Lookup("shop.nightly") == nil {
		t.Error("View.program に in の外の宣言がない（Program は全体そのまま）")
	}
	// glob（** と *）
	write(t, filepath.Join(dir, "hozo.toml"), in(`"shop/**/*.hozo"`))
	if p = Load(dir, "", nil); len(p.Diags) != 0 || userFiles(p.Units[0].Files) != "shop/api.hozo,shop/batch.hozo" {
		t.Errorf("glob: Files = %v\n%s", p.Units[0].Files, text(p))
	}
	// CFG_REQ11: in がどのファイルにも合わない（空の in も同じ）
	for _, globs := range []string{`"api/**/*.hozo"`, `"shop/api.txt", "nope.hozo"`, ``} {
		write(t, filepath.Join(dir, "hozo.toml"), in(globs))
		p = Load(dir, "", nil)
		if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ11" || p.Diags[0].File != "hozo.toml" {
			t.Errorf("in = [%s]: codes = %v, want [CFG_REQ11]\n%s", globs, got, text(p))
		}
		if len(p.Views()[0]) != 0 {
			t.Errorf("in = [%s]: 何にも合わない単位が出力を持つ", globs)
		}
	}
}

// userFiles は files のうち、ユーザーのファイル（語彙でないもの）を「,」でつないだもの。
func userFiles(files []string) string {
	var out []string
	for _, f := range files {
		if !strings.HasPrefix(f, "hozo:") {
			out = append(out, f)
		}
	}
	return strings.Join(out, ",")
}

// TestUninterpreted は CFG_REQ19（plugins/language/spec/config.hozo「解釈するトランスパイラ」）: 本体のない、@hint でないデコレータが、単位の対象の宣言に
// 付いているが、設定のどの単位のトランスパイラも、解釈しない。見るのは、設定の全体（別の単位のトランスパイラが解釈していれば、
// 出ない）。同じ宣言を二つの単位が対象にしていても一度だけ。in の外の宣言と、単位のない設定には、出ない。
// 場合ごとの例は apps/lint/tests/rules/CFG_REQ19。
func TestUninterpreted(t *testing.T) {
	dir := t.TempDir()
	manifest(t, dir, "kit", [2]string{"plain", ""}, [2]string{"reads", "requires = [\"plain\"]\ninterprets = [\"a.mark\"]\nseams = [\"a.wrap\"]\n"})
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  decorator fn wrap();\n  decorator fn mark();\n  @wrap @mark fn f();\n}\n")
	write(t, filepath.Join(dir, "b.hozo"), "namespace a {\n  @mark fn g();\n}\n")
	write(t, filepath.Join(dir, "c.hozo"), "namespace c {\n  fn h();\n}\n")
	warnings := func(units string) []string {
		t.Helper()
		write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+units)
		p := Load(dir, "", nil)
		var out []string
		for _, d := range p.Diags {
			if d.Code != "CFG_REQ19" || d.Severity != diag.Warning || d.Span == nil {
				t.Fatalf("diags:\n%s", text(p))
			}
			pos := p.Files.Position(d.Span.File, d.Span.Start)
			out = append(out, p.Files.Path(d.Span.File)+":"+strconv.Itoa(pos.Line)+":"+strconv.Itoa(pos.Col))
		}
		return out
	}
	cases := []struct {
		name, units string
		want        []string
	}{
		{"どのトランスパイラも解釈しない", unit("a", "gen/a", "plain"), []string{"a.hozo:4:3", "a.hozo:4:9", "b.hozo:2:3"}},
		{"同じ宣言を、二つの単位が対象にしても、一度だけ", unit("a", "gen/a", "plain") + unit("a", "gen/a2", "plain"), []string{"a.hozo:4:3", "a.hozo:4:9", "b.hozo:2:3"}},
		{"同じ単位のトランスパイラが解釈する（interprets と seams）", unit("a", "gen/a", "plain", "reads"), nil},
		{"別の単位のトランスパイラが解釈する", unit("a", "gen/a", "plain") + unit("c", "gen/c", "plain", "reads"), nil},
		{"in の外の宣言には、出ない", "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"plain\"]\nout = \"gen/a\"\nin = [\"a.hozo\"]\n", []string{"a.hozo:4:3", "a.hozo:4:9"}},
		{"単位のない設定には、出ない", "", nil},
	}
	for _, c := range cases {
		if got := warnings(c.units); strings.Join(got, ",") != strings.Join(c.want, ",") {
			t.Errorf("%s: CFG_REQ19 = %v, want %v", c.name, got, c.want)
		}
	}
}

// TestUnsupported は CFG_REQ2（plugins/language/spec/config.hozo「診断」）: 単位のトランスパイラの unsupported にあるデコレータが、その単位の
// 対象の宣言に付いている。同じ宣言を二つの単位が対象にしていても一度だけ。in の外の宣言には出ない。
func TestUnsupported(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "plugins", "t", "hozo-plugin.toml"),
		"name = \"t\"\nwasm = \"plugin.wasm\"\nprotocol = \"0.43\"\n\n[[transpiler]]\nname = \"t\"\nlanguage = \"go\"\nunsupported = [\"a.legacy\"]\n\n[[transpiler]]\nname = \"u\"\nlanguage = \"go\"\n")
	// legacy は @hint: どのトランスパイラも解釈しないが、CFG_REQ19 は出ない（このテストが見るのは CFG_REQ2 だけ）
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  @hint decorator fn legacy();\n  @legacy fn f();\n}\n")
	write(t, filepath.Join(dir, "b.hozo"), "namespace a {\n  @legacy fn g();\n}\n")
	count := func(units string) int {
		t.Helper()
		write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+units)
		p := Load(dir, "", nil)
		n := 0
		for _, d := range p.Diags {
			if d.Code != "CFG_REQ2" || d.Severity != diag.Warning {
				t.Fatalf("diags:\n%s", text(p))
			}
			n++
		}
		return n
	}
	if n := count(unit("a", "gen/a")); n != 2 {
		t.Errorf("CFG_REQ2 = %d, want 2（f と g）", n)
	}
	// 二つの単位が同じ宣言を対象にしていても、同じ位置の診断は一度だけ
	if n := count(unit("a", "gen/a") + unit("a", "gen/a2")); n != 2 {
		t.Errorf("CFG_REQ2 with two units = %d, want 2", n)
	}
	// in の外の宣言（b.hozo の g）には出ない
	if n := count("[[emit]]\nin = [\"a.hozo\"]\nnamespace = \"a\"\ntranspilers = [\"t\"]\nout = \"gen/a\"\n"); n != 1 {
		t.Errorf("CFG_REQ2 with in = %d, want 1（f だけ）", n)
	}
	// unsupported を持たないトランスパイラだけの単位には出ない
	if n := count(unit("a", "gen/a", "u")); n != 0 {
		t.Errorf("CFG_REQ2 with another transpiler = %d, want 0", n)
	}
}

// readerPlugin は、にせものの語彙のプラグイン（[read] を持ち、トランスパイラを持たない）を plugins/<name> に置く。namespaces は、
// 読み解く語彙の名前空間、response は、direction "read" の応答、protocol は、マニフェストの protocol。
func readerPlugin(t *testing.T, dir, name, protocol, response string, namespaces ...string) {
	t.Helper()
	pluginDir := filepath.Join(dir, "plugins", name)
	fakeplugin.Install(t, pluginDir)
	write(t, filepath.Join(pluginDir, "response.json"), response)
	write(t, filepath.Join(pluginDir, "hozo-plugin.toml"),
		"name = \""+name+"\"\nwasm = "+fakeplugin.WasmTOML+"\nprotocol = \""+protocol+"\"\n\n[read]\nnamespaces = [\""+strings.Join(namespaces, "\", \"")+"\"]\n")
}

// TestVocabularyPlugins は plugins/language/spec/plugin-protocol.hozo「語彙のプラグイン」「read」: 頼むのは、仕様が、その語彙のデコレータを使っている
// ときだけで、単位がなくても頼む。一度の実行で、一回。errors は error の診断、warnings は warning の診断（code がなければ PLG_REQ4、あれば、そのコード）。語彙のプラグインが
// error を返したら、emit は、頼まない。protocol の合わない語彙のプラグイン（MAN_REQ1）は、頼むときにだけ、報告する。
func TestVocabularyPlugins(t *testing.T) {
	// 印は @hint: トランスパイラ pick は解釈しないが、CFG_REQ19 は出ない（このテストが見るのは、語彙のプラグインへの頼みごと）
	const vocabulary = "namespace voc {\n  /** 印 */\n  @hint\n  decorator fn mark();\n  /** フィールドの印 */\n  @hint\n  decorator tag for field;\n}\n"
	const marked = "namespace a {\n  /** f */\n  @voc.mark\n  export fn f();\n}\n"
	const plain = "namespace a {\n  /** f */\n  export fn f();\n}\n"
	const bad = `{"errors":[{"code":"VOC-1","at":"a.f","message":"bad use"}],"warnings":[{"at":"a.f","message":"hint"},{"code":"VOC_REQ2","at":"a.f","message":"coded hint"}]}`
	const good = `{"errors":[],"warnings":[{"at":"a.f","message":"hint"}]}`
	setup := func(t *testing.T, spec, response, protocol string, units bool) string {
		dir := t.TempDir()
		write(t, filepath.Join(dir, "voc.hozo"), vocabulary)
		write(t, filepath.Join(dir, "a.hozo"), spec)
		readerPlugin(t, dir, "reader", protocol, response, "voc", "other")
		readerPlugin(t, dir, "unused", ir.Version, bad, "nowhere")
		fakePlugin(t, dir, "pick", "go", "", `{"files":[{"path":"@DIR@/pick.txt","content":"@NS@"}],"warnings":[]}`, 0)
		config := pluginDirs
		if units {
			config += unit("a", "gen/a", "pick")
		}
		write(t, filepath.Join(dir, "hozo.toml"), config)
		return dir
	}

	t.Run("単位がなくても、頼む", func(t *testing.T) {
		dir := setup(t, marked, bad, ir.Version, false)
		p := LoadWith(Options{Root: dir})
		if p.RunErr != nil {
			t.Fatalf("RunErr = %v", p.RunErr)
		}
		if len(p.Readers) != 1 || p.Readers[0].Name != "reader" || !p.NeedsPlugins() {
			t.Fatalf("Readers = %+v, NeedsPlugins = %v", p.Readers, p.NeedsPlugins())
		}
		got := text(p)
		for _, want := range []string{"a.hozo:3:3: error[VOC-1]: bad use", "a.hozo:3:3: warning[PLG_REQ4]: reader: hint", "a.hozo:3:3: warning[VOC_REQ2]: coded hint"} {
			if !strings.Contains(got, want) {
				t.Errorf("診断に %q がない:\n%s", want, got)
			}
		}
		// 使っていない語彙のプラグインには、頼まない。一度の実行で、一回
		if n, m := launches(t, dir, "reader"), launches(t, dir, "unused"); n != 1 || m != 0 {
			t.Errorf("起動 = reader %d 回、unused %d 回（期待は 1 回と 0 回）", n, m)
		}
		// 要求は、direction "read" と、spec（単位がないので、namespaces は空）だけ
		data, err := os.ReadFile(filepath.Join(dir, "plugins", "reader", "requests.jsonl"))
		if err != nil {
			t.Fatal(err)
		}
		var req map[string]json.RawMessage
		if err := json.Unmarshal(bytes.TrimSpace(data), &req); err != nil {
			t.Fatalf("要求が一つでない: %v\n%s", err, data)
		}
		var spec struct {
			Version    string                     `json:"version"`
			Namespaces map[string]json.RawMessage `json:"namespaces"`
			Program    json.RawMessage            `json:"program"`
		}
		if err := json.Unmarshal(req["spec"], &spec); err != nil {
			t.Fatal(err)
		}
		if string(req["direction"]) != `"read"` || string(req["protocol"]) != `"`+ir.Version+`"` || len(req) != 3 ||
			spec.Version != ir.Version || spec.Namespaces == nil || len(spec.Namespaces) != 0 || !bytes.Contains(spec.Program, []byte(`"a.f"`)) {
			t.Errorf("要求 = %s", data)
		}
	})

	t.Run("フィールドのデコレータでも、頼む", func(t *testing.T) {
		dir := setup(t, "namespace a {\n  model M {\n    @voc.tag id: string;\n  }\n  /** f */\n  export fn f();\n}\n", good, ir.Version, false)
		if p := LoadWith(Options{Root: dir}); len(p.Readers) != 1 || launches(t, dir, "reader") != 1 {
			t.Errorf("Readers = %+v（%v）", p.Readers, codes(p.Diags))
		}
	})

	t.Run("使っていなければ、頼まない", func(t *testing.T) {
		dir := setup(t, plain, bad, ir.Version, true)
		p := LoadWith(Options{Root: dir})
		if len(p.Readers) != 0 || p.Errors() != 0 || launches(t, dir, "reader") != 0 || launches(t, dir, "pick") != 1 {
			t.Errorf("Readers = %+v, 診断 = %v", p.Readers, codes(p.Diags))
		}
	})

	t.Run("error を返したら、emit は頼まない", func(t *testing.T) {
		dir := setup(t, marked, bad, ir.Version, true)
		p := LoadWith(Options{Root: dir})
		if !strings.Contains(text(p), "error[VOC-1]: bad use") || len(p.Answers) != 0 {
			t.Errorf("診断 = %v, Answers = %d", codes(p.Diags), len(p.Answers))
		}
		if n, m := launches(t, dir, "reader"), launches(t, dir, "pick"); n != 1 || m != 0 {
			t.Errorf("起動 = reader %d 回、pick %d 回（期待は 1 回と 0 回）", n, m)
		}
	})

	t.Run("error がなければ、emit を頼む", func(t *testing.T) {
		dir := setup(t, marked, good, ir.Version, true)
		p := LoadWith(Options{Root: dir})
		if p.Errors() != 0 || len(p.Answers) != 1 || !strings.Contains(text(p), "warning[PLG_REQ4]: reader: hint") {
			t.Errorf("診断 = %v, Answers = %d\n%s", codes(p.Diags), len(p.Answers), text(p))
		}
		if n, m := launches(t, dir, "reader"), launches(t, dir, "pick"); n != 1 || m != 1 {
			t.Errorf("起動 = reader %d 回、pick %d 回（期待は 1 回ずつ）", n, m)
		}
	})

	t.Run("仕様に error があれば、頼まない", func(t *testing.T) {
		dir := setup(t, "namespace a {\n  /** f */\n  @voc.mark\n  export fn f(): Missing;\n}\n", bad, ir.Version, false)
		p := LoadWith(Options{Root: dir})
		if p.Errors() == 0 || strings.Contains(text(p), "VOC-1") || launches(t, dir, "reader") != 0 {
			t.Errorf("診断 = %v", codes(p.Diags))
		}
	})

	t.Run("NoPlugins なら、頼まない", func(t *testing.T) {
		dir := setup(t, marked, bad, ir.Version, false)
		p := LoadWith(Options{Root: dir, NoPlugins: true})
		// 頼む相手は、分かっている（言語サーバーが、裏の check を走らせるかを決める）
		if len(p.Readers) != 1 || !p.NeedsPlugins() || p.Errors() != 0 || launches(t, dir, "reader") != 0 {
			t.Errorf("Readers = %+v, 診断 = %v", p.Readers, codes(p.Diags))
		}
	})

	t.Run("protocol の合わないものは、頼むときにだけ MAN_REQ1", func(t *testing.T) {
		dir := setup(t, marked, good, "0.1", true)
		p := LoadWith(Options{Root: dir})
		if got := codes(p.Diags); len(got) != 1 || got[0] != "MAN_REQ1" {
			t.Errorf("使っているとき: 診断 = %v（期待は MAN_REQ1 だけ）\n%s", got, text(p))
		}
		if n, m := launches(t, dir, "reader"), launches(t, dir, "pick"); n != 0 || m != 0 || p.NeedsPlugins() == false {
			t.Errorf("起動 = reader %d 回、pick %d 回（期待は、どちらも 0 回）。NeedsPlugins = %v", n, m, p.NeedsPlugins())
		}
		dir = setup(t, plain, good, "0.1", true)
		if p := LoadWith(Options{Root: dir}); p.Errors() != 0 || len(p.Answers) != 1 {
			t.Errorf("使っていないとき: 診断 = %v（期待は、なし）", codes(p.Diags))
		}
	})

	t.Run("形の違う応答は MalformedOutput", func(t *testing.T) {
		dir := setup(t, marked, `{"errors":[]}`, ir.Version, true)
		p := LoadWith(Options{Root: dir})
		if !errors.Is(p.RunErr, hostplugin.ErrMalformedOutput) || launches(t, dir, "pick") != 0 {
			t.Errorf("RunErr = %v", p.RunErr)
		}
	})

	t.Run("read を実装していなければ MAN_REQ4", func(t *testing.T) {
		dir := setup(t, marked, `{"error":{"code":"unsupported","message":"direction \"read\" is not supported"}}`, ir.Version, true)
		write(t, filepath.Join(dir, "plugins", "reader", "exit"), "2")
		p := LoadWith(Options{Root: dir})
		if got := codes(p.Diags); p.RunErr != nil || len(got) != 1 || got[0] != "MAN_REQ4" || launches(t, dir, "pick") != 0 {
			t.Errorf("診断 = %v, RunErr = %v（期待は MAN_REQ4 だけ。emit は、頼まない）\n%s", got, p.RunErr, text(p))
		}
	})

	t.Run("設定なしなら、頼まない", func(t *testing.T) {
		dir := setup(t, marked, bad, ir.Version, false)
		if err := os.Remove(filepath.Join(dir, "hozo.toml")); err != nil {
			t.Fatal(err)
		}
		p := LoadWith(Options{Root: dir, PluginPath: filepath.Join(dir, "plugins")})
		if !p.NoConfig || len(p.Readers) != 0 || p.NeedsPlugins() || launches(t, dir, "reader") != 0 {
			t.Errorf("NoConfig = %v, Readers = %+v", p.NoConfig, p.Readers)
		}
	})
}

// TestRequiresPlugins は CFG_REQ18 と CFG_REQ21（plugins/language/spec/config.hozo「基底と相乗り」「診断」）: requires に書いた名前が、トランスパイラか、プラグインかは、
// 相手のマニフェストが提供するもので決まる。トランスパイラでない名前のプラグインが、入っていなければ CFG_REQ18（仕様が、その語彙を
// 使っているかには、よらない）。トランスパイラの名前で、それを提供しない、別のプラグインの名前でもあれば CFG_REQ21。
func TestRequiresPlugins(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  /** f */\n  export fn f();\n}\n")
	fakePlugin(t, dir, "base", "go", "", `{"files":[],"warnings":[]}`, 0)
	write(t, filepath.Join(dir, "plugins", "needs", "hozo-plugin.toml"), "name = \"needs\"\nwasm = \"plugin.wasm\"\nprotocol = \""+ir.Version+"\"\n\n"+
		"[[transpiler]]\nname = \"x\"\nlanguage = \"go\"\nrequires = [\"base\", \"voc\", \"db\"]\n\n"+
		"[[transpiler]]\nname = \"y\"\nlanguage = \"go\"\nrequires = [\"base\", \"voc\"]\n")
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a", "base", "x", "y"))
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	got := text(p)
	for _, want := range []string{
		"hozo.toml: error[CFG_REQ18]: 1 番目の [[emit]]（namespace = \"a\"、out = \"gen/a\"）の x、y は、voc を要るが、その名前のトランスパイラも、プラグインも、入っていない",
		"hozo.toml: error[CFG_REQ18]: 1 番目の [[emit]]（namespace = \"a\"、out = \"gen/a\"）の x は、db を要るが、その名前のトランスパイラも、プラグインも、入っていない",
	} {
		if !strings.Contains(got, want) {
			t.Errorf("診断に %q がない:\n%s", want, got)
		}
	}
	if n := strings.Count(got, "error["); n != 2 {
		t.Errorf("診断が %d 件（期待は、CFG_REQ18 が、名前ごとに一つ: 2 件。基底は base 一つなので、CFG_REQ13 は出ない）\n%s", n, got)
	}
	// その名前のプラグインを入れれば、出ない。語彙を配らないプラグインは、protocol が合うかを見ない（入っているかだけ）
	readerPlugin(t, dir, "voc", "0.1", `{"errors":[],"warnings":[]}`, "voc")
	readerPlugin(t, dir, "db", ir.Version, `{"errors":[],"warnings":[]}`, "db")
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if p.Errors() != 0 {
		t.Fatalf("プラグインを入れた後の診断 = %v\n%s", codes(p.Diags), text(p))
	}
	// x と y は、相乗りのまま（プラグインへの依存は、基底かどうかを変えない）: 単位の基底は base
	if p.Units[0].Base != "base" {
		t.Errorf("単位の基底 = %q（期待は base）", p.Units[0].Base)
	}
	// トランスパイラ x と同じ名前の、別のプラグイン x: requires = ["x"] が、どちらを指すか、決められない
	write(t, filepath.Join(dir, "plugins", "rider", "hozo-plugin.toml"), "name = \"rider\"\nwasm = \"plugin.wasm\"\nprotocol = \""+ir.Version+"\"\n\n"+
		"[[transpiler]]\nname = \"z\"\nlanguage = \"go\"\nrequires = [\"base\", \"x\"]\n")
	readerPlugin(t, dir, "x", ir.Version, `{"errors":[],"warnings":[]}`, "xs")
	write(t, filepath.Join(dir, "hozo.toml"), pluginDirs+unit("a", "gen/a", "base", "x", "y", "z"))
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if got := strings.Join(codes(p.Diags), ","); got != "CFG_REQ21" {
		t.Errorf("名前が当たったときの診断 = %s（期待は CFG_REQ21 一つ）\n%s", got, text(p))
	}
}

// TestContractsAreNotUnitTargets は plugins/language/spec/config.hozo「単位の対象」の、約束の名前空間: 語彙を読むプラグインが、マニフェストの contracts に
// 書いた名前空間は、どの単位の対象にもならない。namespace = "http" の単位は、http を出力し、その下の http.contracts を出力しない。
// 宣言は、読み込まれている（名前で指せる）。
func TestContractsAreNotUnitTargets(t *testing.T) {
	dir := t.TempDir()
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  model M { id: string; }\n}\n")
	manifest(t, dir, "kit", [2]string{"go", ""})
	vocabtest.Install(t, filepath.Join(dir, "plugins"), "http")
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\n\n"+
		unit("a", "gen/a", "go")+unit("http", "gen/http", "go")+unit("http.contracts", "gen/contracts", "go"))
	p := Load(dir, "", nil)
	if p.Errors() != 0 {
		t.Fatalf("診断:\n%s", text(p))
	}
	views := p.Views()
	if len(views) != 3 || views[1]["http"] == nil {
		t.Fatalf("http の単位が、http を出力しない: %v", views)
	}
	for i, unitViews := range views {
		if unitViews["http.contracts"] != nil {
			t.Errorf("%d 番目の単位が、約束の名前空間 http.contracts を出力する", i+1)
		}
	}
	if p.Sema.Program.Namespace("http.contracts") == nil {
		t.Error("約束の名前空間 http.contracts の宣言が、読み込まれていない")
	}
}

// otherSpec は、相手のプロジェクトの仕様（plugins/language/spec/config.hozo「別の場所の定義」）: export の宣言（export の op、型、例外、分類、
// デコレータ）、署名の宣言（put の署名が名指しする、効果 save、状態 items）、読まれない宣言（Secret、Draft、Line、helper、check、
// draft、read count、状態 log）。効果 save の引数の型 Draft と、read count の結果の型 Line は、export を持たない。
const otherSpec = `namespace b {
  /** 品物 */
  export model Item { id: string; }
  model Secret { id: string; }
  model Draft { id: string; }
  model Line { id: string; }
  export scalar Code extends string;
  export union Either { Left: Item; Right: Code; }
  export exception Missing;
  export classify Kind of never { Big; Small; }
  export decorator fn traced();
  state items: list<Item>;
  state log: list<Item>;
  /**
   * 保存する。
   *
   * @param draft 保存するもの
   */
  effect fn save(draft: Draft): effects items.post;
  effect fn record(item: Item): effects log.post;
  read fn count(): Line[] reads items;
  fn check(all: Line[], item: Item): Draft throws Missing;
  fn helper(): string;
  @traced
  export fn put(item: Item): Item
    reads count
    effects save
  {
    val all = count();
    val draft = check(all, item);
    save(draft);
    return item;
  }
}
`

// twoProjects は、読む側 a と、相手 b を、一時ディレクトリの下に並べて置き、読む側のルートを返す。読む側の hozo.toml は、
// [hozo] projects = ["../b"] に extra を続けたもの。
func twoProjects(t *testing.T, readerSpec, extra string) string {
	t.Helper()
	top := t.TempDir()
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "spec", "b.hozo"), otherSpec)
	write(t, filepath.Join(top, "a", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n"+extra)
	write(t, filepath.Join(top, "a", "a.hozo"), readerSpec)
	return filepath.Join(top, "a")
}

// located は、診断を「コード@ファイル」の列にする（位置のある診断は、その位置のファイル）。
func located(p *Project) []string {
	var out []string
	for _, d := range p.Diags {
		file := d.File
		if d.Span != nil {
			file = p.Files.Path(d.Span.File)
		}
		out = append(out, d.Code+"@"+file)
	}
	return out
}

// TestImports は plugins/language/spec/config.hozo「別の場所の定義」の imports: ルートの外の .hozo を、このプロジェクトの定義として読む。
// パスは、ルートからの相対パス。どのファイルにも合わない glob は CFG_REQ24。sources にも合うファイルは、一度だけ読む。
func TestImports(t *testing.T) {
	top := t.TempDir()
	dir := filepath.Join(top, "a")
	write(t, filepath.Join(top, "shared", "types.hozo"), "namespace shared {\n  model User { id: string; }\n}\n")
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f(u: shared.User);\n}\n")
	manifest(t, dir, "kit", [2]string{"go", ""})
	load := func(hozo, units string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\n"+hozo+"\n"+units)
		return LoadWith(Options{Root: dir, NoPlugins: true})
	}
	// 読まなければ、shared.User は、ない
	if p := load("", ""); strings.Join(codes(p.Diags), ",") != "RES_REQ1" {
		t.Fatalf("imports なし: codes = %v, want [RES_REQ1]\n%s", codes(p.Diags), text(p))
	}
	p := load("imports = [\"../shared/*.hozo\"]\n", unit("a", "gen/a", "go")+unit("shared", "gen/shared", "go"))
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	if got := strings.Join(p.Sources, ","); got != "../shared/types.hozo,a.hozo" {
		t.Errorf("Sources = %s, want ../shared/types.hozo,a.hozo", got)
	}
	m, ok := p.Sema.Program.Lookup("shared.User").(ir.Model)
	if !ok || m.Span.File != "../shared/types.hozo" || m.Project != nil {
		t.Errorf("shared.User = %+v", m)
	}
	// 読む側の定義: 単位の対象になり、単位のファイルに入る
	if v := p.Views()[1]["shared"]; v == nil || !v.InUnit("shared.User") {
		t.Error("imports で読んだ名前空間の単位が、出力を持たない")
	}
	if got := userFiles(p.Units[0].Files); got != "../shared/types.hozo,a.hozo" {
		t.Errorf("Units[0].Files = %s", got)
	}
	// in は、imports で読んだファイルにも、同じに当たる
	p = load("imports = [\"../shared/*.hozo\"]\n", "[[emit]]\nin = [\"../shared/*.hozo\"]\nnamespace = \"shared\"\ntranspilers = [\"go\"]\nout = \"gen/shared\"\n")
	if len(p.Diags) != 0 || userFiles(p.Units[0].Files) != "../shared/types.hozo" {
		t.Errorf("in: Files = %s\n%s", userFiles(p.Units[0].Files), text(p))
	}
	// glob を書かないパスも、読む
	if p := load("imports = [\"../shared/types.hozo\"]\n", ""); len(p.Diags) != 0 {
		t.Errorf("パス: diags:\n%s", text(p))
	}
	// どのファイルにも合わない glob は、glob ごとに CFG_REQ24
	p = load("imports = [\"../shared/*.hozo\", \"../none/*.hozo\", \"../shared/absent.hozo\"]\n", "")
	if got := strings.Join(located(p), ","); got != "CFG_REQ24@hozo.toml,CFG_REQ24@hozo.toml" {
		t.Fatalf("located = %v, want CFG_REQ24 二つ\n%s", got, text(p))
	}
	if !strings.Contains(text(p), `"../none/*.hozo"`) || !strings.Contains(text(p), `"../shared/absent.hozo"`) {
		t.Errorf("メッセージに glob がない:\n%s", text(p))
	}
	// sources にも合うファイルは、一度だけ読む（二度読めば RES_REQ6）
	write(t, filepath.Join(dir, "local", "extra.hozo"), "namespace a {\n  model Extra { id: string; }\n}\n")
	p = load("imports = [\"local/*.hozo\", \"../shared/*.hozo\", \"../shared/types.hozo\"]\n", "")
	if len(p.Diags) != 0 || strings.Join(p.Sources, ",") != "../shared/types.hozo,a.hozo,local/extra.hozo" {
		t.Errorf("Sources = %v\n%s", p.Sources, text(p))
	}
	// 言語サーバーの開いている文書（overlay）は、imports で読むファイルにも当たる
	p = LoadWith(Options{Root: dir, NoPlugins: true, Overlay: map[string][]byte{
		filepath.Join(top, "shared", "types.hozo"): []byte("namespace shared {\n  model Renamed { id: string; }\n}\n"),
	}})
	if strings.Join(codes(p.Diags), ",") != "RES_REQ1" {
		t.Errorf("overlay: codes = %v, want [RES_REQ1]\n%s", codes(p.Diags), text(p))
	}
}

// TestProjectsShownDeclarations は plugins/language/spec/config.hozo「別の場所の定義」の projects（決定 LANG_ADR404）: 読む側の仕様から、
// 名前で書けるのは、相手の export の宣言（export の op、型、例外、分類、デコレータ）だけ。export のない op と型、署名の宣言
// （効果、read、状態）は RES_REQ1。
func TestProjectsShownDeclarations(t *testing.T) {
	dir := twoProjects(t, `namespace a {
  /** @see b.Kind */
  model Box { item: b.Item; code: b.Code; either: b.Either; }
  @b.traced
  fn leaf(item: b.Item): b.Item throws b.Missing;
  fn run(item: b.Item): b.Item {
    return b.put(item);
  }
}
`, "")
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	for name, spec := range map[string]string{
		"export のない型":   "namespace a {\n  fn f(s: b.Secret);\n}\n",
		"export のない op": "namespace a {\n  fn f(): string {\n    return b.helper();\n  }\n}\n",
		"効果":            "namespace a {\n  fn f(item: b.Item):\n    effects b.save\n  {\n    b.put(item);\n  }\n}\n",
		"read":          "namespace a {\n  fn f(item: b.Item):\n    reads b.count\n  {\n    b.put(item);\n  }\n}\n",
		"状態":            "namespace a {\n  fn f(item: b.Item):\n    reads b.items\n  {\n    b.put(item);\n  }\n}\n",
		"読まれない状態":       "namespace a {\n  fn f(item: b.Item):\n    reads b.log\n  {\n    b.put(item);\n  }\n}\n",
	} {
		write(t, filepath.Join(dir, "a.hozo"), spec)
		p := LoadWith(Options{Root: dir, NoPlugins: true})
		if got := strings.Join(located(p), ","); got != "RES_REQ1@a.hozo" {
			t.Errorf("%s: located = %v, want [RES_REQ1@a.hozo]\n%s", name, got, text(p))
		}
	}
}

// TestProjectsIR は plugins/language/spec/ir-spec.hozo「Program」の Program.projects と、宣言の project（決定 LANG_ADR76）: 相手から読んだ
// 宣言は、project を持ち、decorators は空。op は、body も、reads / effects の節も持たず、signature は、相手の解析が計算したもの。
// 効果は、引数を持たない。read は、op の署名からは、読まない。読む側の配線が、
// 相手の op を呼べば、読む側の op の署名に、相手の op の例外、効果、読む状態が入る。相手の、export のない op と型は、IR にない。
func TestProjectsIR(t *testing.T) {
	dir := twoProjects(t, "namespace a {\n  fn run(item: b.Item): b.Item {\n    return b.put(item);\n  }\n}\n", "")
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	prog := p.Sema.Program
	if len(prog.Projects) != 1 || prog.Projects[0].Dir != "../b" || !prog.Projects[0].Direct {
		t.Fatalf("Program.Projects = %+v", prog.Projects)
	}
	wantSig := ir.Signature{
		Exceptions:     []string{"b.Missing"},
		Effects:        ir.NamedEffects("b.save"),
		Relations:      []ir.SignatureRelation{{Exception: "b.Missing", Effect: ir.NamedEffect{Effect: "b.save"}, State: ir.Prevented}},
		SuccessEffects: []ir.SuccessEffect{{Effect: ir.NamedEffect{Effect: "b.save"}, State: ir.Kept}},
		Reads:          []string{"b.items"},
	}
	put, ok := prog.Lookup("b.put").(ir.Op)
	if !ok {
		t.Fatal("b.put が IR にない")
	}
	if put.Body != nil || put.Project == nil || *put.Project != 0 || len(put.Decorators) != 0 || !put.Exported ||
		len(put.Reads) != 0 || len(put.Effects) != 0 ||
		put.Span.File != "../b/spec/b.hozo" || !reflect.DeepEqual(put.Signature, wantSig) {
		t.Errorf("b.put = %+v", put)
	}
	run, _ := prog.Lookup("a.run").(ir.Op)
	if run.Project != nil || !reflect.DeepEqual(run.Signature, wantSig) {
		t.Errorf("a.run: project = %v, signature = %+v\nwant %+v", run.Project, run.Signature, wantSig)
	}
	// export の宣言と、署名の宣言は、project を持って、IR にある
	for _, fqn := range []string{"b.Item", "b.Code", "b.Either", "b.Missing", "b.Kind", "b.traced", "b.put", "b.save", "b.items"} {
		d := prog.Lookup(fqn)
		if d == nil {
			t.Errorf("%s が IR にない", fqn)
			continue
		}
		if base := ir.Base(d); base.Project == nil || *base.Project != 0 || len(base.Decorators) != 0 || base.Span.File != "../b/spec/b.hozo" {
			t.Errorf("%s = %+v", fqn, base)
		}
	}
	if m, _ := prog.Lookup("b.Item").(ir.Model); m.Description == nil || m.Description.Summary != "品物" {
		t.Errorf("b.Item の説明 = %+v", m.Description)
	}
	// 効果は、引数を持たない（引数の型 b.Draft は、export を持たない）。宛先は、持つ
	if save, _ := prog.Lookup("b.save").(ir.Effect); len(save.Params) != 0 || strings.Join(save.Writes, ",") != "b.items" ||
		save.Description == nil || len(save.Description.Params) != 0 {
		t.Errorf("b.save = %+v", save)
	}
	// export のない op と型、read、署名が名指ししない効果と状態は、ない
	for _, fqn := range []string{"b.Secret", "b.Draft", "b.Line", "b.helper", "b.check", "b.count", "b.log", "b.record"} {
		if prog.Lookup(fqn) != nil {
			t.Errorf("%s が IR にある", fqn)
		}
	}
	// 読む側の宣言は、project を持たない
	if d := prog.Lookup("a.run"); ir.Base(d).Project != nil {
		t.Error("a.run が project を持つ")
	}
}

// TestProjectsNamespacesOpen は決定 LANG_ADR404 と plugins/language/spec/resolve.hozo「名前空間の併合と重複」: 名前空間は、プロジェクトをまたいで
// 開いている。読む側の宣言と、相手から読んだ宣言（署名の宣言を含む）が、同じ名前なら RES_REQ6（位置は、読む側の宣言）。
// 相手の、読まない宣言とは、ぶつからない。二つの相手から読んだ宣言が、同じ名前なら、位置は hozo.toml。
func TestProjectsNamespacesOpen(t *testing.T) {
	// 同じ名前空間に書ける。相手の、読まない宣言（Secret、helper、log）と同じ名前も、書ける
	dir := twoProjects(t, "namespace b {\n  model Mine { item: Item; }\n  model Secret { id: string; }\n  fn helper(): string;\n  state log: list<Mine>;\n}\n", "")
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	if d := p.Sema.Program.Lookup("b.Secret"); d == nil || ir.Base(d).Project != nil {
		t.Errorf("b.Secret = %+v", d)
	}
	for name, spec := range map[string]string{
		"export の宣言": "namespace b {\n  model Item { id: string; }\n}\n",
		"署名の宣言":      "namespace b {\n  state items: list<string>;\n}\n",
	} {
		write(t, filepath.Join(dir, "a.hozo"), spec)
		p := LoadWith(Options{Root: dir, NoPlugins: true})
		if got := strings.Join(located(p), ","); got != "RES_REQ6@a.hozo" {
			t.Errorf("%s: located = %v, want [RES_REQ6@a.hozo]\n%s", name, got, text(p))
		}
	}
	// 相手のファイルが、読む側のファイルより、後ろに並ぶとき（相手が、読む側のルートの下）も、位置は、読む側の宣言
	inner := t.TempDir()
	write(t, filepath.Join(inner, "z", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(inner, "z", "z.hozo"), "namespace b {\n  export model Item { id: string; }\n}\n")
	write(t, filepath.Join(inner, "hozo.toml"), "[hozo]\nsources = [\"a.hozo\"]\nprojects = [\"z\"]\n")
	write(t, filepath.Join(inner, "a.hozo"), "namespace b {\n  model Item { id: string; }\n  model Use { item: Item; }\n}\n")
	p = LoadWith(Options{Root: inner, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "RES_REQ6@a.hozo" {
		t.Errorf("相手が後ろ: located = %v, want [RES_REQ6@a.hozo]\n%s", got, text(p))
	}
	if m, _ := p.Sema.Program.Lookup("b.Item").(ir.Model); m.Project == nil {
		t.Error("相手が後ろ: 表に残った b.Item が、読む側の宣言")
	}
	// 絶対パスで書いた相手は、頭の / を落とした場所に hozo.toml があっても、読まない
	abs := t.TempDir()
	write(t, filepath.Join(abs, "z", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(abs, "z", "z.hozo"), "namespace b {\n  export model Item { id: string; }\n}\n")
	write(t, filepath.Join(abs, "hozo.toml"), "[hozo]\nsources = [\"a.hozo\"]\nprojects = [\"/z\"]\n")
	write(t, filepath.Join(abs, "a.hozo"), "namespace a {\n  model Use { id: string; }\n}\n")
	p = LoadWith(Options{Root: abs, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "CFG_REQ22@hozo.toml" {
		t.Errorf("絶対パスの相手: located = %v, want [CFG_REQ22@hozo.toml]\n%s", got, text(p))
	}
	if !strings.Contains(text(p), `"/z"`) || p.Sema.Program.Lookup("b.Item") != nil {
		t.Errorf("絶対パスの相手: 診断が書いた綴りを言わないか、相手を読んだ\n%s", text(p))
	}
	// 二つの相手から読んだ宣言が、同じ名前
	top := filepath.Dir(dir)
	write(t, filepath.Join(top, "c", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "c", "c.hozo"), "namespace b {\n  export model Item { id: string; }\n}\n")
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\"../b\", \"../c\"]\n")
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f();\n}\n")
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "RES_REQ6@hozo.toml" {
		t.Fatalf("located = %v, want [RES_REQ6@hozo.toml]\n%s", got, text(p))
	}
	if !strings.Contains(text(p), "b.Item") {
		t.Errorf("メッセージに、宣言の名前がない:\n%s", text(p))
	}
}

// TestProjectsUnreadable は CFG_REQ22（決定 LANG_ADR518）: 相手のディレクトリに hozo.toml がない、相手の解析に error がある、
// 相手の export の宣言が使う語彙を、読む側が読んでいない。相手ごとに一つで、相手の診断は、読む側には出ない。
func TestProjectsUnreadable(t *testing.T) {
	dir := twoProjects(t, "namespace a {\n  fn f();\n}\n", "")
	top := filepath.Dir(dir)
	check := func(name, wantIn string) {
		t.Helper()
		p := LoadWith(Options{Root: dir, NoPlugins: true})
		if got := strings.Join(located(p), ","); got != "CFG_REQ22@hozo.toml" {
			t.Fatalf("%s: located = %v, want [CFG_REQ22@hozo.toml]\n%s", name, got, text(p))
		}
		if !strings.Contains(p.Diags[0].Message, "../b") || !strings.Contains(p.Diags[0].Message, wantIn) {
			t.Errorf("%s: メッセージ %q に、相手のディレクトリ ../b と、理由 %q がない", name, p.Diags[0].Message, wantIn)
		}
	}
	// 相手の解析に error が二つ: 読む側には、一つだけ
	write(t, filepath.Join(top, "b", "spec", "b.hozo"), "namespace b {\n  export fn f(x: Nowhere, y: Nowhere);\n}\n")
	check("相手に error", "2")
	// hozo.toml がない
	if err := os.Remove(filepath.Join(top, "b", "hozo.toml")); err != nil {
		t.Fatal(err)
	}
	check("hozo.toml がない", "hozo.toml")
	// ディレクトリがない
	if err := os.RemoveAll(filepath.Join(top, "b")); err != nil {
		t.Fatal(err)
	}
	check("ディレクトリがない", "hozo.toml")
	// 相手の export の宣言が、読む側の読んでいない語彙の型を使う
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), "namespace b {\n  export fn f(): string throws http.BadRequest;\n}\n")
	vocabtest.Install(t, filepath.Join(top, "b", "plugins"), "http")
	check("語彙を読んでいない", "http")
	// 読む側も読めば、通る
	vocabtest.Install(t, filepath.Join(dir, "plugins"), "http")
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\nprojects = [\"../b\"]\n")
	if p := LoadWith(Options{Root: dir, NoPlugins: true}); len(p.Diags) != 0 {
		t.Errorf("語彙を読んだ: diags:\n%s", text(p))
	}
}

// TestProjectsCycle は CFG_REQ23（決定 LANG_ADR518）: projects が輪になる（自分を読む、互いに読む）。
func TestProjectsCycle(t *testing.T) {
	dir := twoProjects(t, "namespace a {\n  fn f();\n}\n", "")
	top := filepath.Dir(dir)
	// 互いに読む
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\nprojects = [\"../a\"]\n")
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "CFG_REQ23@hozo.toml" {
		t.Fatalf("互いに読む: located = %v, want [CFG_REQ23@hozo.toml]\n%s", got, text(p))
	}
	if !strings.Contains(p.Diags[0].Message, ". → ../b → .") {
		t.Errorf("メッセージ %q に、輪（. → ../b → .）がない", p.Diags[0].Message)
	}
	// 自分を読む
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\".\"]\n")
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "CFG_REQ23@hozo.toml" {
		t.Fatalf("自分を読む: located = %v, want [CFG_REQ23@hozo.toml]\n%s", got, text(p))
	}
	// 相手の先の輪（b と c が、互いに読む）は、読む側の輪ではない: 相手 b が読めない
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\nprojects = [\"../c\"]\n")
	write(t, filepath.Join(top, "c", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "c", "c.hozo"), "namespace c {\n  fn f();\n}\n")
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "CFG_REQ22@hozo.toml" {
		t.Fatalf("相手の先の輪: located = %v, want [CFG_REQ22@hozo.toml]\n%s", got, text(p))
	}
}

// TestProjectsTransitive は決定 LANG_ADR404: 相手が projects で読んでいる宣言も、読む側は、読む（Program.projects に、direct が偽で
// 入る）。名前で書けるのは、読む側が、自分の projects に書いた相手の、export の宣言だけ。
func TestProjectsTransitive(t *testing.T) {
	top := t.TempDir()
	dir := filepath.Join(top, "a")
	write(t, filepath.Join(top, "c", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "c", "c.hozo"), "namespace c {\n  export model Money { amount: int; }\n  model Private { id: string; }\n}\n")
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\nprojects = [\"../c\"]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), "namespace b {\n  export model Price { money: c.Money; }\n}\n")
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f(p: b.Price);\n}\n")
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	prog := p.Sema.Program
	if len(prog.Projects) != 2 || prog.Projects[0].Dir != "../b" || !prog.Projects[0].Direct ||
		prog.Projects[1].Dir != "../c" || prog.Projects[1].Direct {
		t.Fatalf("Program.Projects = %+v", prog.Projects)
	}
	money, ok := prog.Lookup("c.Money").(ir.Model)
	if !ok || money.Project == nil || *money.Project != 1 || money.Span.File != "../c/c.hozo" {
		t.Errorf("c.Money = %+v", money)
	}
	if prog.Lookup("c.Private") != nil {
		t.Error("c.Private が IR にある")
	}
	// 読む側は、c を projects に書いていないので、c の宣言を、名前で書けない
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f(m: c.Money);\n}\n")
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "RES_REQ1@a.hozo" {
		t.Fatalf("located = %v, want [RES_REQ1@a.hozo]\n%s", got, text(p))
	}
	// 書けば、書ける（Program.projects は、設定に書いた順で、どちらも direct）
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\"../b\", \"../c\"]\n")
	p = LoadWith(Options{Root: dir, NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	if ps := p.Sema.Program.Projects; len(ps) != 2 || ps[0].Dir != "../b" || ps[1].Dir != "../c" || !ps[1].Direct {
		t.Errorf("Program.Projects = %+v", ps)
	}
}

// TestProjectsUnits は plugins/language/spec/config.hozo「別の場所の定義」「型の置き場」（決定 LANG_ADR76）: 相手から読んだ宣言は、読む側の、どの単位の
// 対象にもならない。Program.projects の namespaces は、相手の単位の設定で、out と dir は、読む側のルートからの相対パス。読む側の
// 単位が使う、相手の型の置き場は、相手の、同じ基底の単位から引く。なければ CFG_REQ15。
func TestProjectsUnits(t *testing.T) {
	dir := twoProjects(t, "namespace a {\n  fn f(item: b.Item);\n}\nnamespace b {\n  model Mine { id: string; }\n}\n", "")
	top := filepath.Dir(dir)
	manifest(t, dir, "kit", [2]string{"go", ""}, [2]string{"go-b", ""})
	manifest(t, filepath.Join(top, "b"), "kit", [2]string{"go", ""}, [2]string{"go-b", ""})
	load := func(readerUnits, otherUnits string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\nprojects = [\"../b\"]\n\n"+readerUnits)
		write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\nplugin_dirs = [\"plugins\"]\n\n"+otherUnits)
		return LoadWith(Options{Root: dir, NoPlugins: true})
	}
	p := load(unit("a", "gen/a", "go")+unit("b", "gen/b", "go"), unit("b", "out/first", "go-b")+unit("b", "out/b", "go"))
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	// 相手の単位の設定（相手の設定の順）。out と dir は、読む側のルートから
	confs := p.Sema.Program.Projects[0].Namespaces["b"]
	if len(confs) != 2 || confs[0].Base != "go-b" || confs[0].Out != "../b/out/first" || confs[0].Dir != "../b/out/first" ||
		confs[1].Base != "go" || confs[1].Out != "../b/out/b" || confs[1].Dir != "../b/out/b" || int(confs[1].Index) != 2 {
		t.Errorf("Projects[0].Namespaces[b] = %+v", confs)
	}
	// 読む側の単位（名前空間 b）の対象は、読む側の宣言だけ
	v := p.Views()[1]["b"]
	if v == nil || !v.InUnit("b.Mine") || v.InUnit("b.Item") {
		t.Errorf("名前空間 b の単位の対象が、読む側の宣言だけでない")
	}
	for _, f := range p.Units[1].Files {
		if strings.HasPrefix(f, "../b/") {
			t.Errorf("単位のファイルに、相手のファイル %s がある", f)
		}
	}
	// 読む側が、相手と同じ名前空間 b の、同じ基底の単位を持っていても、相手の型の置き場は、相手の単位: 相手になければ CFG_REQ15
	p = load(unit("a", "gen/a", "go")+unit("b", "gen/b", "go"), unit("b", "out/first", "go-b"))
	if got := strings.Join(located(p), ","); got != "CFG_REQ15@hozo.toml" {
		t.Fatalf("located = %v, want [CFG_REQ15@hozo.toml]\n%s", got, text(p))
	}
	if !strings.Contains(p.Diags[0].Message, "b.Item") || !strings.Contains(p.Diags[0].Message, "../b") {
		t.Errorf("メッセージ %q に、宣言 b.Item と、相手のディレクトリ ../b がない", p.Diags[0].Message)
	}
	// 相手が、単位を一つも持たない
	p = load(unit("a", "gen/a", "go"), "")
	if got := strings.Join(located(p), ","); got != "CFG_REQ15@hozo.toml" {
		t.Fatalf("located = %v, want [CFG_REQ15@hozo.toml]\n%s", got, text(p))
	}
}

// TestVocabularyOwners は plugins/language/spec/config.hozo「型の置き場」（決定 LANG_ADR506）: 語彙を読むプラグインのディレクトリに hozo.toml が
// あれば、その設定だけを読み、Program.vocabularyOwners に置く。namespaces は、その語彙が宣言する名前空間の単位の設定（持ち主の
// 設定の順）で、out と dir は、読む側のルートからの相対パス。読む側の単位が使う語彙の型は、持ち主の、同じ基底の単位が出力していれば、
// 読む側に単位がなくてよい。持ち主の設定に error があるか、プラグインのディレクトリが読む側のルートなら、持ち主として使わない。
// 語彙の名前空間を出力する単位のない持ち主は、Program.vocabularyOwners に入れない。
func TestVocabularyOwners(t *testing.T) {
	top := t.TempDir()
	dir := filepath.Join(top, "app")
	manifest(t, top, "kit", [2]string{"go", ""}, [2]string{"go-b", ""})
	vocabulary := func(name, units string) {
		write(t, filepath.Join(top, "plugins", name, "hozo-plugin.toml"), "name = \""+name+"\"\nprotocol = \"0.43\"\nvocabulary = [\"v.hozo\"]\n")
		write(t, filepath.Join(top, "plugins", name, "v.hozo"), "namespace "+name+" {\n  export model Thing { id: string; }\n}\nnamespace "+name+".inner {\n  export model Part { id: string; }\n}\n")
		write(t, filepath.Join(top, "plugins", name, "own.hozo"), "namespace "+name+"own {\n  export model Kept { id: string; }\n}\n")
		write(t, filepath.Join(top, "plugins", name, "hozo.toml"), "[hozo]\nsources = [\"own.hozo\"]\nplugin_dirs = [\"..\"]\nvocabularies = [\""+name+"\"]\n\n"+units)
	}
	vocabulary("owned", unit("owned", "out/first", "go-b")+unit("owned", "out/owned", "go")+unit("ownedown", "out/own", "go"))
	// 語彙の名前空間を出力する単位がない
	vocabulary("idle", unit("idleown", "out/own", "go"))
	// broken を go で出力する単位はあるが、もう一つの単位のトランスパイラを、どのプラグインも提供していない（設定の error。CFG_REQ7）
	vocabulary("broken", unit("broken", "out/broken", "go")+unit("broken", "out/other", "nosuch"))
	load := func(vocabularies, spec string) *Project {
		write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nplugin_dirs = [\"../plugins\"]\nvocabularies = ["+vocabularies+"]\n\n"+unit("a", "gen/a", "go"))
		write(t, filepath.Join(dir, "a.hozo"), spec)
		return LoadWith(Options{Root: dir, NoPlugins: true})
	}
	p := load(`"idle", "owned"`, "namespace a {\n  fn f(id: string): owned.Thing;\n  fn g(id: string): owned.inner.Part;\n}\n")
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	owners := p.Sema.Program.VocabularyOwners
	if len(owners) != 1 || owners[0].Plugin != "owned" || owners[0].Dir != "../plugins/owned" {
		t.Fatalf("Program.VocabularyOwners = %+v", owners)
	}
	// 語彙が宣言する名前空間だけ（持ち主の仕様の ownedown は入らない）。持ち主の設定の順
	if len(owners[0].Namespaces) != 2 {
		t.Errorf("VocabularyOwners[0].Namespaces のキーが owned と owned.inner の二つでない: %+v", owners[0].Namespaces)
	}
	confs := owners[0].Namespaces["owned"]
	if len(confs) != 2 || confs[0].Base != "go-b" || confs[0].Out != "../plugins/owned/out/first" || confs[0].Dir != "../plugins/owned/out/first" ||
		confs[1].Base != "go" || confs[1].Out != "../plugins/owned/out/owned" || confs[1].Dir != "../plugins/owned/out/owned" || int(confs[1].Index) != 2 {
		t.Errorf("VocabularyOwners[0].Namespaces[owned] = %+v", confs)
	}
	if inner := owners[0].Namespaces["owned.inner"]; len(inner) != 2 || inner[1].Dir != "../plugins/owned/out/owned/inner" {
		t.Errorf("VocabularyOwners[0].Namespaces[owned.inner] = %+v", inner)
	}
	// 持ち主の設定に error がある: 持ち主として使わず、読む側に単位がなければ CFG_REQ15
	p = load(`"broken"`, "namespace a {\n  fn f(id: string): broken.Thing;\n}\n")
	if got := strings.Join(located(p), ","); got != "CFG_REQ15@hozo.toml" {
		t.Fatalf("located = %v, want [CFG_REQ15@hozo.toml]\n%s", got, text(p))
	}
	if len(p.Sema.Program.VocabularyOwners) != 0 {
		t.Errorf("Program.VocabularyOwners = %+v（設定に error のある持ち主がある）", p.Sema.Program.VocabularyOwners)
	}
	// プラグインのディレクトリが、読む側のルート: 自分の単位が置き場
	own := LoadWith(Options{Root: filepath.Join(top, "plugins", "owned"), NoPlugins: true})
	if len(own.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(own))
	}
	if len(own.Sema.Program.VocabularyOwners) != 0 {
		t.Errorf("Program.VocabularyOwners = %+v（読む側のルートのプラグインがある）", own.Sema.Program.VocabularyOwners)
	}
}

// TestProjectsDecorators は決定 LANG_ADR404 の、相手の export のデコレータ: 宣言は、節も本体も、そのまま読む。節と本体が名指しする、
// 相手の効果と状態は、署名の宣言と同じに読む（読む側の仕様からは、名前で書けない）。読む側の op に付ければ、その op の署名に、
// デコレータの例外と効果が入る（効果を持つデコレータを付けられるのは、同じ名前空間の op: STATE_REQ2、DEC_REQ20）。
func TestProjectsDecorators(t *testing.T) {
	top := t.TempDir()
	dir := filepath.Join(top, "a")
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), `namespace b {
  export exception Denied;
  state audits: list<string>;
  state visits: list<string>;
  effect fn audit(): effects audits.post;
  effect fn visit(): effects visits.post;
  export decorator fn guarded(): throws Denied prevents effects;
  export decorator fn audited(next: fn) {
    audit();
    next();
  }
  export decorator fn visited(): effects visit;
}
`)
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(dir, "a.hozo"), "namespace b {\n  @guarded\n  @audited\n  @visited\n  fn f(): string;\n}\n")
	p := LoadWith(Options{Root: dir, NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	f, _ := p.Sema.Program.Lookup("b.f").(ir.Op)
	if got := strings.Join(f.Signature.Exceptions, ","); got != "b.Denied" {
		t.Errorf("b.f の例外 = %s, want b.Denied", got)
	}
	var effects []string
	for _, e := range f.Signature.Effects {
		effects = append(effects, ir.Text(e))
	}
	sort.Strings(effects)
	if got := strings.Join(effects, ","); got != "b.audit,b.visit" {
		t.Errorf("b.f の効果 = %s, want b.audit,b.visit", got)
	}
	for _, fqn := range []string{"b.audit", "b.audits", "b.visit", "b.visits"} {
		if d := p.Sema.Program.Lookup(fqn); d == nil || ir.Base(d).Project == nil {
			t.Errorf("%s が、project を持って、IR にない", fqn)
		}
	}
	if d, _ := p.Sema.Program.Lookup("b.audited").(ir.Decorator); d.Body == nil {
		t.Error("b.audited が、本体を持たない")
	}
}

// TestProjectsOtherIsNotChecked は plugins/language/spec/config.hozo「別の場所の定義」: 相手の仕様の検査は、相手のプロジェクトがする。読む側は、
// 相手から読んだ宣言を、検査し直さない: 読んでいないもの（デコレータの適用、op の本体）がないと成り立たない宣言でも、診断は出ない。
func TestProjectsOtherIsNotChecked(t *testing.T) {
	top := t.TempDir()
	dir := filepath.Join(top, "a")
	// b.get の @throws Gone は、付いたデコレータ door の outer throws で成り立つ（DOC_REQ1）。読む側は、その適用を読まない。
	// @see helper と、b.peek の @throws Lost は、読む側が読まない宣言を指す
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), `namespace b {
  export exception Gone;
  export decorator fn door(): outer throws Gone;
  /**
   * 取ってくる。
   *
   * @throws Gone 外から見たときだけ
   * @see helper
   */
  @door
  export fn get(): string;
  fn helper(): string;
  export exception Lost;
  decorator fn gate(): outer throws Lost;
  /** @throws Lost 外から見たときだけ */
  @gate
  export fn peek(): string;
}
`)
	if p := LoadWith(Options{Root: filepath.Join(top, "b"), NoPlugins: true}); len(p.Diags) != 0 {
		t.Fatalf("相手の診断:\n%s", text(p))
	}
	write(t, filepath.Join(dir, "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(dir, "a.hozo"), "namespace a {\n  fn f(): string {\n    return b.get();\n  }\n}\n")
	if p := LoadWith(Options{Root: dir, NoPlugins: true}); len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
}

// TestProjectsRowTransition は plugins/language/spec/config.hozo「別の場所の定義」の「効果は、行の引数だけを持つ」: 相手の、行の遷移（as）を持つ
// 効果は、行の引数（Effect.Row.Param）だけを持って、読む側に来る。ほかの引数（型 b.Note は、export を持たない）は、持たない。
// 読む側の op が、相手の op を呼べば、その効果が、読む側の op の署名に入る。
func TestProjectsRowTransition(t *testing.T) {
	top := t.TempDir()
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "spec", "b.hozo"), `namespace b {
  export model Order { id: string; }
  export classify Stage of Order { Accepted; InProduction; }
  model Note { text: string; }
  state orders: list<Order>;

  /**
   * 製造を始める。
   *
   * @param note 添える言葉
   * @param order 受けた注文
   */
  effect fn start(note: Note, order: Order on Stage.Accepted): effects orders.put as Stage.InProduction;

  fn note(): Note;
  export fn begin(order: Order on Stage.Accepted) {
    val n = note();
    start(n, order);
  }
}
`)
	write(t, filepath.Join(top, "a", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "a", "a.hozo"), "namespace a {\n  fn go(order: b.Order on b.Stage.Accepted) {\n    b.begin(order);\n  }\n}\n")
	p := LoadWith(Options{Root: filepath.Join(top, "a"), NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	prog := p.Sema.Program
	start, ok := prog.Lookup("b.start").(ir.Effect)
	if !ok {
		t.Fatal("b.start が IR にない")
	}
	stage, to := "b.Stage", "InProduction"
	wantRow := &ir.RowTransition{Param: "order", Classify: &stage, To: &to}
	if len(start.Params) != 1 || start.Params[0].Name != "order" || !reflect.DeepEqual(start.Row, wantRow) || start.Project == nil {
		t.Errorf("b.start: params = %+v, row = %+v, project = %v", start.Params, start.Row, start.Project)
	}
	if want := (ir.CaseType{Of: ir.RefType{Target: "b.Order"}, Classify: "b.Stage", Cases: []string{"Accepted"}}); len(start.Params) == 1 && !reflect.DeepEqual(start.Params[0].Type, ir.Type(want)) {
		t.Errorf("b.start の行の引数の型 = %+v", start.Params[0].Type)
	}
	if d := start.Description; d == nil || len(d.Params) != 1 || d.Params[0].Name != "order" {
		t.Errorf("b.start の説明 = %+v", d)
	}
	if prog.Lookup("b.Note") != nil {
		t.Error("b.Note が IR にある")
	}
	run, _ := prog.Lookup("a.go").(ir.Op)
	if !reflect.DeepEqual(run.Signature.Effects, ir.NamedEffects("b.start")) {
		t.Errorf("a.go の署名の効果 = %+v", run.Signature.Effects)
	}
}

// TestProjectsOuterSignature は plugins/language/spec/config.hozo「別の場所の定義」の「外から見た署名」: 相手の op を、その op の名前空間の外から
// 呼ぶ所では、読む側の検査は、外から見た署名（outer throws を含む）を使う。同じ名前空間から呼ぶ所では、Op.signature
// （outer throws を含まない）。IR の Op.signature は、どちらでも、内から見たもの。
func TestProjectsOuterSignature(t *testing.T) {
	top := t.TempDir()
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), `namespace b {
  export exception Gone;
  export decorator fn door(): outer throws Gone;
  @door
  export fn get(): string;
}
`)
	write(t, filepath.Join(top, "a", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "a", "a.hozo"), `namespace a {
  /** @throws b.Gone ない */
  fn f(): string {
    return b.get();
  }
}
namespace b {
  fn inner(): string {
    return get();
  }
}
`)
	p := LoadWith(Options{Root: filepath.Join(top, "a"), NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	prog := p.Sema.Program
	exceptions := func(fqn string) string {
		o, _ := prog.Lookup(fqn).(ir.Op)
		return strings.Join(o.Signature.Exceptions, ",")
	}
	if got := exceptions("a.f"); got != "b.Gone" {
		t.Errorf("a.f の例外 = %q, want b.Gone", got)
	}
	if got := exceptions("b.inner"); got != "" {
		t.Errorf("b.inner の例外 = %q, want なし", got)
	}
	if got := exceptions("b.get"); got != "" {
		t.Errorf("b.get の例外（IR は、内から見た署名） = %q, want なし", got)
	}
	// 相手を読む相手を、読む側が読んでも、同じ
	write(t, filepath.Join(top, "c", "hozo.toml"), "[hozo]\nprojects = [\"../a\", \"../b\"]\n")
	write(t, filepath.Join(top, "a", "a.hozo"), "namespace a {\n  export fn f(): string {\n    return b.get();\n  }\n}\n")
	write(t, filepath.Join(top, "c", "c.hozo"), "namespace c {\n  /** @throws b.Gone ない */\n  fn g(): string {\n    return a.f();\n  }\n}\n")
	q := LoadWith(Options{Root: filepath.Join(top, "c"), NoPlugins: true})
	if len(q.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(q))
	}
}

// TestProjectsDecoratorClauses は plugins/language/spec/check.hozo「export」の表のデコレータの行: export のデコレータの effects の節の効果が書き込む
// 状態の型は、export を持つ（相手だけで NS_REQ6）。持てば、読む側は、その型を読める。
func TestProjectsDecoratorClauses(t *testing.T) {
	spec := func(export string) string {
		return "namespace b {\n  " + export + "model Entry { id: string; }\n  state visits: list<Entry>;\n" +
			"  effect fn visit(): effects visits.post;\n  export decorator fn visited(): effects visit;\n}\n"
	}
	top := t.TempDir()
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), spec(""))
	write(t, filepath.Join(top, "a", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "a", "a.hozo"), "namespace b {\n  @visited\n  fn f(): string;\n}\n")
	b := LoadWith(Options{Root: filepath.Join(top, "b"), NoPlugins: true})
	if got := strings.Join(located(b), ","); got != "NS_REQ6@b.hozo" {
		t.Errorf("相手だけ: %s, want NS_REQ6@b.hozo\n%s", got, text(b))
	}
	write(t, filepath.Join(top, "b", "b.hozo"), spec("export "))
	if p := LoadWith(Options{Root: filepath.Join(top, "a"), NoPlugins: true}); len(p.Diags) != 0 {
		t.Errorf("diags:\n%s", text(p))
	}
}

// TestProjectsUnresolvableMessage は CFG_REQ22 の、相手の宣言を、読む側で解析できない場合のメッセージ: 足りない語彙が
// 見つからなければ、語彙のことは言わず、最初の error を引く（例は、読む側が、相手の名前空間に足した宣言が、
// 相手の宣言が指すグローバルの名前を隠す: 名前空間は、プロジェクトをまたいで開いている）。
func TestProjectsUnresolvableMessage(t *testing.T) {
	top := t.TempDir()
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), "export model Code { id: string; }\nnamespace b {\n  export model Item { code: Code; }\n}\n")
	write(t, filepath.Join(top, "a", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "a", "a.hozo"), "namespace b {\n  exception Code;\n}\n")
	p := LoadWith(Options{Root: filepath.Join(top, "a"), NoPlugins: true})
	if got := strings.Join(located(p), ","); got != "CFG_REQ22@hozo.toml" {
		t.Fatalf("%s, want CFG_REQ22@hozo.toml\n%s", got, text(p))
	}
	if msg := p.Diags[0].Message; strings.Contains(msg, "語彙") || !strings.Contains(msg, "../b/b.hozo:3: ") {
		t.Errorf("メッセージ = %s", msg)
	}
}

// TestProjectsDecoratorBody は plugins/language/spec/check.hozo「export」の「本体が名指しするもの」（決定 LANG_ADR404）: export のデコレータの
// 本体が直に呼ぶ op と、read の結果の型は、export を持つ（相手だけで NS_REQ6）。持てば、読む側は、そのデコレータを、自分の op に
// 付けられる: 本体が呼ぶ効果は、引数をすべて持って来て、読む側の op の署名に、デコレータの読む状態と効果が入る。
func TestProjectsDecoratorBody(t *testing.T) {
	spec := func(export string) string {
		return "namespace b {\n  " + export + "model Line { id: string; }\n  state lines: list<Line>;\n  state audits: list<string>;\n" +
			"  read fn all(): Line[] reads lines;\n  effect fn audit(msg: string): effects audits.post;\n  " + export + "fn check(n: int);\n" +
			"  state flag: single<string>;\n  export fn show(s: string);\n  ambient label: string;\n  ambient fallback: string;\n" +
			"  export model Shape { note: string; }\n  export exception Gone: Shape {\n    return { note: fallback };\n  }\n" +
			"  read fn find(key: Line): Line[] reads lines;\n  export decorator fn found(): reads find;\n" +
			"  export decorator fn logged(next: fn) {\n    all();\n    audit(\"called\");\n    check(1);\n    show(flag);\n    show(label);\n    next();\n  }\n}\n"
	}
	top := t.TempDir()
	write(t, filepath.Join(top, "b", "hozo.toml"), "[hozo]\n")
	write(t, filepath.Join(top, "b", "b.hozo"), spec(""))
	write(t, filepath.Join(top, "a", "hozo.toml"), "[hozo]\nprojects = [\"../b\"]\n")
	write(t, filepath.Join(top, "a", "a.hozo"), "namespace b {\n  fn g(): string;\n  @logged\n  fn f(): string {\n    return g();\n  }\n}\n")
	b := LoadWith(Options{Root: filepath.Join(top, "b"), NoPlugins: true})
	if got := strings.Join(located(b), ","); got != "NS_REQ6@b.hozo,NS_REQ6@b.hozo" || !strings.Contains(text(b), "model b.Line") || !strings.Contains(text(b), "op b.check") {
		t.Errorf("相手だけ: %s, want Line と check の NS_REQ6\n%s", got, text(b))
	}
	write(t, filepath.Join(top, "b", "b.hozo"), spec("export "))
	p := LoadWith(Options{Root: filepath.Join(top, "a"), NoPlugins: true})
	if len(p.Diags) != 0 {
		t.Fatalf("diags:\n%s", text(p))
	}
	prog := p.Sema.Program
	if audit, _ := prog.Lookup("b.audit").(ir.Effect); len(audit.Params) != 1 || audit.Params[0].Name != "msg" {
		t.Errorf("b.audit の引数 = %+v, want msg", audit.Params)
	}
	f, _ := prog.Lookup("b.f").(ir.Op)
	if got := strings.Join(f.Signature.Reads, ","); got != "b.lines,b.flag" {
		t.Errorf("b.f の読む状態 = %q, want b.lines,b.flag", got)
	}
	if !reflect.DeepEqual(f.Signature.Effects, ir.NamedEffects("b.audit")) {
		t.Errorf("b.f の効果 = %+v, want b.audit", f.Signature.Effects)
	}
}
