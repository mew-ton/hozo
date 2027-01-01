package tssql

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
	{"tssql4", codeUnion},
	{"tssql5", codeStorage},
	{"tssql6", codeFit},
	{"tssql7", codeLiteral},
	{"tssql8", codeOption},
	{"tssql9", codeNoTables},
	{"tssql14", codeLatest},
	{"tssql15", codeThrows},
	{"tssql17", codeAsync},
	{"tssql18", codeTxNoTable},
}

func TestRejects(t *testing.T) {
	for _, fx := range diagnosticFixtures {
		t.Run(fx.name, func(t *testing.T) {
			_, diags, warnings := emitViews(t, loadViews(t, fx.name))
			var b strings.Builder
			for _, d := range diags {
				if d.Code != fx.code {
					t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, fx.code, d.Message)
				}
				b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
			}
			for _, w := range warnings {
				if ir.Val(w.Code) != fx.code {
					t.Errorf("コード %s の warning がある（%s だけのはず）: %s", ir.Val(w.Code), fx.code, w.Message)
				}
				b.WriteString("warning\t" + ir.Val(w.Code) + "\t" + ir.Val(w.At) + "\t" + w.Message + "\n")
			}
			if b.Len() == 0 {
				t.Fatal("診断も warning もない")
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
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{PluginDirs: []string{plugins}, Vocabularies: []string{"db", "design", "language"}})
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.tssqlite") {
		if c.Warning != (c.Code == codeNoTables) {
			t.Errorf("例外 %s の重さが違う（warning は %s だけ）", c.Exception, codeNoTables)
		}
		want[c.Code] = c.Exception
	}
	got := map[string]bool{}
	for _, fx := range diagnosticFixtures {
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
	view := loadViews(t, "tssql8")[0]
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
