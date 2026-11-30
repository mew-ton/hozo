package govalid

import (
	"bytes"
	"errors"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/hozotest"
	"github.com/mew-ton/hozo/plugins/go-valid/govalid"
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる、要求のケース（plugins/go-valid/spec/go-valid.hozo の
// hozo.govalid.Requirement）。req は、その入力が確かめる、主なケース。also は、同じ入力のゴールデンが確かめる、ほかのケース。
// behavior は、生成したコードを動かすテスト testdata/<名前>/behavior_test.go を持つもの（走らせるのは、要求ごとの behave。
// requirements_test.go の behaviorTests）。
var goldenFixtures = []struct {
	name     string
	req      string
	also     []string
	covers   string
	behavior bool
}{
	{name: "constraints", req: "Output", also: []string{"Conditions"}, covers: "制約の条件の表の各行、scalar と model の Validate（省略可能、array、record）、置き場と補助の関数、Validate を持つ型（その場で書いた model、union と exception）", behavior: true},
	{name: "locals", req: "Output", covers: "元の scalar のパッケージの名前が、生成したコードの局所の名前や、標準ライブラリのパッケージの名前と当たるとき（plugins/go/spec/go.hozo の Requirement.Layout の「パッケージと import パス」の import の名前）"},
}

// golden は、要求のケース req の入力（goldenFixtures の req と also）ごとに、出力がゴールデン testdata/<名前>/expected/ とバイト単位で
// 同じこと、go/format を通した形であること、同じ View から同じバイト列を返すこと、基底 go の出力と合わせてコンパイルできる（一時の
// モジュールで go vet を通る）ことを確かめる。
func golden(t *testing.T, req string) {
	t.Helper()
	for _, fx := range goldenFixtures {
		if fx.req != req && !slices.Contains(fx.also, req) {
			continue
		}
		t.Run("golden/"+fx.name, func(t *testing.T) {
			t.Parallel()
			views := loadViews(t, fx.name)
			root, files := emitFixture(t, fx.name)
			checkFormatted(t, files)
			compareTree(t, fx.name, files)
			// 決定性: もう一度、別のルート（同じモジュールのパス）で出力しても、同じバイト列
			again, _ := emitViews(t, newRoot(t), views)
			if len(again) != len(files) {
				t.Errorf("二度目の出力のファイルの数が違う: %d と %d", len(files), len(again))
			}
			for p, content := range files {
				if again[p] != content {
					t.Errorf("%s が、二度目の出力で変わった", p)
				}
			}
			vet(t, root, views, files)
		})
	}
}

// placement はplugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ2 の置き場: validate.go は、N の、型のパッケージに一つ（plugins/go/spec/go.hozo の Requirement.Layout の「型のパッケージ」）。関数を持つ
// 名前空間では <Dir>/types/（パッケージ types）、持たない名前空間では入口と同じパッケージ。
func placement(t *testing.T) {
	_, files := emitFixture(t, "constraints")
	want := map[string]string{
		"gen/type/validate.go":        "package pkgtype\n",
		"gen/app/validate.go":         "package app\n",
		"gen/split/types/validate.go": "package types\n",
	}
	if len(files) != len(want) {
		t.Errorf("ファイル = %v, want %d 個", sortedPaths(files), len(want))
	}
	for p, pkg := range want {
		if !strings.Contains(files[p], "\n"+pkg) {
			t.Errorf("%s が %q を持たない", p, strings.TrimSpace(pkg))
		}
	}
}

// targets はplugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ1: メソッドを出すのは、N の scalar と model だけ。その場で書いた model（union のアームの
// `{ … }`）は、普通の model として数える。union と exception には出さない: 例外は、引数の型が Validate を持つ型でも（scalar、model、
// 別の名前空間の型、包まれた型）、持たない（例外の値を確かめる者は、いない）。
func targets(t *testing.T) {
	_, files := emitFixture(t, "constraints")
	content := files["gen/app/validate.go"]
	var view *ir.View
	for _, v := range loadViews(t, "constraints") {
		if v.Viewer == "app" {
			view = v
		}
	}
	// 入力が、確かめたい形を持っていること: 引数の型が Validate を持つ例外と、その場で書いた model
	rejected, ok := ir.As[ir.Exception](view.Program.Lookup("app.Rejected"))
	if !ok || len(rejected.Params) < 2 {
		t.Fatalf("入力に、引数を二つ以上持つ例外 app.Rejected がない")
	}
	validated := 0
	for _, p := range rejected.Params {
		if r, isRef := govalid.Through(&view.Program, p.Type).(ir.RefType); isRef && govalid.HasValidate(&view.Program, r.Target) {
			validated++
		}
	}
	if validated < 2 {
		t.Errorf("例外 app.Rejected の引数のうち、型が Validate を持つものが %d 個（二つ以上のはず）", validated)
	}
	if m, ok := ir.As[ir.Model](view.Program.Lookup("app.Outcome.Failed")); !ok || ir.Val(m.SynthesizedFrom) != "app.Outcome" {
		t.Fatalf("入力に、union app.Outcome のアームの、その場で書いた model がない")
	}
	for _, want := range []string{"func (m OutcomeFailed) Validate() error {", "func (m Item) Validate() error {", "func (v Percent) Validate() error {"} {
		if !strings.Contains(content, want) {
			t.Errorf("gen/app/validate.go に、%q がない", want)
		}
	}
	for _, banned := range []string{"Rejected)", "Plainly)", "OutcomeSkipped)", "Outcome)", "Shape)", "OutcomeDone)"} {
		if strings.Contains(content, banned+" Validate()") {
			t.Errorf("gen/app/validate.go が、%s Validate() を出した", banned)
		}
	}
	// メソッドのレシーバは、Validate を持つ N の scalar と model と、union の、包む型のアームのうち、アームの型が Validate を持つ型への
	// ref のもの（plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ2）の、ちょうどすべて（宣言順。包む型は、union の位置に、アームの順）
	var want, got []string
	for _, d := range view.Program.Namespace("app").Decls {
		switch x := d.(type) {
		case ir.Scalar, ir.Model:
			if govalid.HasValidate(&view.Program, ir.Base(d).Name) {
				want = append(want, golang.TypeName(ir.Base(d).Name, "app"))
			}
		case ir.Union:
			for _, a := range x.Arms {
				r, isRef := a.Type.(ir.RefType)
				if !isRef || !govalid.HasValidate(&view.Program, r.Target) {
					continue
				}
				if _, isModel := ir.As[ir.Model](view.Program.Lookup(r.Target)); isModel && strings.HasPrefix(r.Target, "app.") {
					continue // N の model のアームは、包まない
				}
				want = append(want, golang.TypeName(x.Name, "app")+golang.Capitalize(a.Name))
			}
		}
	}
	for _, line := range strings.Split(content, "\n") {
		if rest, isMethod := strings.CutPrefix(line, "func ("); isMethod {
			got = append(got, strings.TrimSuffix(strings.Fields(rest)[1], ")"))
		}
	}
	if strings.Join(got, " ") != strings.Join(want, " ") {
		t.Errorf("gen/app/validate.go のメソッドのレシーバ = %v, want %v", got, want)
	}
}

// none はplugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ2: Validate を持つ型が N に一つもなければ、何も出さない（診断も warning もない）。
func none(t *testing.T) {
	root := newRoot(t)
	files, diags := emitViews(t, root, loadViews(t, "none"))
	if len(files) != 0 || len(diags) != 0 {
		t.Fatalf("files=%v 診断=%+v, want どちらも空", sortedPaths(files), diags)
	}
	resp, err := Handler{}.Emit(request(loadViews(t, "none")[0], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Warnings) != 0 || len(resp.Errors) != 0 {
		t.Errorf("応答 = %+v, want 空", resp)
	}
}

// diagnosticFixtures は、診断を返す入力（testdata/<名前>/）。期待する診断は testdata/<名前>/expected/errors.txt
// （一行に、コード、位置、メッセージをタブで区切って。View の順、その中は返した順）。
var diagnosticFixtures = []struct{ name, code string }{
	// 前の ID の GOVALID-1 は、なくなった（制約の使い方の誤りは、語彙のプラグイン valid の VALID-1〜VALID-4 に移した。入力も、plugins/valid/validvocab/testdata に移した）
	// GOVALID-2 は欠番（フィールドの既定値を言語からなくした。plugins/go-valid/docs/plugin-go-valid.md「診断」）。番号は使い回さない
	{"govalid3", codeValidHome},   // Validate を持つ別の名前空間の型の置き場の単位が、go-valid を並べていない
	{"govalid4", codeValidUnion},  // フィールドの型が union で、そのアームの型が、Validate を持つ型そのものでなく、その中に Validate を持つ型がある
	{"govalid5", codeValidCustom}, // 標準でない valid の制約が付いている
	{"govalid6", codeValidField},  // Validate を持つ model が、validate という名前のフィールドを持つ
	{"govalid7", codeValidOption}, // [emit.options.go-valid] に、知らないキーがある
}

// TestErrorCodes は、go-valid が返すエラーコードが、仕様（plugins/go-valid/spec/go-valid.hozo）の、デコレータ error の付いた例外が指す
// 要求のコードと、ちょうど同じであること（plugins/language/docs/requirements.md「誤りは、要求に反した例外」）: 仕様にないコードを
// 返さず、仕様の例外のどれもが、入力（diagnosticFixtures）を一つ持つ。go-valid の例外は、どれも、失敗にする重さ。
func TestErrorCodes(t *testing.T) {
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join(repoRoot(t), "plugins")},
		Vocabularies: []string{"design", "language", "valid"},
	})
	want := map[string]string{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.govalid") {
		if c.Warning {
			t.Errorf("例外 %s の重さが warning（go-valid が返すのは、失敗にする診断だけ）", c.Exception)
		}
		if other, dup := want[c.Code]; dup {
			t.Errorf("エラーコード %s を、二つの例外（%s、%s）が持つ", c.Code, other, c.Exception)
		}
		want[c.Code] = c.Exception
	}
	if len(want) == 0 {
		t.Fatal("仕様に、デコレータ error の付いた例外がない")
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

// TestDiagnostics は、断る要求（plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ7〜GOVALID_REQ11）の入力ごとに: 診断のコード・位置・メッセージがゴールデンと同じで、
// 診断を返した出力がファイルを返さないこと（emitViews が確かめる）。
func TestDiagnostics(t *testing.T) {
	for _, fx := range diagnosticFixtures {
		t.Run(fx.name, func(t *testing.T) { rejects(t, fx.name, fx.code) })
	}
}

// rejects は、入力 name が、エラーコード code だけで断られ、診断（コード、位置、メッセージ）がゴールデンと同じであること。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	_, diags := emitViews(t, newRoot(t), loadViews(t, name))
	if len(diags) == 0 {
		t.Fatal("診断がない")
	}
	var b bytes.Buffer
	for _, d := range diags {
		if d.Code != code {
			t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, code, d.Message)
		}
		b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
	}
	compareTree(t, name, map[string]string{"errors.txt": b.String()})
}

