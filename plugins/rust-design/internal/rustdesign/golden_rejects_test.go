package rustdesign

import (
	"bytes"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

// rejects は、断る要求のテスト（requirements_test.go の、rejects を呼ぶメソッド）が呼ぶ: 入力 name が、エラーコード code だけで
// 断られ、診断（コード、位置、メッセージ）がゴールデンと同じであること。診断を返した出力が、ファイルも warning も返さないことは、emitViews が
// 確かめる。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	_, diags, _ := emitViews(t, loadViews(t, name))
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

// warns は、warning で知らせる要求のテスト（requirements_test.go の RUSTDESIGN_REQ8、RUSTDESIGN_REQ9）が呼ぶ: 入力 name が、断られず、
// warning（コード code だけ）を返し、warning（コード、位置、メッセージ）がゴールデンと同じであること。ファイルは、出す。
func warns(t *testing.T, name, code string) {
	t.Helper()
	files, diags, warnings := emitViews(t, loadViews(t, name))
	if len(diags) != 0 {
		t.Fatalf("診断 = %+v, want なし", diags)
	}
	if len(warnings) == 0 {
		t.Fatal("warning がない")
	}
	if len(files) == 0 {
		t.Error("warning を返した出力が、ファイルを出さなかった")
	}
	var b bytes.Buffer
	for _, w := range warnings {
		if ir.Val(w.Code) != code {
			t.Errorf("コード %s の warning がある（%s だけのはず）: %s", ir.Val(w.Code), code, w.Message)
		}
		b.WriteString(ir.Val(w.Code) + "\t" + ir.Val(w.At) + "\t" + w.Message + "\n")
	}
	compareTree(t, name, map[string]string{"warnings.txt": b.String()})
}

// warnUnreferencedInReqs は Requirement.RUSTDESIGN_REQ9 の、入力 reqs での数: どこからも指されていない要求は design.Req.r3 だけで、なくした
// 要求 design.Req.R4 は、指されていなくても warning にならない。要求のない単位 bare は、RUSTDESIGN_REQ8 の warning を一つ。
func warnUnreferencedInReqs(t *testing.T) {
	_, _, warnings := emitViews(t, loadViews(t, "reqs"))
	var got []string
	for _, w := range warnings {
		got = append(got, ir.Val(w.Code)+" "+ir.Val(w.At))
	}
	want := []string{codeUnreferenced + " design.Req", codeNothing + " bare"}
	if strings.Join(got, ",") != strings.Join(want, ",") {
		t.Errorf("reqs の warning = %v, want %v", got, want)
	}
	for _, w := range warnings {
		if strings.Contains(w.Message, "R4") {
			t.Errorf("なくした要求の warning: %s", w.Message)
		}
	}
}

// withSourceDir は、views の、どの出力の設定にも、基底 rust のオプション source_dir を dir にしたもの。
func withSourceDir(views []*ir.View, dir string) []*ir.View {
	out := make([]*ir.View, len(views))
	for i, view := range views {
		v := *view
		options := ir.TranspilerOptions{}
		for k, o := range v.Config.Options {
			options[k] = o
		}
		options["rust"] = map[string]any{rustlang.OptionSourceDir: dir}
		v.Config.Options = options
		out[i] = &v
	}
	return out
}

// TestLayoutError は、plugins/rust-design/spec/rust-design.hozo の名前空間の説明: 出力の置き場を求められない設定（基底が RUST_REQ20 で断る
// source_dir）では、ファイルを返さず、基底の診断を、重ねて返さない。置き場によらない診断（RUSTDESIGN_REQ5）と warning（RUSTDESIGN_REQ9）は、返す。
func TestLayoutError(t *testing.T) {
	files, diags, warnings := emitViews(t, withSourceDir(loadViews(t, "reqs"), "elsewhere"))
	if len(files) != 0 || len(diags) != 0 {
		t.Errorf("files=%v 診断=%+v, want どちらも空（RUST_REQ20 は基底が返す）", sortedPaths(files), diags)
	}
	if len(warnings) == 0 {
		t.Error("置き場を求められないときも、warning を返す")
	}
	_, diags, _ = emitViews(t, withSourceDir(loadViews(t, "rustdesign5"), "elsewhere"))
	if len(diags) == 0 || diags[0].Code != codeOption {
		t.Errorf("診断 = %+v, want RUSTDESIGN_REQ5", diags)
	}
}

// TestBrokenView: View が欠けている（Program がない、viewer の名前空間が Program にない）のは、利用者の仕様の誤りではないので、
// 診断ではなく error で終わる（hozoc からは hozo.plugin_host.Crashed）。
func TestBrokenView(t *testing.T) {
	view := loadViews(t, "reqs")[0]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "app", Config: view.Config},
		"viewer が Program にない": {Version: ir.Version, Viewer: "nowhere", Config: view.Config, Program: view.Program},
	} {
		out, err := Emit(request(v, TranspilerName))
		if err == nil || out != nil {
			t.Errorf("%s: out=%+v err=%v, want error だけ", name, out, err)
		}
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で、warning は応答の warnings で返す
// （plugins/language/spec/plugin-protocol.hozo「emit」）。ほかのトランスパイラの名前の要求と、import、coverage は、unsupported。
func TestHandler(t *testing.T) {
	h := Handler{}
	var app *ir.View
	for _, v := range loadViews(t, "reqs") {
		if v.Viewer == "app" {
			app = v
		}
	}
	resp, err := h.Emit(request(app, TranspilerName))
	if err != nil || len(resp.Files) != 2 || len(resp.Errors) != 0 || len(resp.Warnings) != 1 {
		t.Fatalf("resp = %+v, err = %v, want ファイル二つと warning 一つ", resp, err)
	}
	resp, err = h.Emit(request(loadViews(t, "rustdesign5")[0], TranspilerName))
	if err != nil || len(resp.Files) != 0 || len(resp.Errors) != 2 || len(resp.Warnings) != 0 {
		t.Errorf("resp = %+v, err = %v, want 診断二つ", resp, err)
	}
	if _, err := h.Emit(request(app, "rust")); err == nil || !strings.Contains(err.Error(), sdk.ErrUnsupported.Error()) {
		t.Errorf("トランスパイラ rust の要求: err = %v, want unsupported", err)
	}
	if _, err := h.Import(nil); err != sdk.ErrUnsupported {
		t.Errorf("Import: err = %v, want unsupported", err)
	}
	if _, err := h.Coverage(nil); err != sdk.ErrUnsupported {
		t.Errorf("Coverage: err = %v, want unsupported", err)
	}
}

// flowTargets は Requirement.RUSTDESIGN_REQ1（対象）と、約束 prd.contracts.FlowTests.Flows: フローは、単位の対象の op のうち prd.business.flow の
// 付いたもので、宣言順に、要求より先に並ぶ。フローだけの単位（solo）も、口を出す。
func flowTargets(t *testing.T) {
	files := emitFixture(t, "flows")
	for p, want := range map[string][]string{
		"src/flows/rust_design.rs": {"flows.checkout", "flows.ping", "flows.rename", "flows.branch", "flows.lookup", "design.Req.R1"},
		"src/solo/rust_design.rs":  {"solo.once"},
	} {
		if got := labels(files[p]); strings.Join(got, " ") != strings.Join(want, " ") {
			t.Errorf("%s のケース = %v, want %v", p, got, want)
		}
	}
	if len(files) != 4 {
		t.Errorf("ファイル = %v, want rust_design.rs が二つと、テストの対応表が二つ（基底だけの単位 act には、出さない）", sortedPaths(files))
	}
}

// flowCases は Requirement.RUSTDESIGN_REQ10（E2E テストの口）の、どの入力にも言える形: <Op>FlowCase の構造体は、フローごとに一つで、最後の
// 二つのフィールドが given と then。FlowCases のメソッドは、フローの Ops のメソッドの名前で、<Op>FlowCase を返す。
func flowCases(t *testing.T) {
	files := emitFixture(t, "flows")
	content := files["src/flows/rust_design.rs"]
	structs := regexp.MustCompile(`(?m)^pub struct (\w+)FlowCase \{\n((?:    .*\n)*)\}$`).FindAllStringSubmatch(content, -1)
	var got []string
	for _, m := range structs {
		got = append(got, m[1])
		fields := regexp.MustCompile(`(?m)^    pub (\w+):`).FindAllStringSubmatch(m[2], -1)
		n := len(fields)
		if n < 2 || fields[n-2][1] != "given" || fields[n-1][1] != "then" {
			t.Errorf("%sFlowCase の最後のフィールドが、given、then でない", m[1])
		}
	}
	if want := []string{"Checkout", "Ping", "Rename", "Branch", "Lookup"}; strings.Join(got, " ") != strings.Join(want, " ") {
		t.Errorf("<Op>FlowCase = %v, want %v", got, want)
	}
	var methods []string
	for _, m := range regexp.MustCompile(`(?m)^    fn (\w+)\(&self\) -> (\w+)FlowCase;$`).FindAllStringSubmatch(content, -1) {
		methods = append(methods, m[1]+":"+m[2])
	}
	if want := []string{"checkout:Checkout", "ping:Ping", "rename:Rename", "branch:Branch", "lookup:Lookup"}; strings.Join(methods, " ") != strings.Join(want, " ") {
		t.Errorf("FlowCases のメソッド = %v, want %v", methods, want)
	}
	// given、then と当たる引数は、末尾に _
	if !strings.Contains(content, "    pub given_: String,\n    pub then_: String,\n") {
		t.Error("flows.rename の引数 given、then が、given_、then_ になっていない")
	}
}

// flowTestMap は Requirement.RUSTDESIGN_REQ2（出力）の「テストの対応表」の、フローを持つ出力: 対応表は、出した rust_design.rs のテキストから、
// rustlang.TestMap で作ったものと同じで、フローと要求のケースを、行の順に、一つずつ持つ。
func flowTestMap(t *testing.T) {
	files := emitFixture(t, "flows")
	for _, dir := range []string{"src/flows", "src/solo"} {
		source := dir + "/rust_design.rs"
		tests, err := rustlang.TestMap(source, files[source])
		if err != nil {
			t.Fatal(err)
		}
		want := sdk.TestMapFile(dir, TranspilerName, tests)
		if got := files[want.Path]; got != want.Content {
			t.Errorf("%s = %q, want %q", want.Path, got, want.Content)
		}
		if got, n := len(tests), len(labels(files[source])); got != n || got == 0 {
			t.Errorf("%s の対応表のテストの数 = %d, want ケースの数 %d", want.Path, got, n)
		}
	}
}

// quietWithFlows は Requirement.RUSTDESIGN_REQ8 と、約束 prd.contracts.RequirementTests.Empty: フローを持つ単位は、requirements が空でも
// （入力 flows の単位 solo）、warning を返さない。
func quietWithFlows(t *testing.T) {
	_, diags, warnings := emitViews(t, loadViews(t, "flows"))
	if len(diags) != 0 || len(warnings) != 0 {
		t.Errorf("診断 = %+v、warning = %+v, want どちらもなし", diags, warnings)
	}
}
