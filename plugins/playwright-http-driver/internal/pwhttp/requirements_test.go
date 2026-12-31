package pwhttp

import (
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TestInternal は、まだ実装していない op を、PLAYWRIGHTHTTP-INTERNAL で断ること（PLAYWRIGHTHTTP_REQ1）。期待は testdata/internal/expected/errors.txt。
func TestInternal(t *testing.T) {
	_, diags := emitViews(t, loadViews(t, "internal"))
	if len(diags) == 0 {
		t.Fatal("診断がない")
	}
	var b strings.Builder
	for _, d := range diags {
		if d.Code != codeInternal {
			t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, codeInternal, d.Message)
		}
		b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
	}
	compareTree(t, "internal", map[string]string{"errors.txt": b.String()})
}

// TestHandler は、プラグインの入口: 診断は応答の errors で返し、ほかの名前のトランスパイラと、emit のほかの種類は、持たない。
func TestHandler(t *testing.T) {
	var view *ir.View
	for _, v := range loadViews(t, "internal") {
		if v.Viewer == "flows" {
			view = v
		}
	}
	res, err := (Handler{}).Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: view})
	if err != nil || len(res.Errors) == 0 || len(res.Files) != 0 {
		t.Errorf("res=%+v err=%v, want 診断", res, err)
	}
	if _, err := (Handler{}).Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: "ts", View: view}); err == nil {
		t.Error("ほかの名前のトランスパイラを、断らない")
	}
	if _, err := (Handler{}).Import(nil); err != sdk.ErrUnsupported {
		t.Errorf("Import: %v（sdk.ErrUnsupported のはず）", err)
	}
	if _, err := (Handler{}).Coverage(nil); err != sdk.ErrUnsupported {
		t.Errorf("Coverage: %v（sdk.ErrUnsupported のはず）", err)
	}
}
