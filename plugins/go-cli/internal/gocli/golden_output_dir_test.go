package gocli

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// outputDir は hozo.gocli.Requirement.GOCLI_REQ1: 置き場と import パスは View.config.dir（Dir(U, N)）から求める。単位の namespace の子孫では、dir が out の
// サブディレクトリになっている。
func outputDir(t *testing.T) {
	var demo *ir.View
	for _, v := range loadViews(t, "commands") {
		if v.Viewer == "demo" {
			demo = v
		}
	}
	moved := *demo
	moved.Config.Out, moved.Config.Dir = "out", "out/sub/demo"
	moved.Namespaces = map[string][]ir.NamespaceConfig{"demo": {moved.Config}}
	files, diags, _ := emitViews(t, newRoot(t), []*ir.View{&moved})
	if len(diags) != 0 {
		t.Fatalf("診断 %+v", diags)
	}
	content, ok := files["out/sub/demo/cli/cli.go"]
	if !ok || !strings.Contains(content, "\t\""+modulePath+"/out/sub/demo\"\n") {
		t.Errorf("ファイル = %v（import パスは dir から）", sortedPaths(files))
	}
}

// diagnosticFixtures は、診断を返す入力（testdata/<名前>/。名前の番号は、前の ID のもの: plugins/go-cli/spec/go-cli.hozo「前の ID」）。期待する診断は testdata/<名前>/expected/errors.txt
// （一行に、コード、位置、メッセージをタブで区切って。View の順、その中は返した順）。
var diagnosticFixtures = []struct{ name, code string }{
	{"cli7", codeCLIDir},      // ディレクトリ cli が、同じ単位が出力する子の名前空間 N.cli の出力先と重なる
	{"cli8", codeCLIOption},   // [emit.options.go-cli] に、知らないキーがある
	{"cli9", codeCLIValidate}, // Validate を持つ入力の model の置き場の単位が、go-valid を並べていない
	{"cli14", codeCLIDefault}, // @cli.default の値が、フィールドの制約（@valid.*）に合わない
}

// warningFixtures は、warning を返す入力（testdata/<名前>/）と、そのコード。viewer が空でなければ、その名前空間の View だけを出力する。
var warningFixtures = []struct{ name, viewer, code string }{
	{"nocommands", "", codeCLINoCommands}, // @cli.command の付いた op が一つもない
}

// TestErrorCodes は、go-cli が返すエラーコードと重さが、仕様（plugins/go-cli/spec/go-cli.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと重さと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にない
// コードを返さず、仕様の例外のどれもが、入力（diagnosticFixtures と warningFixtures）を一つ持つ。重さが error の例外のコードは、
// 入力が、応答の errors で返し（断る要求のテストの rejects が確かめる）、warning の例外のコードは、入力が、応答の warnings の
// 要素の code で返す（errors は、空）。
// go-cli では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
func TestErrorCodes(t *testing.T) {
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join(repoRoot(t), "plugins")},
		Vocabularies: []string{"design", "language"},
	})
	type want struct {
		exception string
		warning   bool
	}
	wants := map[string]want{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.gocli") {
		if other, dup := wants[c.Code]; dup {
			t.Errorf("エラーコード %s を、二つの例外（%s、%s）が持つ", c.Code, other.exception, c.Exception)
		}
		wants[c.Code] = want{c.Exception, c.Warning}
	}
	if len(wants) == 0 {
		t.Fatal("仕様に、デコレータ error の付いた例外がない")
	}
	got := map[string]bool{}
	for _, fx := range diagnosticFixtures {
		got[fx.code] = true
		if w, ok := wants[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		} else if w.warning {
			t.Errorf("入力 %s のコード %s の例外 %s の重さは warning（入力は、error を返す）", fx.name, fx.code, w.exception)
		}
	}
	for _, fx := range warningFixtures {
		got[fx.code] = true
		if w, ok := wants[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		} else if !w.warning {
			t.Errorf("入力 %s のコード %s の例外 %s の重さは error（入力は、warning を返す）", fx.name, fx.code, w.exception)
		}
		// warning として返していること: errors は空で、応答の warnings の、どの要素も、そのコードを持つ。warning の数は、ここでは見ない:
		// 要求ごとのテスト（outputNoCommands）が確かめる
		var views []*ir.View
		for _, v := range loadViews(t, fx.name) {
			if fx.viewer == "" || v.Viewer == fx.viewer {
				views = append(views, v)
			}
		}
		_, diags, warnings := emitViews(t, newRoot(t), views)
		if len(diags) != 0 || len(warnings) == 0 {
			t.Errorf("入力 %s: 診断=%+v warnings=%+v, want warning が一つ以上で、errors は空", fx.name, diags, warnings)
		}
		for _, warning := range warnings {
			if code := ir.Val(warning.Code); code != fx.code {
				t.Errorf("入力 %s の warning のコード = %q, want %s（%s）", fx.name, code, fx.code, warning.Message)
			}
		}
	}
	for code, w := range wants {
		if !got[code] {
			t.Errorf("例外 %s（%s）の入力がない", w.exception, code)
		}
	}
}

