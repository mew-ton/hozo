package rustcli

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/rust-cli/internal/spec/rustclitest"
)

// TestRequirements は、rust-cli の要求を、仕様から作った口（rustclitest.RunRequirements）で走らせる: rust-cli 自身の要求
// （plugins/rust-cli/spec/rust-cli.hozo の hozo.rustcli.Requirement）と、語彙 cli の、言語に依らない約束（plugins/cli/spec/cli.hozo の
// cli.contracts.Run）の、ケースごとに一つ。要求か約束のケースを足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	rustclitest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は、ケースの入力のゴールデン（golden）と golden_test.go の関数で、
// 振る舞いは、入力の behavior.rs のテスト（behaviorTests）で確かめる。
type requirements struct{}

// ---- rust-cli 自身の要求（hozo.rustcli.Requirement）

func (requirements) RUSTCLI_REQ1(t *testing.T) {
	golden(t, "RUSTCLI_REQ1")
	t.Run("noCommands", noCommands)
	behave(t, "commands", "bare_commands", "presenter")
}

func (requirements) RUSTCLI_REQ2(t *testing.T) {
	behave(t, "commands", "add_input", "copy_input", "move_input", "plain_without_validation")
	behave(t, "shapes", "required", "validate", "same_arguments")
}

func (requirements) RUSTCLI_REQ3(t *testing.T) {
	golden(t, "RUSTCLI_REQ3")
	t.Run("sameShape", sameShape)
	behave(t, "shapes", "same_arguments", "thrown")
}

func (requirements) RUSTCLI_REQ4(t *testing.T) {
	behave(t, "commands", "tool_scenarios", "demo_scenarios", "presenter", "json_presenter")
	behave(t, "shapes", "thrown")
}

func (requirements) RUSTCLI_REQ5(t *testing.T) {
	behave(t, "commands", "tool_scenarios", "demo_scenarios")
	behave(t, "shapes", "usage")
}

// hozo-runtime の名前の形と、誤りの文言。手順そのものは、hozo-runtime の単体テスト（plugins/rust/runtime/src/cli.rs。`make test` が走らせる）も
// 確かめる。
func (requirements) RUSTCLI_REQ6(t *testing.T) {
	behave(t, "commands", "tool_scenarios", "demo_scenarios", "bare_commands", "presenter", "json_presenter")
}

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) RUSTCLI_REQ7(t *testing.T) { rejects(t, "rustcli7", codeOption) }

func (requirements) RUSTCLI_REQ9(t *testing.T) { rejects(t, "rustcli9", codeExitCode) }

// ---- 断らずに、warning で知らせる要求

func (requirements) RUSTCLI_REQ8(t *testing.T) {
	golden(t, "RUSTCLI_REQ8")
	t.Run("noCommands", noCommands)
	t.Run("noWarningWithErrors", noWarningWithErrors)
}

// ---- 語彙 cli の約束（plugins/cli/spec/cli.hozo の cli.contracts.Run）。生成した CLI を動かして確かめる

func (requirements) Arguments(t *testing.T) {
	behave(t, "commands", "tool_scenarios", "demo_scenarios", "add_input", "copy_input", "move_input", "bare_commands", "plain_without_validation")
	behave(t, "shapes", "required", "validate", "same_arguments", "usage")
}

func (requirements) Outcome(t *testing.T) {
	behave(t, "commands", "tool_scenarios", "demo_scenarios", "presenter", "json_presenter")
	behave(t, "shapes", "thrown")
}

func (requirements) Usage(t *testing.T) {
	behave(t, "commands", "tool_scenarios", "demo_scenarios", "bare_commands")
	behave(t, "shapes", "usage")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior.rs のテスト。TestEveryBehaviorIsRequired が、入力の behavior.rs のテストと、
// ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"commands": {"add_input", "bare_commands", "copy_input", "demo_scenarios", "json_presenter", "move_input", "plain_without_validation",
		"presenter", "tool_scenarios"},
	"shapes": {"required", "same_arguments", "thrown", "usage", "validate"},
}

// TestEveryBehaviorIsRequired は、入力の behavior.rs のテストが、どれも、どれかの要求から走ること（behaviorTests）: 要求に結ばないテストを
// 足せば、ここで落ちる。
func TestEveryBehaviorIsRequired(t *testing.T) {
	re := regexp.MustCompile(`(?m)^#\[test\]\nfn (\w+)\(\)`)
	for _, fx := range goldenFixtures {
		if !fx.behavior {
			continue
		}
		src, err := os.ReadFile(filepath.Join("testdata", fx.name, "behavior.rs"))
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, m := range re.FindAllStringSubmatch(string(src), -1) {
			got = append(got, m[1])
		}
		sort.Strings(got)
		if want := behaviorTests[fx.name]; strings.Join(got, " ") != strings.Join(want, " ") {
			t.Errorf("testdata/%s/behavior.rs のテスト = %v、要求が走らせるもの = %v", fx.name, got, want)
		}
	}
}

// TestEveryFixtureIsRequired は、入力（goldenFixtures）の req と also が、どれも、golden を呼ぶ要求のケースであること: ケースでない名前の入力は、
// どの要求からも走らない。
func TestEveryFixtureIsRequired(t *testing.T) {
	cases := map[string]bool{"RUSTCLI_REQ1": true, "RUSTCLI_REQ3": true, "RUSTCLI_REQ8": true}
	for _, fx := range goldenFixtures {
		for _, req := range append([]string{fx.req}, fx.also...) {
			if !cases[req] {
				t.Errorf("入力 %s の %q は、要求のケースでない", fx.name, req)
			}
		}
	}
}
