package godesign

import (
	"bytes"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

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
	{"godesign8", codeFlowBy},     // フローの呼び出しの @prd.by のアクターが、呼んだ op の @prd.usecase.of にない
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
		// @prd.by ごとに、一つ。位置は、フローの op
		"godesign8": {"flows.wrongActor": 3, "flows.nested": 2},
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
