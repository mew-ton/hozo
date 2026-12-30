package godesign

import (
	"errors"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TestNoModule: 基底のオプション module がないとき（基底が GO_REQ22 を返す）、go-design は、ファイルを返さない。仕様だけで決まる診断と、
// warning は、module がなくても返す。
func TestNoModule(t *testing.T) {
	files, diags, warnings := emitViews(t, "", noModule(loadViews(t, "flows")))
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 3 {
		t.Errorf("files=%v 診断=%+v warnings=%+v, want ファイルも診断もなく、warning が三つ（GO_REQ22 は基底が返す）", sortedPaths(files), diags, warnings)
	}
	_, diags, _ = emitViews(t, "", noModule(loadViews(t, "godesign1")))
	if len(diags) == 0 || diags[0].Code != codeFlowExport {
		t.Errorf("診断 = %+v, want GODESIGN_REQ6", diags)
	}
}

// unitTargets は、hozo.godesign.Requirement.GODESIGN_REQ1（対象）: フローは、単位の対象の op（View.files にあるファイルの op。plugins/language/spec/config.hozo「in」）だけ。
// 単位の対象でない op は、@prd.business.flow が付いていても、フローにならない。
func unitTargets(t *testing.T) {
	var flows *ir.View
	for _, v := range loadViews(t, "flows") {
		if v.Viewer == "k" {
			copied := *v
			flows = &copied
		}
	}
	if flows == nil {
		t.Fatal("入力 flows に、名前空間 k の View がない")
	}
	// 単位の対象から、仕様のファイルを外す（語彙のファイルだけを残す）
	var kept []string
	for _, f := range flows.Files {
		if !strings.HasSuffix(f, "app.hozo") {
			kept = append(kept, f)
		}
	}
	if len(kept) == len(flows.Files) {
		t.Fatalf("View.files に、app.hozo がない: %v", flows.Files)
	}
	flows.Files = kept
	out, err := Emit(request(flows, TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(out.Files) != 0 || len(out.Errors) != 0 || len(out.Warnings) != 1 {
		t.Errorf("単位の対象でないフロー: files=%d errors=%+v warnings=%+v, want warning が一つだけ", len(out.Files), out.Errors, out.Warnings)
	}
}

// TestBrokenView: View が欠けている（Program がない、viewer の名前空間が Program にない）のは、利用者の仕様の誤りではないので、
// 診断ではなく error で終わる（hozoc からは hozo.plugin_host.Crashed）。
func TestBrokenView(t *testing.T) {
	view := loadViews(t, "flows")[1]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "flows", Config: view.Config},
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
	var view *ir.View
	for _, v := range loadViews(t, "flows") {
		if v.Viewer == "flows" {
			view = v
		}
	}
	if view == nil {
		t.Fatal("入力 flows に、名前空間 flows の View がない")
	}
	root := newRoot(t)
	h := Handler{}
	resp, err := h.Emit(request(view, TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	// どこからも指されていない要求の warning は、ファイルと一緒に返す
	if len(resp.Files) != 2 || len(resp.Errors) != 0 || len(resp.Warnings) != 1 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	want, _, _ := emitViews(t, root, []*ir.View{view})
	// 並びは、design.go、その、テストの対応表
	for i, p := range []string{"gen/flows/flowstest/design.go", "gen/flows/flowstest/hozo-tests.go-design.json"} {
		if f := resp.Files[i]; f.Path != p || want[f.Path] != f.Content {
			t.Errorf("%d 番目のファイル %s が、Emit の結果（%s）と違う", i+1, f.Path, p)
		}
	}
	// 診断は errors で返し、ファイルも warning も返さない
	resp, err = h.Emit(request(loadViews(t, "godesign5")[1], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Warnings) != 0 || len(resp.Errors) == 0 || resp.Errors[0].Code != codeOption {
		t.Errorf("files=%d warnings=%v errors=%+v, want GODESIGN_REQ10", len(resp.Files), resp.Warnings, resp.Errors)
	}
	// ほかのトランスパイラの名前は unsupported
	if _, err := h.Emit(request(view, "go-http-server")); !errors.Is(err, sdk.ErrUnsupported) {
		t.Errorf("知らない transpiler の err = %v, want ErrUnsupported", err)
	}
	if _, err := h.Emit(&sdk.TranspileRequest{Transpiler: TranspilerName}); err == nil {
		t.Error("View のない要求で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}
