package gohttp

import (
	"errors"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// validateHome は GOHTTP_REQ12 の条件: 診断を返すのは、validate = true の単位の出力だけ。同じ名前空間を validate = false で出力する
// 単位は、制約を確かめないので、診断なしにファイルを返す。置き場は View だけから求まるので、module がなくても返す。
func validateHome(t *testing.T) {
	views := loadViews(t, "gohttp11")
	files, diags, _ := emitViews(t, newRoot(t), views)
	if files["gen/loose/http.go"] == "" || files["gen/loose/apptest/http.go"] == "" || files["gen/loose/apptest/hozo-tests.go-http-server.json"] == "" || len(files) != 3 {
		t.Errorf("ファイル = %v, want gen/loose の、二つの http.go と、テストの対応表だけ", sortedPaths(files))
	}
	if strings.Contains(files["gen/loose/http.go"], "Validate") {
		t.Error("validate = false の出力が、制約の検査を持つ")
	}
	if len(diags) != 2 {
		t.Errorf("診断 = %+v, want GOHTTP_REQ12 が二つ", diags)
	}
	for _, d := range diags {
		if !strings.Contains(d.Message, "1 番目の [[emit]]") || !strings.Contains(d.Message, "plain.In") {
			t.Errorf("メッセージが、置き場の単位と入力の model を示さない: %s", d.Message)
		}
	}
	if _, diags, _ = emitViews(t, "", noModule(views)); len(diags) != 2 || diags[0].Code != codeHTTPValidate {
		t.Errorf("module がないとき: 診断 = %+v, want GOHTTP_REQ12 が二つ", diags)
	}
}

// optionValidate は「オプション」: validate は真偽値で、既定は false。true のときだけ、入力を持つすべての経路に、制約の検査を出す
// （入力が Validate を持つかどうかでは、変えない）。
func optionValidate(t *testing.T) {
	var strict *ir.View
	for _, v := range loadViews(t, "routes") {
		if v.Viewer == "strict" {
			strict = v
		}
	}
	root := newRoot(t)
	emit := func(opts map[string]any) string {
		v := *strict
		v.Config.Options = ir.TranspilerOptions{"go": strict.Config.Options["go"]} // 基底の module は、そのまま
		if opts != nil {
			v.Config.Options[TranspilerName] = opts
		}
		files, diags, _ := emitViews(t, root, []*ir.View{&v})
		if len(diags) > 0 {
			t.Fatalf("診断 %+v", diags)
		}
		return files["gen/strict/http.go"]
	}
	on := emit(map[string]any{"validate": true})
	if n := strings.Count(on, "if !httpValidate(w, r, o, in, "); n != 5 {
		t.Errorf("validate = true: httpValidate の呼び出しが %d 回（入力を持つ経路は五つ）", n)
	}
	if !strings.Contains(on, "validate = true") {
		t.Error("validate = true: NewHandler のコメントの二行目がない")
	}
	for name, off := range map[string]string{"書かない": emit(nil), "validate = false": emit(map[string]any{"validate": false}), "空のテーブル": emit(map[string]any{})} {
		if strings.Contains(off, "Validate") || strings.Contains(off, "httpPlace") || strings.Contains(off, "runtime.ValidationError") {
			t.Errorf("%s: 制約の検査を出した", name)
		}
		// ほかは、変わらない: 制約の検査の行と補助を除けば、同じテキスト
		if !strings.Contains(off, `req.query("page", &in.Page, httpDefault(1))`) || !strings.Contains(off, "func (q *httpRequest) ok(") {
			t.Errorf("%s: 入力を読む行か、補助がない", name)
		}
		if strings.Contains(off, "validate = true") {
			t.Errorf("%s: NewHandler のコメントに、制約の検査の行がある", name)
		}
	}
}

// TestNoModule: 基底のオプション module がないとき（基底が GO_REQ22 を返す）、go-http-server は、ファイルも診断も返さない。
// 仕様だけで決まる診断は、module がなくても返す。
func TestNoModule(t *testing.T) {
	files, diags, warnings := emitViews(t, "", noModule(loadViews(t, "routes")))
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 0 {
		t.Errorf("files=%v 診断=%+v warnings=%+v, want どれも空（GO_REQ22 は基底が返す）", sortedPaths(files), diags, warnings)
	}
	_, diags, _ = emitViews(t, "", noModule(loadViews(t, "gohttp16")))
	if len(diags) == 0 || diags[0].Code != codeHTTPResult {
		t.Errorf("診断 = %+v, want GOHTTP_REQ13", diags)
	}
}

// TestUncheckedSpec は「診断」: http の語彙の使い方の誤り（HTTP_REQ*。plugins/http/spec/requirements.hozo）は、語彙のプラグインが、先に断る。
// その検査を通っていない仕様（ここでは、経路の op から export を外した View: HTTP_REQ7）を受け取ったら、go-http-server は、同じ診断を
// 重ねて返さず、error で終わる（hozoc からは hozo.plugin_host.Crashed）。
func TestUncheckedSpec(t *testing.T) {
	var view *ir.View
	for _, v := range loadViews(t, "routes") {
		if v.Viewer == "bare" {
			view = v
		}
	}
	broken := false
	for _, d := range view.Program.Namespace("bare").Decls {
		if op, ok := ir.As[ir.Op](d); ok && len(op.Decorators) > 0 && op.Exported {
			op.Exported, broken = false, true
			view.Program.Replace(*op)
		}
	}
	if !broken {
		t.Fatal("入力 routes の名前空間 bare に、経路の op がない")
	}
	resp, err := Handler{}.Emit(request(view, TranspilerName))
	if err == nil || !strings.Contains(err.Error(), "HTTP_REQ7") {
		t.Fatalf("resp = %+v, err = %v, want HTTP_REQ7 を名指しした error", resp, err)
	}
}

// TestBrokenView: View が欠けている（Program がない、viewer の名前空間が Program にない）のは、利用者の仕様の誤りではないので、
// 診断ではなく error で終わる（hozoc からは hozo.plugin_host.Crashed）。
func TestBrokenView(t *testing.T) {
	view := loadViews(t, "routes")[1]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "api", Config: view.Config},
		"viewer が Program にない": {Version: ir.Version, Viewer: "nowhere", Config: view.Config, Program: *(&view.Program)},
	} {
		out, err := Emit(request(v, TranspilerName))
		if err == nil || out != nil {
			t.Errorf("%s: out=%+v err=%v, want error だけ", name, out, err)
		}
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で返す
// （plugins/language/spec/plugin-protocol.hozo「emit」）。import は持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "routes")[1]
	root := newRoot(t)
	h := Handler{}
	resp, err := h.Emit(request(view, TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 3 || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	want, _, _ := emitViews(t, root, []*ir.View{view})
	// 並びは、入口のパッケージの http.go、テストのパッケージの http.go、その、テストの対応表
	for i, p := range []string{"gen/api/http.go", "gen/api/apitest/http.go", "gen/api/apitest/hozo-tests.go-http-server.json"} {
		if f := resp.Files[i]; f.Path != p || want[f.Path] != f.Content {
			t.Errorf("%d 番目のファイル %s が、Emit の結果（%s）と違う", i+1, f.Path, p)
		}
	}
	// 診断は errors で返し、ファイルは返さない
	resp, err = h.Emit(request(loadViews(t, "gohttp9")[0], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Errors) == 0 || resp.Errors[0].Code != codeHTTPOption {
		t.Errorf("files=%d errors=%+v, want GOHTTP_REQ10", len(resp.Files), resp.Errors)
	}
	// ほかのトランスパイラの名前は unsupported
	if _, err := h.Emit(request(view, "go-valid")); !errors.Is(err, sdk.ErrUnsupported) {
		t.Errorf("知らない transpiler の err = %v, want ErrUnsupported", err)
	}
	if _, err := h.Emit(&sdk.TranspileRequest{Transpiler: TranspilerName}); err == nil {
		t.Error("View のない要求で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}
