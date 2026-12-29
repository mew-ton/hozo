package godesign

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// このファイルは plugins/go-design/spec/go-design.hozo のテスト: テストのパッケージの design.go の中身（ゴールデン）と、生成した口を、一時のモジュールで
// 動かしたときの振る舞いと、診断（GODESIGN_REQ6〜GODESIGN_REQ12）と、warning。入力と、ゴールデンの比べ方は fixtures_test.go。

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる plugins/go-design/spec/go-design.hozo の見出し。
var goldenFixtures = []struct {
	name   string
	covers string
}{
	{name: "flows", covers: "hozo.godesign.Requirement.GODESIGN_REQ2（出力）、Requirement.GODESIGN_REQ3（E2E テストの口）、Requirement.GODESIGN_REQ4（要求の、テストの入れ物の口）: 値を返すフローと、返さないフロー、引数のないフロー、説明のないフロー、" +
		"Given・Then と当たる引数の名前、match・for・disjoint の中から操作の op を呼ぶフロー、二つの要求の分類、説明のない要求、どこからも" +
		"指されていない要求、op のほかの宣言からの @prd.satisfies、要求だけの単位、並べた分類のケースが、どれもなくした要求の単位、フローだけの単位、基底が、テストのパッケージを作る出力と、作らない出力"},
}

