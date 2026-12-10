package rustvalid

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/rust-valid/internal/spec/rustvalidtest"
)

// TestRequirements は、rust-valid の要求を、仕様から作った口（rustvalidtest.RunRequirements）で走らせる: rust-valid 自身の要求
// （plugins/rust-valid/spec/rust-valid.hozo の hozo.rustvalid.Requirement）と、語彙 valid の、言語に依らない約束（plugins/valid/spec/valid.hozo の
// valid.contracts.Constraint と valid.contracts.Check）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	rustvalidtest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は、ケースの入力のゴールデン（golden）と golden_test.go の関数で、
// 振る舞いは、入力の behavior.rs のテスト（behaviorTests）で確かめる。
type requirements struct{}

// ---- rust-valid 自身の要求（hozo.rustvalid.Requirement）

func (requirements) RUSTVALID_REQ1(t *testing.T) {
	t.Run("targets", targets)
	behave(t, "constraints", "test_unchecked_types", "test_union_arms")
}

func (requirements) RUSTVALID_REQ2(t *testing.T) {
	golden(t, "RUSTVALID_REQ2")
	t.Run("none", none)
}

func (requirements) RUSTVALID_REQ3(t *testing.T) {
	golden(t, "RUSTVALID_REQ3")
	behave(t, "constraints", "test_scalar_base")
}

func (requirements) RUSTVALID_REQ4(t *testing.T) {
	golden(t, "RUSTVALID_REQ4")
	behave(t, "constraints", "test_model", "test_optional", "test_array", "test_record", "test_union_arms")
}

func (requirements) RUSTVALID_REQ5(t *testing.T) {
	golden(t, "RUSTVALID_REQ5")
	t.Run("rustRegex", rustRegexForms)
	t.Run("dialect", patternDialect)
	behave(t, "constraints", "test_scalar_constraints", "test_array_count")
}

// 違反の形。hozo-runtime の関数そのものは、クレートの単体テスト（plugins/rust/runtime/src/valid.rs。`make test` が走らせる）が確かめる。
func (requirements) RUSTVALID_REQ6(t *testing.T) { behave(t, "constraints", "test_error") }

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) RUSTVALID_REQ7(t *testing.T)  { rejects(t, "rustvalid7", codeValidHome) }
func (requirements) RUSTVALID_REQ8(t *testing.T)  { rejects(t, "rustvalid8", codeValidUnion) }
func (requirements) RUSTVALID_REQ9(t *testing.T)  { rejects(t, "rustvalid9", codeValidCustom) }
func (requirements) RUSTVALID_REQ10(t *testing.T) { rejects(t, "rustvalid10", codeValidOption) }

// ---- 語彙 valid の、言語に依らない約束（valid.contracts.Constraint）

func (requirements) VALID_REQ1(t *testing.T) {
	behave(t, "constraints", "test_scalar_constraints", "test_array_count")
}

// 形式は、test_scalar_constraints の format の部分と、hozo-runtime の単体テスト（plugins/rust/runtime/src/valid.rs の formats）が確かめる。
func (requirements) VALID_REQ2(t *testing.T) { behave(t, "constraints", "test_scalar_constraints") }

// ---- 語彙 valid の、言語に依らない約束（valid.contracts.Check）

// 確かめる型。targets は、制約を確かめるメソッドを出した型が、確かめる型の scalar、model、union であること（ほかの型のメソッドは Ok(())）。
// 振る舞いは、確かめる型でない型を確かめないこと（test_unchecked_types）と、確かめる union の、値が当たっているアーム（test_union_arms）。
func (requirements) Targets(t *testing.T) {
	t.Run("targets", targets)
	behave(t, "constraints", "test_unchecked_types", "test_union_arms")
}

// 確かめる順と、違反の列: 元の scalar が先（test_scalar_base）、フィールドの順に、型の確かめが制約より先で、すべて集める（test_model）、
// 値のない省略可能な値（test_optional。省略可能な配列に付けた length は test_optional_array_count）、配列の添字の順（test_array）、
// インデックスの model のキーの順（test_record）。
func (requirements) Order(t *testing.T) {
	behave(t, "constraints", "test_scalar_base", "test_model", "test_optional", "test_optional_array_count", "test_array", "test_record")
}

// 違反の道: フィールドの名前と、. の前置（test_model）、配列の添字（test_array）、インデックスの model のキー（test_record）、
// アームの名前を入れないこと（test_union_arms）。
func (requirements) Path(t *testing.T) {
	behave(t, "constraints", "test_model", "test_array", "test_record", "test_union_arms")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior.rs のテスト。TestEveryBehaviorIsRequired が、入力の behavior.rs のテストと、
// ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"constraints": {"test_array", "test_array_count", "test_error", "test_model", "test_optional", "test_optional_array_count", "test_record",
		"test_scalar_base", "test_scalar_constraints", "test_unchecked_types", "test_union_arms"},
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

// TestEveryFixtureIsRequired は、入力（goldenFixtures）の req と also が、どれも、要求のケースであること: ケースでない名前の入力は、
// どの要求からも走らない。
func TestEveryFixtureIsRequired(t *testing.T) {
	cases := map[string]bool{"RUSTVALID_REQ2": true, "RUSTVALID_REQ3": true, "RUSTVALID_REQ4": true, "RUSTVALID_REQ5": true}
	for _, fx := range goldenFixtures {
		for _, req := range append([]string{fx.req}, fx.also...) {
			if !cases[req] {
				t.Errorf("入力 %s の %q は、要求のケースでない", fx.name, req)
			}
		}
	}
}