// TestEveryDiagnosticFixtureIsRequired は、診断の入力（diagnosticFixtures）が、どれも、断る要求のテスト（requirements_test.go の
// GOCLI_REQ12〜GOCLI_REQ14、GOCLI_REQ19）から、同じコードで走ること: 要求に結ばない入力を足せば、ここで落ちる。
func TestEveryDiagnosticFixtureIsRequired(t *testing.T) {
	src, err := os.ReadFile("requirements_test.go")
	if err != nil {
		t.Fatal(err)
	}
	for _, fx := range diagnosticFixtures {
		if !regexp.MustCompile(`func \(requirements\) ` + fx.code + `\(t \*testing\.T\)\s*\{ rejects\(t, "` + fx.name + `", `).Match(src) {
			t.Errorf("入力 %s（%s）を、要求 %s のテストが走らせていない", fx.name, fx.code, fx.code)
		}
	}
}

// rejects は、断る要求のテスト（requirements_test.go の GOCLI_REQ12〜GOCLI_REQ14、GOCLI_REQ19）が呼ぶ: 入力 name が、エラーコード code だけで断られ、
// 診断（コード、位置、メッセージ）がゴールデンと同じであること。診断を返した出力が、ファイルも warning も返さないことは、
// emitViews が確かめる。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	_, diags, _ := emitViews(t, newRoot(t), loadViews(t, name))
	if len(diags) == 0 {
		t.Fatal("診断がない")
	}
	var b bytes.Buffer
	for _, d := range diags {
		if d.Code != code {
			t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, code, d.Message)
		}
		if d.Message == "" {
			t.Errorf("%s（%s）にメッセージがない", d.Code, ir.Val(d.At))
		}
		b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
	}
	compareTree(t, name, map[string]string{"errors.txt": b.String()})
}

// TestDiagnosticPositions は、診断の位置と数（plugins/go-cli/spec/go-cli.hozo の、例外の説明）: 説明に書いた宣言の FQN。GOCLI_REQ12 と GOCLI_REQ13 は位置なし。
func TestDiagnosticPositions(t *testing.T) {
	for name, want := range map[string][]string{
		"cli7":  {""},
		"cli8":  {"", ""},
		"cli9":  {"app.a", "app.b"},
		"cli14": {"app.In", "app.In", "app.In", "app.In", "app.In", "app.In", "app.In", "app.In"},
	} {
		_, diags, _ := emitViews(t, newRoot(t), loadViews(t, name))
		var got []string
		for _, d := range diags {
			got = append(got, ir.Val(d.At))
		}
		if strings.Join(got, ",") != strings.Join(want, ",") {
			t.Errorf("%s: 位置 = %q, want %q", name, got, want)
		}
	}
}

// TestAllErrorsAreReported: 一つの出力に複数の誤りがあれば、止まらずにすべて報告する（別の規則のものも）。
func TestAllErrorsAreReported(t *testing.T) {
	view := *viewOf(t, "cli9", "app")
	view.Config.Options = ir.TranspilerOptions{TranspilerName: {"color": true}}
	_, diags, _ := emitViews(t, newRoot(t), []*ir.View{&view})
	var codes []string
	for _, d := range diags {
		codes = append(codes, d.Code)
	}
	if got := strings.Join(codes, " "); got != "GOCLI_REQ13 GOCLI_REQ14 GOCLI_REQ14" {
		t.Errorf("診断 = %s", got)
	}
}

// TestNoModule: 基底のオプション module がないとき（基底が GO_REQ22 を返す）、go-cli は、ファイルも診断も返さない。
// 仕様だけで決まる診断は、module がなくても返す。
func TestNoModule(t *testing.T) {
	files, diags, warnings := emitViews(t, "", noModule(loadViews(t, "commands")))
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 0 {
		t.Errorf("files=%v 診断=%+v warnings=%+v, want どれも空（GO_REQ22 は基底が返す）", sortedPaths(files), diags, warnings)
	}
	_, diags, _ = emitViews(t, "", noModule(loadViews(t, "cli9")))
	if len(diags) == 0 || diags[0].Code != codeCLIValidate {
		t.Errorf("診断 = %+v, want GOCLI_REQ14", diags)
	}
}

