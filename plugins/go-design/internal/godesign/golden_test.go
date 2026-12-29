package godesign

import (
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"
)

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
