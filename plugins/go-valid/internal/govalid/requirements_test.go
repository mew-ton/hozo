package govalid

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/go-valid/internal/spec/govalidtest"
)

// TestRequirements は、go-valid の要求を、仕様から作った口（govalidtest.RunRequirements）で走らせる: go-valid 自身の要求
// （plugins/go-valid/spec/go-valid.hozo の hozo.govalid.Requirement）と、語彙 valid の、言語に依らない約束（plugins/valid/spec/valid.hozo の
// valid.contracts.Constraint と valid.contracts.Check）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	govalidtest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は、ケースの入力のゴールデン（golden）と golden_test.go の関数で、
// 振る舞いは、入力の behavior_test.go のテスト（behaviorTests）で確かめる。
type requirements struct{}

// ---- go-valid 自身の要求（hozo.govalid.Requirement）

func (requirements) GOVALID_REQ1(t *testing.T) {
	t.Run("targets", targets)
	behave(t, "constraints", "TestNoValidate", "TestUnionArms")
}

func (requirements) GOVALID_REQ2(t *testing.T) {
	golden(t, "GOVALID_REQ2")
	t.Run("placement", placement)
	t.Run("none", none)
	behave(t, "constraints", "TestEntryAlias")
}

func (requirements) GOVALID_REQ3(t *testing.T) { behave(t, "constraints", "TestScalarBase") }

func (requirements) GOVALID_REQ4(t *testing.T) {
	t.Run("arrayCountAndUnionText", arrayCountAndUnionText)
	behave(t, "constraints", "TestOptional", "TestArray", "TestRecord")
}

func (requirements) GOVALID_REQ5(t *testing.T) { golden(t, "GOVALID_REQ5") }

func (requirements) GOVALID_REQ6(t *testing.T) { behave(t, "constraints", "TestModel") }

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) GOVALID_REQ7(t *testing.T)  { rejects(t, "govalid3", codeValidHome) }
func (requirements) GOVALID_REQ8(t *testing.T)  { rejects(t, "govalid4", codeValidUnion) }
func (requirements) GOVALID_REQ9(t *testing.T)  { rejects(t, "govalid5", codeValidCustom) }
func (requirements) GOVALID_REQ10(t *testing.T) { rejects(t, "govalid6", codeValidField) }
func (requirements) GOVALID_REQ11(t *testing.T) { rejects(t, "govalid7", codeValidOption) }

// ---- 語彙 valid の、言語に依らない約束（valid.contracts.Constraint）

func (requirements) VALID_REQ1(t *testing.T) {
	behave(t, "constraints", "TestScalarConstraints", "TestArrayCount")
}

// 形式は、TestScalarConstraints の format の部分が確かめる。
func (requirements) VALID_REQ2(t *testing.T) { behave(t, "constraints", "TestScalarConstraints") }

// ---- 語彙 valid の、言語に依らない約束（valid.contracts.Check）

// 確かめる型。targets は、Validate を出した型が、確かめる型の scalar と model であること。振る舞いは、制約の付いていない型を確かめないこと
// （TestNoValidate）と、確かめる union の、値が当たっているアーム（TestUnionArms）。
func (requirements) Targets(t *testing.T) {
	t.Run("targets", targets)
	behave(t, "constraints", "TestNoValidate", "TestUnionArms")
}

// 確かめる順と、違反の列: 元の scalar が先（TestScalarBase）、フィールドの順に、型の確かめが制約より先で、すべて集める（TestModel）、
// 値のない省略可能な値（TestOptional。省略可能な配列に付けた length は TestOptionalArrayCount）、配列の添字の順（TestArray）、
// インデックスの model のキーの順（TestRecord）。
func (requirements) Order(t *testing.T) {
	behave(t, "constraints", "TestScalarBase", "TestModel", "TestOptional", "TestOptionalArrayCount", "TestArray", "TestRecord")
}

// 違反の道: フィールドの名前と、. の前置（TestModel）、配列の添字（TestArray）、インデックスの model のキー（TestRecord）、
// アームの名前を入れないこと（TestUnionArms）。
func (requirements) Path(t *testing.T) {
	behave(t, "constraints", "TestModel", "TestArray", "TestRecord", "TestUnionArms")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior_test.go のテスト。TestEveryBehaviorIsRequired が、入力の
// behavior_test.go のテストと、ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"constraints": {"TestArray", "TestArrayCount", "TestEntryAlias", "TestModel", "TestNoValidate", "TestOptional", "TestOptionalArrayCount", "TestRecord", "TestScalarBase",
		"TestScalarConstraints", "TestUnionArms"},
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

// TestEveryFixtureIsRequired は、入力（goldenFixtures）の req と also が、どれも、要求のケースであること: ケースでない名前の入力は、
// どの要求からも走らない。
func TestEveryFixtureIsRequired(t *testing.T) {
	cases := map[string]bool{"GOVALID_REQ1": true, "GOVALID_REQ2": true, "GOVALID_REQ3": true, "GOVALID_REQ4": true, "GOVALID_REQ5": true, "GOVALID_REQ6": true}
	for _, fx := range goldenFixtures {
		for _, req := range append([]string{fx.req}, fx.also...) {
			if !cases[req] {
				t.Errorf("入力 %s の %q は、要求のケースでない", fx.name, req)
			}
		}
	}
}

// behave は、入力 name の出力（基底 go の出力と合わせたもの）を、一時のモジュールに置き、testdata/<name>/behavior_test.go の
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