// TestDiagnosticPositions は、診断の位置（plugins/go-valid/spec/go-valid.hozo の、例外の説明）: 付いた scalar か model の FQN。GOVALID_REQ11 は位置なし。
func TestDiagnosticPositions(t *testing.T) {
	at := func(name string) map[string]bool {
		_, diags := emitViews(t, newRoot(t), loadViews(t, name))
		set := map[string]bool{}
		for _, d := range diags {
			set[ir.Val(d.At)] = true
		}
		return set
	}
	for name, want := range map[string][]string{
		"govalid3": {"app.User", "app.WorkEmail"},
		"govalid4": {"app.Lists"},
		"govalid5": {"app.Jan", "app.Order"},
		"govalid6": {"app.Form", "app.Outer"},
		"govalid7": {""},
	} {
		got := at(name)
		if len(got) != len(want) {
			t.Errorf("%s: 位置 = %v, want %v", name, got, want)
		}
		for _, w := range want {
			if !got[w] {
				t.Errorf("%s: 位置 %q の診断がない（%v）", name, w, got)
			}
		}
	}
}

// TestNoModule: 基底のオプション module がないとき（基底が GO-8 を返す）、go-valid は、ファイルも診断も返さない。
// 仕様だけで決まる診断は、module がなくても返す。
func TestNoModule(t *testing.T) {
	files, diags := emitViews(t, "", noModule(loadViews(t, "constraints")))
	if len(files) != 0 || len(diags) != 0 {
		t.Errorf("files=%v 診断=%+v, want どちらも空（GO-8 は基底が返す）", sortedPaths(files), diags)
	}
	_, diags = emitViews(t, "", noModule(loadViews(t, "govalid5")))
	if len(diags) == 0 || diags[0].Code != codeValidCustom {
		t.Errorf("診断 = %+v, want GOVALID_REQ9", diags)
	}
}

