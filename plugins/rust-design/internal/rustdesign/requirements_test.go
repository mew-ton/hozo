package rustdesign

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/rust-design/internal/spec/rustdesigntest"
)

// TestRequirements は、rust-design 自身の要求（plugins/rust-design/spec/rust-design.hozo の hozo.rustdesign.Requirement）と、語彙 prd の約束
// （plugins/design/spec/prd.hozo の prd.contracts.RequirementTests）を、仕様から作った口
// （rustdesigntest.RunRequirements）で走らせる。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	rustdesigntest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は、入力 reqs のゴールデン（golden）と golden_test.go の関数で、
// 振る舞いは、入力の behavior.rs のテスト（behaviorTests）で確かめる。
type requirements struct{}

func (requirements) RUSTDESIGN_REQ1(t *testing.T) {
	t.Run("targets", targets)
	t.Run("nothing", func(t *testing.T) { warns(t, "rustdesign8", codeNothing) })
}

func (requirements) RUSTDESIGN_REQ2(t *testing.T) {
	golden(t)
	t.Run("none", none)
	t.Run("testMap", testMap)
}

func (requirements) RUSTDESIGN_REQ3(t *testing.T) {
	golden(t)
	t.Run("names", names)
	behave(t, "reqs", "test_all_pass", "test_inner_case_fails", "test_container_panics", "test_other_unit")
}

func (requirements) RUSTDESIGN_REQ4(t *testing.T) {
	golden(t)
	t.Run("designs", designs)
}

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) RUSTDESIGN_REQ5(t *testing.T) { rejects(t, "rustdesign5", codeOption) }
func (requirements) RUSTDESIGN_REQ6(t *testing.T) {
	t.Run("rejects", func(t *testing.T) { rejects(t, "rustdesign6", codeMethod) })
	// 語を持つ、_ で始まる名前は、断らずに通す（入力 reqs の単位 names: _Y は y、_1 は _1）
	t.Run("names", names)
}
func (requirements) RUSTDESIGN_REQ7(t *testing.T) { rejects(t, "rustdesign7", codeFlow) }

// ---- 断らずに、warning で知らせる要求。入力は、warning のゴールデン（testdata/<名前>/expected/warnings.txt）

func (requirements) RUSTDESIGN_REQ8(t *testing.T) {
	warns(t, "rustdesign8", codeNothing)
	t.Run("reqs", warnUnreferencedInReqs)
}

func (requirements) RUSTDESIGN_REQ9(t *testing.T) {
	warns(t, "rustdesign9", codeUnreferenced)
	t.Run("reqs", warnUnreferencedInReqs)
}

// ---- 語彙 prd の、言語に依らない約束（plugins/design/spec/prd.hozo の prd.contracts.RequirementTests）

func (requirements) Selection(t *testing.T) {
	t.Run("targets", targets)
	t.Run("rejects", func(t *testing.T) { rejects(t, "rustdesign5", codeOption) })
}

func (requirements) Traces(t *testing.T) { designs(t) }
func (requirements) Empty(t *testing.T)  { warns(t, "rustdesign8", codeNothing) }
func (requirements) Unreferenced(t *testing.T) {
	warns(t, "rustdesign9", codeUnreferenced)
	t.Run("reqs", warnUnreferencedInReqs)
}

// behaviorTests は、要求が走らせる、入力ごとの behavior.rs のテスト。TestEveryBehaviorIsRequired が、入力の behavior.rs のテストと、
// ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"reqs": {"test_all_pass", "test_container_panics", "test_inner_case_fails", "test_other_unit"},
}

// TestEveryBehaviorIsRequired は、入力の behavior.rs のテストが、どれも、どれかの要求から走ること（behaviorTests）: 要求に結ばないテストを
// 足せば、ここで落ちる。
func TestEveryBehaviorIsRequired(t *testing.T) {
	re := regexp.MustCompile(`(?m)^#\[test\]\nfn (\w+)\(\)`)
	for name, want := range behaviorTests {
		src, err := os.ReadFile(filepath.Join("testdata", name, "behavior.rs"))
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, m := range re.FindAllStringSubmatch(string(src), -1) {
			got = append(got, m[1])
		}
		sort.Strings(got)
		if strings.Join(got, " ") != strings.Join(want, " ") {
			t.Errorf("testdata/%s/behavior.rs のテスト = %v、要求が走らせるもの = %v", name, got, want)
		}
	}
}