// TestGolden は、入力ごとに、出力がゴールデン testdata/<名前>/expected/ とバイト単位で同じこと、go/format を通した形で
// あること、同じ View から同じバイト列を返すこと、依存するトランスパイラ（基底 go）の出力と合わせてコンパイルできる
// （一時のモジュールで go vet を通る）ことを確かめる。
func TestGolden(t *testing.T) {
	for _, fx := range goldenFixtures {
		t.Run(fx.name, func(t *testing.T) {
			t.Parallel()
			views := loadViews(t, fx.name)
			root, files := emitFixture(t, fx.name)
			checkFormatted(t, files)
			compareTree(t, fx.name, files)
			// 決定性: もう一度、別のルート（同じモジュールのパス）で出力しても、同じバイト列
			again, _, _ := emitViews(t, newRoot(t), views)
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

// writeFlows は、入力 flows の出力（依存するトランスパイラの出力と合わせたもの）と、テストのファイル tests を、一時のモジュールに
// 置いて、ルートを返す。
func writeFlows(t *testing.T, tests ...string) string {
	t.Helper()
	root, files := emitFixture(t, "flows")
	compose(t, root, loadViews(t, "flows"), files)
	for _, name := range tests {
		test, err := os.ReadFile(filepath.Join("testdata", "flows", name))
		if err != nil {
			t.Fatal(err)
		}
		writeFile(t, filepath.Join(root, name), string(test))
	}
	return root
}

// behavior は、生成した口を、一時のモジュールで、基底の出力に当てて走らせる（testdata/flows/behavior_test.go。確かめることは、
// そのファイルの頭）: run に合うテストを走らせ、names のテスト（ラベルは、フローの FQN と、要求の名前。plugins/language/spec/test-conventions.hozo）が、
// どれも通ること。
func behavior(t *testing.T, run string, names ...string) {
	t.Parallel()
	root := writeFlows(t, "behavior_test.go")
	out, err := runGo(t, root, "test", "-count=1", "-v", "-run", run, ".")
	if err != nil {
		t.Fatalf("口を満たす型のテストが落ちた: %v\n%s", err, out)
	}
	for _, name := range names {
		if !strings.Contains(out, "--- PASS: "+name+" ") {
			t.Errorf("テスト %s が、通っていない:\n%s", name, out)
		}
	}
}

// flowBehavior は、フローの口を満たす型を渡せば、フローごとのテストが、フローの FQN の名前で通ること。
func flowBehavior(t *testing.T) {
	behavior(t, "^(TestFlows|TestMixed|TestK)$",
		"TestFlows/flows.checkout", "TestFlows/flows.ping", "TestFlows/flows.rename", "TestFlows/flows.branch", "TestFlows/flows.lookup",
		"TestMixed/mixed.run", "TestMixed/design.Extra.X1", "TestK/k.go")
}

// requirementBehavior は、要求の入れ物を満たす型を渡せば、要求ごとのテストが、要求の名前で通ること（入れ物の中のサブテストも）。
func requirementBehavior(t *testing.T) {
	behavior(t, "^(TestRequirements|TestReqOnly)$",
		"TestRequirements/design.Req.R1", "TestRequirements/design.Req.R1/first", "TestRequirements/design.Req.R1/second",
		"TestRequirements/design.Req.R2", "TestRequirements/design.Req.r3", "TestRequirements/design.Extra.X1",
		"TestReqOnly/design.Req.R1", "TestReqOnly/design.Req.R2", "TestReqOnly/design.Req.r3")
}

// flowMismatch は、走らせる側の確かめ（hozo.godesign.Requirement.GODESIGN_REQ3（E2E テストの口））: Given が失敗を返せば、フローを呼ばずに落ちる。フローが失敗を
// 返せば、落ちる。どちらも、Then は呼ばれない（testdata/flows/mismatch_test.go）。差し替えていないケースは、通る。
func flowMismatch(t *testing.T) {
	t.Parallel()
	root := writeFlows(t, "behavior_test.go", "mismatch_test.go")
	out, err := runGo(t, root, "test", "-count=1", "-v", "-run", "^TestFlowMismatch$", ".")
	if err == nil {
		t.Fatalf("Given とフローが失敗を返したのに、テストが通った:\n%s", out)
	}
	for name, message := range map[string]string{
		"flows.checkout": "given: boom",
		"flows.ping":     "want no error, got boom",
	} {
		if !strings.Contains(out, "--- FAIL: TestFlowMismatch/"+name+" ") {
			t.Errorf("テスト %s が、落ちていない:\n%s", name, out)
		}
		if !strings.Contains(out, message) {
			t.Errorf("テスト %s の文面 %q がない:\n%s", name, message, out)
		}
	}
	for _, banned := range []string{"Then was called", "フローが呼ばれた"} {
		if strings.Contains(out, banned) {
			t.Errorf("落ちたケースで、%q が出た:\n%s", banned, out)
		}
	}
	for _, name := range []string{"flows.rename", "flows.branch", "flows.lookup"} {
		if !strings.Contains(out, "--- PASS: TestFlowMismatch/"+name+" ") {
			t.Errorf("差し替えていないテスト %s が、通っていない:\n%s", name, out)
		}
	}
	if n := strings.Count(out, "\n    --- FAIL: "); n != 2 {
		t.Errorf("落ちた、フローのテストが %d 個（2 のはず）:\n%s", n, out)
	}
}

// implMethods は、口を満たす型のメソッド（<型>.<メソッド> → 宣言）。incomplete が、一つずつ欠く。
var implMethods = map[string]string{
	// flowstest.FlowCases: フローごと
	"flowCases.Checkout": "func (flowCases) Checkout() flowstest.CheckoutFlowCase { return flowstest.CheckoutFlowCase{} }",
	"flowCases.Ping":     "func (flowCases) Ping() flowstest.PingFlowCase { return flowstest.PingFlowCase{} }",
	"flowCases.Rename":   "func (flowCases) Rename() flowstest.RenameFlowCase { return flowstest.RenameFlowCase{} }",
	"flowCases.Branch":   "func (flowCases) Branch() flowstest.BranchFlowCase { return flowstest.BranchFlowCase{} }",
	"flowCases.Lookup":   "func (flowCases) Lookup() flowstest.LookupFlowCase { return flowstest.LookupFlowCase{} }",
	// flowstest.Requirements: 要求ごと
	"requirements.R1": "func (requirements) R1(*testing.T) {}",
	"requirements.R2": "func (requirements) R2(*testing.T) {}",
	"requirements.R3": "func (requirements) R3(*testing.T) {}",
	"requirements.X1": "func (requirements) X1(*testing.T) {}",
	// reqonlytest.Requirements: 要求だけの単位
	"onlyRequirements.R1": "func (onlyRequirements) R1(*testing.T) {}",
	"onlyRequirements.R2": "func (onlyRequirements) R2(*testing.T) {}",
	"onlyRequirements.R3": "func (onlyRequirements) R3(*testing.T) {}",
}

// implSource は、口を満たす型を持つパッケージのテキスト。omit の宣言を、書かない。
func implSource(omit string) string {
	var b strings.Builder
	b.WriteString(`package impl

import (
	"testing"

	"example.com/app/gen/flows/flowstest"
	"example.com/app/gen/reqonly/reqonlytest"
)

type (
	flowCases        struct{}
	requirements     struct{}
	onlyRequirements struct{}
)

// Run は、口を満たす型を、走らせる関数に渡す。口のメソッドが、一つでも足りなければ、ここで、コンパイルできない。
func Run(t *testing.T) {
	flowstest.RunFlows(t, nil, flowCases{})
	flowstest.RunRequirements(t, requirements{})
	reqonlytest.RunRequirements(t, onlyRequirements{})
}

`)
	names := make([]string, 0, len(implMethods))
	for name := range implMethods {
		names = append(names, name)
	}
	sort.Strings(names) // 決まった順に書く
	for _, name := range names {
		if name != omit {
			b.WriteString(implMethods[name] + "\n")
		}
	}
	return b.String()
}

// omission は、口を満たす型から欠くメソッド（implMethods の鍵）と、その呼び名。
type omission struct{ omit, what string }

// flowOmissions は、フローのケースの漏れ。
var flowOmissions = []omission{
	{"flowCases.Checkout", "フロー flows.checkout のケース"},
	{"flowCases.Ping", "値を返さないフロー flows.ping のケース"},
	{"flowCases.Lookup", "最後のフロー flows.lookup のケース"},
}

// requirementOmissions は、要求の入れ物の漏れ。
var requirementOmissions = []omission{
	{"requirements.R1", "要求 design.Req.R1 の入れ物"},
	{"requirements.R3", "どこからも指されていない要求 design.Req.r3 の入れ物"},
	{"requirements.X1", "二つ目の分類の要求 design.Extra.X1 の入れ物"},
	{"onlyRequirements.R2", "要求だけの単位の、要求 design.Req.R2 の入れ物"},
}

// incomplete は、ケースと入れ物の漏れが、コンパイルエラーになること（CLAUDE.md「実装の漏れは、コンパイルエラーにする」）: omissions の
// メソッドを一つ欠いた型は、走らせる関数に渡すところで、コンパイルできない。
func incomplete(t *testing.T, omissions []omission) {
	t.Parallel()
	root := writeFlows(t)
	impl := filepath.Join(root, "impl", "impl.go")

	// すべてのメソッドを持つ型は、コンパイルできる（下の失敗が、ほかの理由でないこと）
	writeFile(t, impl, implSource(""))
	if out, err := runGo(t, root, "vet", "./impl"); err != nil {
		t.Fatalf("すべてのケースを持つ実装が、コンパイルできない: %v\n%s", err, out)
	}
	for _, tt := range omissions {
		method := tt.omit[strings.IndexByte(tt.omit, '.')+1:]
		writeFile(t, impl, implSource(tt.omit))
		out, err := runGo(t, root, "vet", "./impl")
		if err == nil {
			t.Errorf("%sを持たない実装が、コンパイルできた", tt.what)
			continue
		}
		if !strings.Contains(out, "missing method "+method) {
			t.Errorf("%sを持たない実装のコンパイルエラーが、足りないメソッド %s を示さない:\n%s", tt.what, method, out)
		}
	}
}

// wantLines は、入力 flows の gen/flows/flowstest/design.go に、lines のどれもがあること。
func wantLines(t *testing.T, lines ...string) {
	t.Helper()
	_, files := emitFixture(t, "flows")
	flows := files["gen/flows/flowstest/design.go"]
	for _, line := range lines {
		if !strings.Contains(flows, line) {
			t.Errorf("gen/flows/flowstest/design.go に、%q がない", line)
		}
	}
}

// outputContents は、hozo.godesign.Requirement.GODESIGN_REQ2（出力）: 出すファイルと、置き場、import の名前、公開の名前。
func outputContents(t *testing.T) {
	_, files := emitFixture(t, "flows")
	// 出すファイルは、go-design を並べた単位ごとに、テストのパッケージの design.go と、その、テストの対応表（act の単位は、
	// 並べていない）
	if got := strings.Join(sortedPaths(files), " "); got != "gen/flows/flowstest/design.go gen/flows/flowstest/hozo-tests.go-design.json "+
		"gen/gone/gonetest/design.go gen/gone/gonetest/hozo-tests.go-design.json "+
		"gen/k/ktest/design.go gen/k/ktest/hozo-tests.go-design.json gen/mixed/mixedtest/design.go gen/mixed/mixedtest/hozo-tests.go-design.json "+
		"gen/reqonly/reqonlytest/design.go gen/reqonly/reqonlytest/hozo-tests.go-design.json" {
		t.Errorf("出したファイル = %s", got)
	}
	wantLines(t,
		// N の入口のパッケージは、いつも、名前を書いて import する。別の名前空間の型は、その置き場の入口のパッケージから
		"\tflows \"example.com/app/gen/flows\"\n", "\t\"example.com/app/gen/act\"\n",
	)
	flows := files["gen/flows/flowstest/design.go"]
	// 公開の名前は、<Op>FlowCase、FlowCases、RunFlows、Requirements、RunRequirements だけ。非公開の名前は、ない
	for _, line := range strings.Split(flows, "\n") {
		for _, prefix := range []string{"func ", "type "} {
			rest, ok := strings.CutPrefix(line, prefix)
			if !ok {
				continue
			}
			name := rest[:strings.IndexAny(rest, "( ")]
			if !strings.HasSuffix(name, "FlowCase") && name != "FlowCases" && name != "RunFlows" && name != "Requirements" && name != "RunRequirements" {
				t.Errorf("gen/flows/flowstest/design.go が、文書にない名前 %s を宣言している", name)
			}
		}
	}
	// 要求だけの単位: フローの口も、N の入口のパッケージの import も、ない
	only := files["gen/reqonly/reqonlytest/design.go"]
	for _, banned := range []string{"FlowCases", "RunFlows", "context", "example.com/app/gen/reqonly"} {
		if strings.Contains(only, banned) {
			t.Errorf("gen/reqonly/reqonlytest/design.go に、%q がある", banned)
		}
	}
	// フローだけの単位: 要求の口は、ない。名前空間のパッケージの名前 k は、本体の局所の名前と当たるので、k2
	kfile := files["gen/k/ktest/design.go"]
	if strings.Contains(kfile, "Requirements") || !strings.Contains(kfile, "\tk2 \"example.com/app/gen/k\"\n") || !strings.Contains(kfile, "ops k2.Ops") {
		t.Errorf("gen/k/ktest/design.go =\n%s", kfile)
	}
	// 基底が、テストのパッケージを作る出力でも、同じパッケージに出す
	if mixed := files["gen/mixed/mixedtest/design.go"]; !strings.Contains(mixed, "\npackage mixedtest\n") {
		t.Errorf("gen/mixed/mixedtest/design.go =\n%s", mixed)
	}
}

// flowContents は、hozo.godesign.Requirement.GODESIGN_REQ3（E2E テストの口） の、行として確かめるもの。
func flowContents(t *testing.T) {
	wantLines(t,
		// 引数のフィールド: Given、Then と当たれば、末尾に _
		"\tGiven_ string\n", "\tThen_  string\n", "got, err := ops.Rename(ctx, k.Given_, k.Then_)\n",
		// Then の形: 値を返すフローと、返さないフロー
		"\tThen func(t *testing.T, got act.Receipt)\n", "\tThen func(t *testing.T)\n", "\tThen func(t *testing.T, got *string)\n",
		// 走らせる側: フローの FQN の名前で、Given、フロー、正常に終わったことの確かめ、Then
		"t.Run(\"flows.checkout\", func(t *testing.T) {\n", "if err := k.Given(ctx); err != nil {\n", "t.Fatalf(\"given: %v\", err)\n",
		"err := ops.Ping(ctx)\n", "t.Fatalf(\"want no error, got %v\", err)\n", "k.Then(t, got)\n", "k.Then(t)\n",
		"func RunFlows(t *testing.T, ops flows.Ops, c FlowCases) {\n",
		// フローの説明: 二行以上なら、行ごとに続ける。説明がなければ、一行目だけ
		"// フロー: 二行以上の説明を持つフロー。\n// 引数の名前が、Given、Then と当たる。\ntype RenameFlowCase struct {\n",
		"足りない確かめ。\ntype PingFlowCase struct {\n",
	)
}

// requirementContents は、hozo.godesign.Requirement.GODESIGN_REQ4（要求の、テストの入れ物の口） の、行として確かめるもの。
func requirementContents(t *testing.T) {
	wantLines(t,
		// 要求: 分類の順、その中は、ケースの宣言順。メソッドの名前は、先頭を大文字に。テストの名前は、もとのケースの名前
		"// Requirements は、要求ごとの、テストの入れ物。要求（design.Req、design.Extra のケース）ごとに、メソッド一つ（宣言順）。中身は、人か AI が書く。\n",
		// 走らせる側は、入れ物を、その場の関数で包んで呼ぶ（hozo.godesign.Requirement.GODESIGN_REQ4（要求の、テストの入れ物の口））
		"\tt.Run(\"design.Req.r3\", func(t *testing.T) {\n\t\tc.R3(t)\n\t})\n", "func RunRequirements(t *testing.T, c Requirements) {\n",
		// 説明のない要求と、二行以上の説明
		"\t// R2 は、要求 design.Req.R2。\n", "\t// X1 は、要求 design.Extra.X1: 二行以上の説明を持つ要求。\n\t// 二行目。\n\t//\n\t// 空行の後の行。\n",
	)
}

// designContents は、hozo.godesign.Requirement.GODESIGN_REQ5（指している設計） の、行として確かめるもの。
func designContents(t *testing.T) {
	wantLines(t,
		// 指している設計: 名前空間の FQN の辞書順、その中は宣言順。同じ宣言は、一度だけ。op のほかの宣言（model、状態、read、効果、例外）も
		// 例外も
		"\t// 指している設計: act.buy、act.count、flows.checkout\n", "\t// 指している設計: data.Row、data.rows、data.first、data.add、data.Missing\n",
		"\t// 指している設計: なし\n", "\t// 指している設計: data.first、flows.checkout\n",
	)
}

// warnNothing は、hozo.godesign.Requirement.GODESIGN_REQ1（対象）と GODESIGN_REQ13 の warning: フローがなく、requirements が空の単位は、ファイルを出さず
// warning（コードは GODESIGN_REQ13）を一つ。並べた分類のケースが、どれもなくした要求の単位（要求が一つもない）も、warning を一つ返し、ファイルは出す。
func warnNothing(t *testing.T) {
	root := newRoot(t)
	files, diags, warnings := emitViews(t, root, loadViews(t, "empty"))
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 2 {
		t.Fatalf("empty: files=%v 診断=%+v warnings=%+v, want warning が二つだけ", sortedPaths(files), diags, warnings)
	}
	for i, at := range []string{"app", "other"} {
		if ir.Val(warnings[i].Code) != codeNothing || ir.Val(warnings[i].At) != at || !strings.Contains(warnings[i].Message, "@prd.business.flow") || !strings.Contains(warnings[i].Message, "requirements") {
			t.Errorf("empty: warning = %+v, want コードが %s、At が %s", warnings[i], codeNothing, at)
		}
	}
	// 並べた分類のケースが、どれも印 prd.retired の付いたもの（入力 flows の単位 gone）: 要求が一つもないので、warning を一つ返し、
	// メソッドのない Requirements と RunRequirements を出す
	files, _, warnings = emitViews(t, newRoot(t), loadViews(t, "flows"))
	var gone []plugin.Warning
	for _, w := range warnings {
		if ir.Val(w.Code) == codeNothing {
			gone = append(gone, w)
		}
	}
	if len(gone) != 1 || ir.Val(gone[0].At) != "gone" || !strings.Contains(gone[0].Message, "@prd.business.flow") || !strings.Contains(gone[0].Message, "@prd.retired") {
		t.Errorf("flows: コード %s の warning = %+v, want At が gone の一つだけ（メッセージに @prd.business.flow と @prd.retired）", codeNothing, gone)
	}
	if !strings.Contains(files["gen/gone/gonetest/design.go"], "type Requirements interface {\n}\n") {
		t.Error("flows: 単位 gone に、メソッドのない Requirements がない")
	}
	resp, err := Handler{}.Emit(request(loadViews(t, "empty")[0], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Warnings) != 1 || len(resp.Errors) != 0 {
		t.Errorf("empty: 応答 = %+v, want warning が一つだけ", resp)
	}
}

// requirementRetired は、hozo.godesign.Requirement.GODESIGN_REQ4 の、なくした要求（印 prd.retired の付いたケース。入力 flows の design.Req.R4）:
// 入れ物の口（Requirements のメソッドと、RunRequirements の行）を持たない。GODESIGN_REQ14 の warning にならないことは、warnUnreferenced が数える。
func requirementRetired(t *testing.T) {
	files, _, _ := emitViews(t, newRoot(t), loadViews(t, "flows"))
	for _, p := range []string{"gen/flows/flowstest/design.go", "gen/reqonly/reqonlytest/design.go"} {
		content, ok := files[p]
		if !ok {
			t.Fatalf("flows: %s がない", p)
		}
		if strings.Contains(content, "R4") {
			t.Errorf("flows: %s に、なくした要求 design.Req.R4 の口がある", p)
		}
	}
}

// warnUnreferenced は、hozo.godesign.Requirement.GODESIGN_REQ5（指している設計）と GODESIGN_REQ14 の warning: どこからも指されていない要求は、
// 要求ごとに、それを並べた単位ごとに、warning（コードは GODESIGN_REQ14）を一つ（位置は、その分類）で、口は、出す。
func warnUnreferenced(t *testing.T) {
	files, diags, warnings := emitViews(t, newRoot(t), loadViews(t, "flows"))
	if len(diags) != 0 || len(warnings) != 3 {
		t.Fatalf("flows: 診断=%+v warnings=%+v, want warning が三つだけ（design.Req を並べた、flows と reqonly の単位。要求が一つもない単位 gone は warnNothing）", diags, warnings)
	}
	for _, w := range warnings {
		if ir.Val(w.Code) == codeNothing {
			continue
		}
		if ir.Val(w.Code) != codeUnreferenced || ir.Val(w.At) != "design.Req" || !strings.Contains(w.Message, "design.Req.r3") {
			t.Errorf("flows: warning = %+v, want コードが %s、At が design.Req", w, codeUnreferenced)
		}
	}
	if !strings.Contains(files["gen/reqonly/reqonlytest/design.go"], "\tR3(t *testing.T)\n") {
		t.Error("flows: どこからも指されていない要求の、入れ物の口がない")
	}
}

// diagnosticFixtures は、診断を返す入力（testdata/<名前>/。名前の番号は、前の ID のもの: plugins/go-design/spec/go-design.hozo「前の ID」）と、
// そのコード。期待する診断は testdata/<名前>/expected/errors.txt
// （一行に、コード、位置、メッセージをタブで区切って。View の順、その中は返した順）。
var diagnosticFixtures = []struct{ name, code string }{
	{"godesign1", codeFlowExport}, // @prd.business.flow の付いた op に export がない
	{"godesign2", codeFlowShape},  // @prd.business.flow の付いた op が、本体を持たない、または never を返す
	{"godesign3", codeFlowCalls},  // フローの op の配線が、操作の op でないものを呼ぶ
	{"godesign4", codeFlowHome},   // フローを持つ名前空間に、@prd.usecase.of の付いた op がある
	{"godesign5", codeOption},     // [emit.options.go-design] の誤り
	{"godesign6", codeTestName},   // テストのパッケージに足す名前が、当たる、または Go の公開の名前にならない
	{"godesign7", codeTestDir},    // テストのパッケージのディレクトリが、同じ単位が出力する子の名前空間の出力先と重なる
}

// warningFixtures は、warning を返す入力（testdata/<名前>/）と、そのコード。viewer が空でなければ、その名前空間の View だけを出力する。
var warningFixtures = []struct{ name, viewer, code string }{
	{"empty", "", codeNothing},             // フローがなく、requirements が空の単位
	{"flows", "gone", codeNothing},         // フローがなく、並べた分類のケースが、どれも、なくした要求の単位
	{"flows", "reqonly", codeUnreferenced}, // どこからも指されていない要求
}

// TestErrorCodes は、go-design が返すエラーコードと重さが、仕様（plugins/go-design/spec/go-design.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと重さと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にない
// コードを返さず、仕様の例外のどれもが、入力（diagnosticFixtures と warningFixtures）を一つ持つ。重さが error の例外のコードは、
// 入力が、応答の errors で返し（断る要求のテストの rejects が確かめる）、warning の例外のコードは、入力が、応答の warnings の
// 要素の code で返す（errors は、空）。
// go-design では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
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
	for _, c := range hozotest.ErrorCodes(spec, "hozo.godesign") {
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
		// 要求ごとのテスト（warnNothing、warnUnreferenced）が確かめる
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

// rejects は、断る要求のテスト（requirements_test.go の GODESIGN_REQ6〜GODESIGN_REQ12）が呼ぶ: 入力 name が、エラーコード code だけで断られ、
// 診断（コード、位置、メッセージ）がゴールデンと同じであること。診断を返した出力が、ファイルも warning も返さないことは、emitViews が
// 確かめる。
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
		b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
	}
	compareTree(t, name, map[string]string{"errors.txt": b.String()})
}

// TestDiagnosticPositions は、診断の位置（plugins/go-design/spec/go-design.hozo の、例外の説明）と、その数。GODESIGN_REQ10 は位置なし。
func TestDiagnosticPositions(t *testing.T) {
	for name, want := range map[string]map[string]int{
		"godesign1": {"flows.hidden": 1, "flows.also": 1},
		// 葉と、never を返す op
		"godesign2": {"flows.leaf": 1, "flows.fail": 1},
		// 呼んだ先ごとに、一つ（同じ先を二度呼んでも、一つ）。位置は、フローの op
		"godesign3": {"flows.callsPlain": 1, "flows.callsHelper": 1, "flows.callsFlow": 1, "flows.callsState": 3, "flows.nested": 3},
		// @prd.usecase.of の付いた op（フローでもある op を含む）。フローを持たない名前空間の op は、当たらない
		"godesign4": {"flows.local": 1, "flows.both": 1},
		"godesign5": {"": 8},
		// 当たった自分の名前を生んだフローの op か、要求の分類。決まった名前が当たったなら、相手の名前を生んだ宣言（葉の op、分類）
		"godesign6": {"leafy.flow": 1, "leafy.x": 1, "typed.Flows": 1, "typed.Requirements": 1,
			"hidden._secret": 1, "design.Hidden": 1, "design.Other": 2},
		// 最初のフローの op。フローがなければ、最初の要求の分類
		"godesign7": {"n.first": 1, "design.Req": 1},
	} {
		_, diags, _ := emitViews(t, newRoot(t), loadViews(t, name))
		got := map[string]int{}
		for _, d := range diags {
			got[ir.Val(d.At)]++
		}
		if len(got) != len(want) {
			t.Errorf("%s: 位置 = %v, want %v", name, got, want)
		}
		for at, n := range want {
			if got[at] != n {
				t.Errorf("%s: 位置 %q の診断が %d 個（%d のはず。%v）", name, at, got[at], n, got)
			}
		}
	}
}

// flowShapeMessages は GODESIGN_REQ7 の二つの条件: 本体を持たない op と、never を返す op は、別のメッセージ（never を返す op も、
// 本体を持たないので、never を先に見る）。
func flowShapeMessages(t *testing.T) {
	_, diags, _ := emitViews(t, newRoot(t), loadViews(t, "godesign2"))
	for _, d := range diags {
		switch ir.Val(d.At) {
		case "flows.leaf":
			if !strings.Contains(d.Message, "本体を持たない") {
				t.Errorf("flows.leaf: %s", d.Message)
			}
		case "flows.fail":
			if !strings.Contains(d.Message, "never を返す") {
				t.Errorf("flows.fail: %s", d.Message)
			}
		}
	}
}

// testDirSkipped は GODESIGN_REQ12 の、確かめない条件: 基底も、テストのパッケージを作る出力（葉の op がある）では、基底が GO_REQ18 を返すので、
// 重ねて返さない。置き場が要るので、module がないときも、返さない（基底が GO_REQ22 を返す）。
func testDirSkipped(t *testing.T) {
	views := loadViews(t, "godesign7")
	_, diags, _ := emitViews(t, newRoot(t), views)
	if len(diags) != 2 || diags[0].Code != codeTestDir || ir.Val(diags[0].At) != "n.first" || ir.Val(diags[1].At) != "design.Req" {
		t.Errorf("診断 = %+v, want n.first と design.Req の GODESIGN_REQ12（m は、基底が GO_REQ18 を返す）", diags)
	}
	if _, diags, _ = emitViews(t, "", noModule(views)); len(diags) != 0 {
		t.Errorf("module がないとき: 診断 = %+v, want なし", diags)
	}
}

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
	if _, err := h.Emit(request(view, "go-http")); !errors.Is(err, sdk.ErrUnsupported) {
		t.Errorf("知らない transpiler の err = %v, want ErrUnsupported", err)
	}
	if _, err := h.Emit(&sdk.TranspileRequest{Transpiler: TranspilerName}); err == nil {
		t.Error("View のない要求で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}