// TestUncheckedSpec はdocs/plugin-go-valid.md「診断」: 制約の使い方の誤り（VALID-*。plugins/valid/docs/plugin-valid.md「診断」）は、語彙のプラグイン valid が、先に断る。
// その検査を通っていない仕様（ここでは、scalar と、model のフィールドに、min も max もない @valid.length を足した View: VALID-1 か VALID-2）を
// 受け取ったら、go-valid は、診断にせず、error で終わる（hozoc からは hozo.compiler.Crashed）。
func TestUncheckedSpec(t *testing.T) {
	bare := ir.Application{Decorator: validvocab.Length}
	for _, kind := range []string{"scalar", "field"} {
		view := loadViews(t, "constraints")[0]
		broken := false
		decls := view.Program.Namespace(view.Viewer).Decls
		for i, d := range decls {
			switch x := d.(type) {
			case ir.Scalar:
				if kind == "scalar" && !broken {
					x.Decorators, broken = append(x.Decorators, bare), true
					decls[i] = x
				}
			case ir.Model:
				if kind == "field" && !broken && len(x.Fields) > 0 && x.SynthesizedFrom == nil {
					x.Fields[0].Decorators, broken = append(x.Fields[0].Decorators, bare), true
				}
			}
		}
		if !broken {
			t.Fatalf("入力 constraints の名前空間 %s に、%s がない", view.Viewer, kind)
		}
		resp, err := Handler{}.Emit(request(view, TranspilerName))
		if err == nil || !strings.Contains(err.Error(), "VALID-") {
			t.Fatalf("%s: resp = %+v, err = %v, want VALID-* を名指しした error", kind, resp, err)
		}
	}
}

