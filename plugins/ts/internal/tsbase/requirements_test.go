package tsbase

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
	{"ts4", codeCollision},
	{"ts4ops", codeCollision},
	{"ts5", codeOption},
	{"ts9", codeTarget},
	{"internal", codeInternal},
	{"unknown", codeInternal},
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
	for _, c := range hozotest.ErrorCodes(spec, "hozo.tsbase") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（ts が返すのは、失敗にする診断だけ）", c.Exception)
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

// TestBadLanguageOptions は、TS_REQ8 と TS_REQ11 の、ベースが読めない language_options を持つマニフェストで、異常終了すること。
func TestBadLanguageOptions(t *testing.T) {
	view := loadViews(t, "browser")[0]
	for _, c := range []struct {
		name string
		opts ir.Options
		want string
	}{
		{"知らない鍵", ir.Options{"target": "node", "es": int64(2024)}, "知らない鍵 es"},
		{"知らない値", ir.Options{"target": "deno"}, `"deno"`},
		{"文字列でない", ir.Options{"target": int64(1)}, "でもない: 1"},
		{"async が配列でない", ir.Options{"async": "net.get"}, "文字列の配列でない"},
		{"async に文字列でない値", ir.Options{"async": []any{"net.get", int64(1)}}, "文字列でない値"},
	} {
		t.Run(c.name, func(t *testing.T) {
			v := *view
			v.Config.LanguageOptions = ir.TranspilerOptions{"ts-web": c.opts}
			req := &sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: &v}
			files, diags, err := Emit(req)
			if err == nil || !strings.Contains(err.Error(), c.want) || len(files) != 0 || len(diags) != 0 {
				t.Errorf("files=%d 診断=%+v err=%v, want 誤り（%s）", len(files), diags, err, c.want)
			}
			if res, herr := (Handler{}).Emit(req); herr == nil || res != nil {
				t.Errorf("Handler: res=%+v err=%v, want 誤り", res, herr)
			}
		})
	}
}

// TestHandler は、プラグインの入口: 診断は応答の errors で返し、ほかの名前のトランスパイラと、emit のほかの種類は、持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "ts5")[0]
	res, err := (Handler{}).Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: view})
	if err != nil || len(res.Errors) != 1 || len(res.Files) != 0 {
		t.Errorf("res=%+v err=%v, want 診断一つ", res, err)
	}
	if _, err := (Handler{}).Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: "rust", View: view}); err == nil {
		t.Error("ほかの名前のトランスパイラを、断らない")
	}
	if _, err := (Handler{}).Import(nil); err != sdk.ErrUnsupported {
		t.Errorf("Import: %v（sdk.ErrUnsupported のはず）", err)
	}
	if _, err := (Handler{}).Coverage(nil); err != sdk.ErrUnsupported {
		t.Errorf("Coverage: %v（sdk.ErrUnsupported のはず）", err)
	}
}

// TestOtherProject は、TS_REQ1 の、別のプロジェクトから読んだ宣言を持つ出力と、その型を使う出力を、TS-INTERNAL で断ること。
func TestOtherProject(t *testing.T) {
	project := int64(0)
	for _, c := range []struct {
		name, viewer, decl, want string
	}{
		{"宣言", "shop.admin", "shop.admin.Address", "まだ実装していない: 別のプロジェクトから読んだ宣言（shop.admin.Address）"},
		{"使う型", "app", "shop.admin.Address", "まだ実装していない: 別のプロジェクトから読んだ型 shop.admin.Address を使う型（app.User）"},
	} {
		t.Run(c.name, func(t *testing.T) {
			var view *ir.View
			for _, v := range loadViews(t, "types") {
				if v.Viewer == c.viewer {
					view = v
				}
			}
			m, _ := ir.As[ir.Model](view.Program.Lookup(c.decl))
			m.Project = &project
			view.Program.Replace(*m)
			_, diags, err := Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: view})
			if err != nil || len(diags) == 0 || diags[0].Code != codeInternal || diags[0].Message != c.want {
				t.Errorf("診断=%+v err=%v, want %s", diags, err, c.want)
			}
		})
	}
}

// TestBadHomeLanguageOptions は、TS_REQ8 の、型の定義元の単位のマニフェストが読めない language_options を持てば、異常終了すること。
func TestBadHomeLanguageOptions(t *testing.T) {
	view := loadViews(t, "browser")[0]
	homes := append([]ir.NamespaceConfig(nil), view.Namespaces["shared"]...)
	homes[0].LanguageOptions = ir.TranspilerOptions{"ts-web": ir.Options{"target": "deno"}}
	view.Namespaces = ir.NamespaceConfigs{"app": view.Namespaces["app"], "shared": homes}
	files, diags, err := Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: view})
	if err == nil || !strings.Contains(err.Error(), `"deno"`) || len(files) != 0 || len(diags) != 0 {
		t.Errorf("files=%d 診断=%+v err=%v, want 誤り", len(files), diags, err)
	}
}
