package pwgen

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// diagnosticFixtures は、断る要求ごとの入力（testdata/<名前>/）と、そのエラーコード。期待は testdata/<名前>/expected/errors.txt。
var diagnosticFixtures = []struct{ name, code string }{
	{"pw6", codeCallActor},
	{"pw7", codeExample},
	{"pw9", codeFlowExport},
	{"pw10", codeFlowShape},
	{"pw11", codeFlowCalls},
	{"pw12", codeFlowHome},
	{"pw13", codeFlowBy},
	{"pw14", codeWithExample},
	{"pw16", codeSeedTable},
	{"pw17", codeSeedSqlite},
	{"pw18", codeBefore},
	{"internal", codeInternal},
}

func TestRejects(t *testing.T) {
	for _, fx := range diagnosticFixtures {
		t.Run(fx.name, func(t *testing.T) {
			_, diags := emitViews(t, loadViews(t, fx.name))
			if len(diags) == 0 {
				t.Fatal("診断がない")
			}
			var b strings.Builder
			for _, d := range diags {
				if d.Code != fx.code {
					t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, fx.code, d.Message)
				}
				b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
			}
			compareTree(t, fx.name, map[string]string{"errors.txt": b.String()})
		})
	}
}

// TestErrorCodes は、diagnosticFixtures のコードが、仕様のデコレータ error の付いた例外のコードと、一対一であること。
func TestErrorCodes(t *testing.T) {
	plugins, err := filepath.Abs(filepath.Join("..", "..", ".."))
	if err != nil {
		t.Fatal(err)
	}
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{PluginDirs: []string{plugins}, Vocabularies: []string{"design", "language"}})
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.playwright") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（playwright が返すのは、失敗にする診断だけ）", c.Exception)
		}
		want[c.Code] = c.Exception
	}
	got := map[string]bool{}
	for _, fx := range diagnosticFixtures {
		if fx.code == codeInternal {
			continue
		}
		got[fx.code] = true
		if _, ok := want[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		}
	}
	for code, exception := range want {
		if !got[code] {
			t.Errorf("例外 %s（%s）の入力がない", exception, code)
		}
	}
}

// TestHandler は、プラグインの入口: 診断は応答の errors で返し、ほかの名前のトランスパイラと、emit のほかの種類は、持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "pw9")[1]
	res, err := (Handler{}).Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: view})
	if err != nil || len(res.Errors) != 1 || len(res.Files) != 0 {
		t.Errorf("res=%+v err=%v, want 診断一つ", res, err)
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

// TestSeedEnv は、名前空間の `.` を `_` に、英字を大文字にした環境変数の名前（PLAYWRIGHT_REQ15）。
func TestSeedEnv(t *testing.T) {
	if got := envOf("shop.orders"); got != "HOZO_E2E_SQLITE_SHOP_ORDERS" {
		t.Errorf("envOf = %s", got)
	}
}
