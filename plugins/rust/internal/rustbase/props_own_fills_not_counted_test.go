package rustbase

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

// TestOwnFillsNotCounted は、Requirement.RUST_REQ4 の「確かめる口」: rust 自身のマニフェストの language_options が fills に "validate" を
// 書いていても、埋める相乗りに数えない（入力 validate の、埋める相乗りがない単位と、同じ出力）。
func TestOwnFillsNotCounted(t *testing.T) {
	view := loadViews(t, "validate")[0]
	want, wantDiags, err := Emit(request(view))
	if err != nil || len(wantDiags) != 0 {
		t.Fatalf("診断=%+v err=%v", wantDiags, err)
	}
	v := withConfig(view, func(c *ir.NamespaceConfig) {
		c.LanguageOptions["rust"] = ir.Options{"fills": []any{"validate"}}
	})
	got, diags, err := Emit(request(v))
	if err != nil || len(diags) != 0 || !reflect.DeepEqual(got, want) {
		t.Errorf("rust 自身の fills で、出力が変わった（診断=%+v err=%v）", diags, err)
	}
}

// TestBadLanguageOptions は、Requirement.RUST_REQ4 の「確かめる口」: 単位のトランスパイラのマニフェストの language_options が、鍵 fills
// （文字列の配列で、要素は "validate" だけ）のほかを持てば、診断にせず、誤りを返す（Handler は、それを返し、プラグインは異常終了する）。
func TestBadLanguageOptions(t *testing.T) {
	view := loadViews(t, "validate")[0]
	for _, c := range []struct {
		name string
		opts ir.Options
		want string
	}{
		{"知らない鍵", ir.Options{"fills": []any{"validate"}, "level": int64(2)}, "知らない鍵 level"},
		{"配列でない", ir.Options{"fills": "validate"}, "文字列の配列でない"},
		{"知らない口", ir.Options{"fills": []any{"validate", "audit"}}, `"audit"`},
		{"文字列でない要素", ir.Options{"fills": []any{int64(1)}}, "要素 1"},
	} {
		t.Run(c.name, func(t *testing.T) {
			v := *view
			v.Config.LanguageOptions = ir.TranspilerOptions{"rust-check": c.opts}
			files, diags, err := Emit(request(&v))
			if err == nil || !strings.Contains(err.Error(), c.want) || len(files) != 0 || len(diags) != 0 {
				t.Errorf("files=%d 診断=%+v err=%v, want 誤り（%s）", len(files), diags, err, c.want)
			}
			res, herr := Handler{}.Emit(request(&v))
			if herr == nil || res != nil {
				t.Errorf("Handler: res=%+v err=%v, want 誤り", res, herr)
			}
		})
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で返す
// （plugins/language/spec/plugin-protocol.hozo「emit」）。ほかの名前のトランスパイラは、持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "states")[0]
	resp, err := Handler{}.Emit(request(view))
	if err != nil {
		t.Fatal(err)
	}
	want, _ := emitOne(t, view)
	if len(resp.Files) != len(want) || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	for _, f := range resp.Files {
		if want[f.Path] != f.Content {
			t.Errorf("%s が、Emit の出力と違う", f.Path)
		}
	}
	resp, err = Handler{}.Emit(request(loadViews(t, "rust19")[0]))
	if err != nil || len(resp.Files) != 0 || len(resp.Errors) == 0 {
		t.Errorf("断る仕様: files=%d errors=%v err=%v", len(resp.Files), resp.Errors, err)
	}
	other := request(view)
	other.Transpiler = "go"
	if _, err := (Handler{}).Emit(other); err == nil {
		t.Error("ほかの名前のトランスパイラの要求を、受けた")
	}
}

// realCoverage は Requirement.RUST_REQ12 の「カバレッジを読む」を、道具が実際に出した LCOV で確かめる（決定 REPO_ADR160）: 入力 testkit の
// 出力のクレートで、葉のケースをすべて走らせる振る舞いのテスト一つを、cargo llvm-cov --lcov で測り、その LCOV を読むと、葉のケースが
// すべて走ったと分かる。cargo-llvm-cov がなければ、落ちる（飛ばさない）。
func realCoverage(t *testing.T) {
	files := emitFixture(t, "testkit")
	test, err := os.ReadFile(filepath.Join("testdata", "testkit", "behavior.rs"))
	if err != nil {
		t.Fatal(err)
	}
	extra := map[string]string{"tests/behavior.rs": string(test)}
	for p, content := range readTree(t, filepath.Join("testdata", "testkit", "piggyback")) {
		extra[p] = content
	}
	p := rusttest.Project{Crates: []rusttest.Crate{{SourceDir: "src"}}, Files: files, Extra: extra}
	root := rusttest.Write(t, p)
	lcovPath := filepath.Join(root, "lcov.info")
	if out, err := rusttest.Check(t, root, p, "llvm-cov", "--locked", "--lcov", "--output-path", lcovPath,
		"--test", "behavior", "--", "--exact", "run_leaves_passes_for_leaves_that_keep_their_cases"); err != nil {
		t.Fatalf("cargo llvm-cov が通らない: %v\n%s", err, out)
	}
	lcov, err := os.ReadFile(lcovPath)
	if err != nil {
		t.Fatal(err)
	}
	leaves := "src/app/testkit/leaves.rs"
	resp, err := Handler{}.Coverage(&plugin.CoverageRequest{Coverage: plugin.File{Path: lcovPath, Content: string(lcov)}, Files: []string{leaves}})
	if err != nil {
		t.Fatal(err)
	}
	if !resp.Recognized {
		t.Fatal("cargo llvm-cov が出した LCOV が、読める形と言われない")
	}
	hit := map[int64]bool{}
	for _, f := range resp.Files {
		for _, r := range f.Lines {
			for n := r.Start; n <= r.End; n++ {
				hit[n] = true
			}
		}
	}
	var m plugin.TestMap
	if err := json.Unmarshal([]byte(files["src/app/testkit/hozo-tests.rust.json"]), &m); err != nil {
		t.Fatal(err)
	}
	// 走らせたテストは、run_leaves の葉のケースを、すべて走らせる: 対応表のうち、leaves.rs のケースが、すべて走ったと読めるはず
	var ran, want []string
	for _, test := range m.Tests {
		if test.File != leaves {
			continue
		}
		want = append(want, test.Name)
		for n := test.Lines.Start; n <= test.Lines.End; n++ {
			if hit[n] {
				ran = append(ran, test.Name)
				break
			}
		}
	}
	if len(want) == 0 {
		t.Fatal("テストの対応表に、leaves.rs のケースがない")
	}
	if !reflect.DeepEqual(ran, want) {
		t.Errorf("走ったケースが違う:\n got %v\nwant %v", ran, want)
	}
}
