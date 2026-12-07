package gocli

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/go-cli/internal/spec/goclitest"
)

// TestRequirements は、go-cli 自身の要求（plugins/go-cli/spec/go-cli.hozo の hozo.gocli.Requirement）と、語彙 cli の約束
// （plugins/cli/spec/cli.hozo の cli.contracts.Run）を、仕様から作った口（goclitest.RunRequirements）で走らせる。要求か約束のケースを足せば、
// requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	goclitest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。出力の形は golden_test.go の関数で、生成したコードの振る舞いは、入力の
// behavior_test.go のテスト（behaviorTests）で確かめる。
type requirements struct{}

func (requirements) GOCLI_REQ1(t *testing.T) {
	t.Run("placement", outputPlacement)
	t.Run("noCommands", outputNoCommands)
	t.Run("dir", outputDir)
	behave(t, "locals", "TestEnv", "TestIn")
}

func (requirements) GOCLI_REQ2(t *testing.T) {
	behave(t, "commands", "TestAddInput", "TestCopyInput", "TestMoveInput", "TestBare")
	behave(t, "shapes", "TestRequired", "TestValidate")
}

func (requirements) GOCLI_REQ3(t *testing.T) {
	t.Run("lines", functionLines)
	t.Run("helpers", functionHelpers)
	t.Run("sameShape", functionSameShape)
	behave(t, "shapes", "TestSameArguments", "TestThrown")
}

func (requirements) GOCLI_REQ4(t *testing.T) {
	behave(t, "commands", "TestTool", "TestDemo", "TestPresenter", "TestJSONPresenter")
}

func (requirements) GOCLI_REQ5(t *testing.T) {
	behave(t, "shapes", "TestUsage")
}

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) GOCLI_REQ6(t *testing.T)  { rejects(t, "cli1", codeCLIParams) }
func (requirements) GOCLI_REQ7(t *testing.T)  { rejects(t, "cli2", codeCLISource) }
func (requirements) GOCLI_REQ8(t *testing.T)  { rejects(t, "cli3", codeCLIFieldType) }
func (requirements) GOCLI_REQ9(t *testing.T)  { rejects(t, "cli4", codeCLIArrayArg) }
func (requirements) GOCLI_REQ10(t *testing.T) { rejects(t, "cli5", codeCLIDuplicate) }
func (requirements) GOCLI_REQ11(t *testing.T) { rejects(t, "cli6", codeCLIExport) }
func (requirements) GOCLI_REQ12(t *testing.T) { rejects(t, "cli7", codeCLIDir) }
func (requirements) GOCLI_REQ13(t *testing.T) { rejects(t, "cli8", codeCLIOption) }
func (requirements) GOCLI_REQ14(t *testing.T) { rejects(t, "cli9", codeCLIValidate) }
func (requirements) GOCLI_REQ15(t *testing.T) { rejects(t, "cli10", codeCLIPosition) }
func (requirements) GOCLI_REQ16(t *testing.T) { rejects(t, "cli11", codeCLIOptional) }
func (requirements) GOCLI_REQ17(t *testing.T) { rejects(t, "cli12", codeCLIBoth) }
func (requirements) GOCLI_REQ18(t *testing.T) { rejects(t, "cli13", codeCLIDefaultType) }
func (requirements) GOCLI_REQ19(t *testing.T) { rejects(t, "cli14", codeCLIDefault) }

// ---- 断らずに、warning で知らせる要求

func (requirements) GOCLI_REQ20(t *testing.T) { outputNoCommands(t) }

// ---- 語彙 cli の約束（plugins/cli/spec/cli.hozo の cli.contracts.Run）。生成した CLI を動かして確かめる

// 約束 cli.contracts.Run.Arguments（引数の解釈）を、生成した CLI を動かして確かめる。
func (requirements) Arguments(t *testing.T) {
	behave(t, "commands", "TestTool", "TestDemo", "TestAddInput", "TestCopyInput", "TestMoveInput", "TestBare")
	behave(t, "shapes", "TestRequired", "TestValidate", "TestSameArguments")
}

// 約束 cli.contracts.Run.Outcome（実行と、終了コードと、既定の表示）を、生成した CLI を動かして確かめる。
func (requirements) Outcome(t *testing.T) {
	behave(t, "commands", "TestTool", "TestDemo", "TestPresenter", "TestJSONPresenter")
	behave(t, "shapes", "TestThrown")
}

// 約束 cli.contracts.Run.Usage（使い方の表示）を、生成した CLI を動かして確かめる。
func (requirements) Usage(t *testing.T) {
	behave(t, "commands", "TestTool", "TestDemo")
	behave(t, "shapes", "TestUsage")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior_test.go のテスト。TestEveryBehaviorIsRequired が、入力の
// behavior_test.go のテストと、ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"commands": {"TestAddInput", "TestBare", "TestCopyInput", "TestDemo", "TestJSONPresenter", "TestMoveInput", "TestPresenter", "TestTool"},
	"locals":   {"TestEnv", "TestIn"},
	"shapes":   {"TestRequired", "TestSameArguments", "TestThrown", "TestUsage", "TestValidate"},
}

// TestEveryBehaviorIsRequired は、入力の behavior_test.go のテストが、どれも、どれかの要求から走ること（behaviorTests）:
// 要求に結ばないテストを足せば、ここで落ちる。
func TestEveryBehaviorIsRequired(t *testing.T) {
	re := regexp.MustCompile(`(?m)^func (Test\w+)\(t \*testing\.T\)`)
	for _, fx := range goldenFixtures {
		if !fx.behavior {
			continue
		}
		src, err := os.ReadFile(filepath.Join("testdata", fx.name, "behavior_test.go"))
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, m := range re.FindAllStringSubmatch(string(src), -1) {
			got = append(got, m[1])
		}
		sort.Strings(got)
		if want := behaviorTests[fx.name]; strings.Join(got, " ") != strings.Join(want, " ") {
			t.Errorf("testdata/%s/behavior_test.go のテスト = %v、要求が走らせるもの = %v", fx.name, got, want)
		}
	}
}

// behave は、入力 name の出力（基底 go と go-valid の出力と合わせたもの）を、一時のモジュールに置き、testdata/<name>/behavior_test.go の
// テスト tests だけを走らせる。
func behave(t *testing.T, name string, tests ...string) {
	t.Helper()
	t.Run(name, func(t *testing.T) {
		t.Parallel()
		root, files := emitFixture(t, name)
		compose(t, root, loadViews(t, name), files)
		src, err := os.ReadFile(filepath.Join("testdata", name, "behavior_test.go"))
		if err != nil {
			t.Fatal(err)
		}
		writeFile(t, filepath.Join(root, "behavior_test.go"), string(src))
		out, err := runGo(t, root, "test", "-count=1", "-v", "-run", "^("+strings.Join(tests, "|")+")$", ".")
		if err != nil {
			t.Fatalf("%s の %v が落ちた: %v\n%s", name, tests, err, out)
		}
		for _, test := range tests {
			if !strings.Contains(out, "--- PASS: "+test+" ") {
				t.Errorf("%s の %s が走らなかった:\n%s", name, test, out)
			}
		}
	})
}