// TestBrokenView: View が欠けている（Program がない、viewer の名前空間が Program にない）のは、利用者の仕様の誤りではないので、
// 診断ではなく error で終わる（hozoc からは hozo.compiler.Crashed）。
func TestBrokenView(t *testing.T) {
	view := loadViews(t, "constraints")[0]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "type", Config: view.Config},
		"viewer が Program にない": {Version: ir.Version, Viewer: "nowhere", Config: view.Config, Program: *(&view.Program)},
	} {
		files, diags, err := Emit(request(v, TranspilerName))
		if err == nil || len(files) != 0 || len(diags) != 0 {
			t.Errorf("%s: files=%d 診断=%+v err=%v, want error だけ", name, len(files), diags, err)
		}
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で返す
// （plugins/language/docs/plugin-protocol.md「emit」）。import は持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "constraints")[0]
	root := newRoot(t)
	h := Handler{}
	resp, err := h.Emit(request(view, TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 1 || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	want, _ := emitViews(t, root, []*ir.View{view})
	if f := resp.Files[0]; want[f.Path] != f.Content {
		t.Errorf("%s が Emit の結果と違う", f.Path)
	}
	// 診断は errors で返し、ファイルは返さない
	resp, err = h.Emit(request(loadViews(t, "govalid7")[0], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Errors) != 2 || resp.Errors[0].Code != codeValidOption {
		t.Errorf("files=%d errors=%+v, want GOVALID_REQ11 が二つ", len(resp.Files), resp.Errors)
	}
	// ほかのトランスパイラの名前は unsupported
	if _, err := h.Emit(request(view, "go")); !errors.Is(err, sdk.ErrUnsupported) {
		t.Errorf("知らない transpiler の err = %v, want ErrUnsupported", err)
	}
	if _, err := h.Emit(&sdk.TranspileRequest{Transpiler: TranspilerName}); err == nil {
		t.Error("View のない要求で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}

// arrayCountAndUnionText は、配列のフィールドの length と、union のアームの検証の、出力のテキスト（plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ4
// の表、plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ2 の、包む型の Validate）を、文書から手で書いたものと比べる。
func arrayCountAndUnionText(t *testing.T) {
	_, files := emitFixture(t, "constraints")
	got := files["gen/app/validate.go"]
	for _, want := range []string{
		`// Validate は app.Tagged の各フィールドの制約を確かめる。違反の Path はフィールド名を . でつないだもの。
func (m Tagged) Validate() error {
	var violations []runtime.Violation
	for i0, x0 := range m.Tags {
		violations = validAppend(violations, "tags["+strconv.Itoa(i0)+"]", x0.Validate())
	}
	if l := len(m.Tags); l < 1 || l > 3 {
		violations = append(violations, runtime.Violation{Path: "tags", Constraint: "count"})
	}
	if l := len(m.Notes); l > 2 {
		violations = append(violations, runtime.Violation{Path: "notes", Constraint: "count"})
	}
	if l := len(m.Later); l < 2 {
		violations = append(violations, runtime.Violation{Path: "later", Constraint: "count"})
	}
	if len(violations) == 0 {
		return nil
	}
	return &runtime.ValidationError{Violations: violations}
}
`,
		`// Validate は union app.Party のアーム At（type.Address）の制約を確かめる。違反がなければ nil。
func (v PartyAt) Validate() error {
	return v.Value.Validate()
}

// Validate は union app.Party のアーム Mail（type.Email）の制約を確かめる。違反がなければ nil。
func (v PartyMail) Validate() error {
	return v.Value.Validate()
}
`,
		`// Validate は app.Deal の各フィールドの制約を確かめる。違反の Path はフィールド名を . でつないだもの。
func (m Deal) Validate() error {
	var violations []runtime.Violation
	if u0, ok := m.Buyer.(interface{ Validate() error }); ok {
		violations = validAppend(violations, "buyer", u0.Validate())
	}
	if u0, ok := m.Seller.(interface{ Validate() error }); ok {
		violations = validAppend(violations, "seller", u0.Validate())
	}
	for i0, x0 := range m.Others {
		if u1, ok := x0.(interface{ Validate() error }); ok {
			violations = validAppend(violations, "others["+strconv.Itoa(i0)+"]", u1.Validate())
		}
	}
	for _, k0 := range validKeys(m.ByName) {
		x0 := m.ByName[k0]
		if u1, ok := x0.(interface{ Validate() error }); ok {
			violations = validAppend(violations, "byName["+string(k0)+"]", u1.Validate())
		}
	}
	if len(violations) == 0 {
		return nil
	}
	return &runtime.ValidationError{Violations: violations}
}
`,
	} {
		if !strings.Contains(got, want) {
			t.Errorf("gen/app/validate.go に、手で書いたテキストがない:\n%s", want)
		}
	}
}