// TestBrokenView: View が欠けている（Program がない、viewer の名前空間が Program にない）のは、利用者の仕様の誤りではないので、
// 診断ではなく error で終わる（hozoc からは hozo.plugin_host.Crashed）。
func TestBrokenView(t *testing.T) {
	view := loadViews(t, "commands")[0]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "tool", Config: view.Config},
		"viewer が Program にない": {Version: ir.Version, Viewer: "nowhere", Config: view.Config, Program: *(&view.Program)},
	} {
		out, err := Emit(request(v, TranspilerName))
		if err == nil || out != nil {
			t.Errorf("%s: out=%+v err=%v, want error だけ", name, out, err)
		}
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で返す
// （plugins/language/spec/plugin-protocol.hozo「emit」）。提供するトランスパイラは go-cli の一つ。import は持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "commands")[0]
	root := newRoot(t)
	h := Handler{}
	resp, err := h.Emit(request(view, TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 1 || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	want, _, _ := emitViews(t, root, []*ir.View{view})
	if f := resp.Files[0]; f.Path != "gen/tool/cli/cli.go" || want[f.Path] != f.Content {
		t.Errorf("%s が Emit の結果と違う", f.Path)
	}
	// 診断は errors で返し、ファイルは返さない
	resp, err = h.Emit(request(loadViews(t, "cli8")[0], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Errors) == 0 || resp.Errors[0].Code != codeCLIOption {
		t.Errorf("files=%d errors=%+v, want GOCLI_REQ13", len(resp.Files), resp.Errors)
	}
	// ほかのトランスパイラの名前は unsupported
	for _, name := range []string{"", "go", "go-http-server"} {
		if _, err := h.Emit(request(view, name)); !errors.Is(err, sdk.ErrUnsupported) {
			t.Errorf("transpiler %q の err = %v, want ErrUnsupported", name, err)
		}
	}
	if _, err := h.Emit(&sdk.TranspileRequest{Transpiler: TranspilerName}); err == nil {
		t.Error("View のない要求で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}

// TestProtocol は、JSON の要求を sdk.Run に通したときの応答の形（plugins/language/spec/plugin-protocol.hozo「emit」「要求と応答」）。
func TestProtocol(t *testing.T) {
	h := Handler{}
	run := func(view *ir.View) string {
		t.Helper()
		req, err := ir.Marshal(request(view, TranspilerName).Batch())
		if err != nil {
			t.Fatal(err)
		}
		var out, errOut bytes.Buffer
		if code := sdk.Run(h, bytes.NewReader(req), &out, &errOut); code != 0 || errOut.Len() != 0 {
			t.Fatalf("code = %d, stderr = %q", code, errOut.String())
		}
		return out.String()
	}
	// 成功: warnings は空でも [] で出し、errors は省く。select は書かない（版 0.4 でなくした）
	out := run(loadViews(t, "commands")[0])
	resp, err := sdk.SingleResult([]byte(out))
	if err != nil {
		t.Fatalf("応答が JSON でない: %v\n%s", err, out)
	}
	if len(resp.Files) != 1 || resp.Files[0].Path != "gen/tool/cli/cli.go" {
		t.Fatalf("files = %+v", resp.Files)
	}
	if !strings.Contains(out, `"warnings":[]`) || strings.Contains(out, `"errors"`) || strings.Contains(out, `"select"`) {
		t.Errorf("warnings は []、errors と select は書かない: %.200s", out)
	}
	// 診断: files は []
	out = run(viewOf(t, "cli9", "app"))
	if want := `{"outputs":[{"results":[{"files":[],"warnings":[],"errors":[{"code":"GOCLI_REQ14","at":"app.a","message":`; !strings.HasPrefix(out, want) {
		t.Errorf("応答 = %s\nwant 先頭が %s", out, want)
	}
	// 実装しない direction。check は、なくした direction（plugins/language/spec/plugin-protocol.hozo「検査のための頼みごとを、なくしたこと」）
	// （import の要求は、省略可能でない項目 format と files を持つ。欠けた要求は、読めない要求で、終了コード 1）
	for dir, rest := range map[string]string{"import": `,"format":"openapi","files":[]`, "check": ``} {
		var o, e bytes.Buffer
		code := sdk.Run(Handler{}, strings.NewReader(`{"protocol":"`+ir.Version+`","direction":"`+dir+`"`+rest+`}`), &o, &e)
		if code != 2 || !strings.Contains(o.String(), `"code":"unsupported"`) {
			t.Errorf("%s: code = %d, stdout = %s", dir, code, o.String())
		}
	}
}
