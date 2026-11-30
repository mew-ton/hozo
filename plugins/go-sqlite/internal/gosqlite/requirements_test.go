package gosqlite

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/go-sqlite/internal/spec/gosqlitetest"
)

// TestRequirements は、go-sqlite の要求を、仕様から作った口（gosqlitetest.RunRequirements）で走らせる: go-sqlite 自身の要求
// （plugins/go-sqlite/spec/go-sqlite.hozo の hozo.gosqlite.Requirement）と、語彙 db の、言語にも保存先にも依らない約束
// （plugins/db/spec/db.hozo の db.contracts.Storage）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	gosqlitetest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は、ケースの入力のゴールデン（golden）と golden_test.go の関数で、
// 振る舞いは、入力の behavior_test.go のテスト（behaviorTests）で確かめる。
type requirements struct{}

// ---- go-sqlite 自身の要求（hozo.gosqlite.Requirement）

func (requirements) GOSQL_REQ1(t *testing.T) {
	golden(t, "GOSQL_REQ1")
	t.Run("otherDir", otherDir)
}

func (requirements) GOSQL_REQ2(t *testing.T) {
	golden(t, "GOSQL_REQ2")
	behave(t, "columns", "TestNotNull", "TestPair", "TestLink")
}

func (requirements) GOSQL_REQ3(t *testing.T) {
	golden(t, "GOSQL_REQ3")
	behave(t, "columns", "TestCore", "TestNamed", "TestDoc", "TestLoose", "TestSparse", "TestNullWithoutNullable", "TestDateAndTime")
}

func (requirements) GOSQL_REQ4(t *testing.T) {
	golden(t, "GOSQL_REQ4")
	t.Run("incomplete", incomplete)
	behave(t, "columns", "TestUnits")
	behave(t, "partial", "TestUnits", "TestCompleted", "TestStamps")
	behave(t, "reads", "TestShaped")
	behave(t, "effects", "TestPost")
}

// GOSQL_REQ5（read の中身）と GOSQL_REQ6（効果の中身）は、SQL とメソッドの形（ゴールデン）。どの行を引くか、足すか、書き換えるか、消すかは、語彙 db の約束（Find など）。
func (requirements) GOSQL_REQ5(t *testing.T) { golden(t, "GOSQL_REQ5") }

func (requirements) GOSQL_REQ6(t *testing.T) {
	golden(t, "GOSQL_REQ6")
	behave(t, "effects", "TestCancelled")
	behave(t, "rows", "TestInsertDoesNotCheckTheCase", "TestUpdateDoesNotCheckTheCase", "TestHumanWrittenTransition")
}

func (requirements) GOSQL_REQ7(t *testing.T) { golden(t, "GOSQL_REQ7") }

func (requirements) GOSQL_REQ8(t *testing.T) {
	golden(t, "GOSQL_REQ8")
	t.Run("seamsUniform", seamsUniform)
	behave(t, "transaction", "TestReturns", "TestLeaf", "TestNested", "TestAcrossNamespaces", "TestSeparateDB", "TestPanic", "TestBeginFails",
		"TestBodyValues", "TestOtherContext", "TestMixed")
	behave(t, "partial", "TestHumanJoinsTransaction", "TestHumanBypassesConn")
}

func (requirements) GOSQL_REQ9(t *testing.T) {
	golden(t, "GOSQL_REQ9")
	behave(t, "names", "TestSecrets", "TestEntries", "TestSeams")
}

func (requirements) GOSQL_REQ10(t *testing.T) { golden(t, "GOSQL_REQ10") }

func (requirements) GOSQL_REQ11(t *testing.T) { behave(t, "columns", "TestForeignKeysOn") }
func (requirements) GOSQL_REQ12(t *testing.T) { behave(t, "transaction", "TestNestedRollback") }

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) GOSQL_REQ13(t *testing.T) { rejects(t, "gosql3", codeSQLColumn) }
func (requirements) GOSQL_REQ14(t *testing.T) { rejects(t, "gosql4", codeSQLCollision) }
func (requirements) GOSQL_REQ15(t *testing.T) { rejects(t, "gosql6", codeSQLOption) }
func (requirements) GOSQL_REQ16(t *testing.T) { rejects(t, "gosql16", codeSQLStorage) }
func (requirements) GOSQL_REQ17(t *testing.T) { rejects(t, "gosql17", codeSQLFit) }
func (requirements) GOSQL_REQ18(t *testing.T) { rejects(t, "gosql27", codeSQLLatest) }
func (requirements) GOSQL_REQ19(t *testing.T) { rejects(t, "gosql29", codeSQLTransaction) }
func (requirements) GOSQL_REQ20(t *testing.T) { rejects(t, "gosql33", codeSQLThrows) }
func (requirements) GOSQL_REQ21(t *testing.T) { rejects(t, "gosql34", codeSQLLiteral) }

// ---- 断らずに、warning で知らせる要求。入力は、warning のゴールデン（testdata/none/expected/warnings.txt）

func (requirements) GOSQL_REQ22(t *testing.T) { noTables(t) }

// ---- 語彙 db の、言語にも保存先にも依らない約束（db.contracts.Storage）

func (requirements) DB_REQ1(t *testing.T) { behave(t, "reads", "TestFind", "TestFindByTwoKeys") }
func (requirements) DB_REQ2(t *testing.T) { behave(t, "reads", "TestList") }
func (requirements) DB_REQ3(t *testing.T) { behave(t, "reads", "TestWhere") }
func (requirements) DB_REQ4(t *testing.T) { behave(t, "reads", "TestLatestList", "TestLatestFind") }
func (requirements) DB_REQ5(t *testing.T) { behave(t, "effects", "TestInsert") }
func (requirements) DB_REQ6(t *testing.T) { behave(t, "effects", "TestUpdate", "TestUpdateByTwoKeys") }
func (requirements) DB_REQ7(t *testing.T) { behave(t, "effects", "TestDelete") }
func (requirements) DB_REQ8(t *testing.T) { behave(t, "effects", "TestConflict") }

func (requirements) DB_REQ9(t *testing.T) {
	behave(t, "reads", "TestColumnAndParam")
	behave(t, "effects", "TestDeleteNullable")
}

func (requirements) DB_REQ10(t *testing.T) {
	behave(t, "transaction", "TestCommitAndRollback")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior_test.go のテスト。TestEveryBehaviorIsRequired が、入力の
// behavior_test.go のテストと、ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"columns": {"TestCore", "TestDateAndTime", "TestDoc", "TestForeignKeysOn", "TestLink", "TestLoose", "TestNamed", "TestNotNull", "TestNullWithoutNullable",
		"TestPair", "TestSparse", "TestUnits"},
	"effects": {"TestCancelled", "TestConflict", "TestDelete", "TestDeleteNullable", "TestInsert", "TestPost", "TestUpdate", "TestUpdateByTwoKeys"},
	"names":   {"TestEntries", "TestSeams", "TestSecrets"},
	"partial": {"TestCompleted", "TestHumanBypassesConn", "TestHumanJoinsTransaction", "TestStamps", "TestUnits"},
	"reads":   {"TestColumnAndParam", "TestFind", "TestFindByTwoKeys", "TestLatestFind", "TestLatestList", "TestList", "TestShaped", "TestWhere"},
	"rows":    {"TestHumanWrittenTransition", "TestInsertDoesNotCheckTheCase", "TestUpdateDoesNotCheckTheCase"},
	"transaction": {"TestAcrossNamespaces", "TestBeginFails", "TestBodyValues", "TestCommitAndRollback", "TestLeaf", "TestMixed", "TestNested",
		"TestNestedRollback", "TestOtherContext", "TestPanic", "TestReturns", "TestSeparateDB"},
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
	// ゴールデンで確かめる要求: 生成したコードの形の要求（GOSQL_REQ1〜GOSQL_REQ10）
	cases := map[string]bool{}
	for n := 1; n <= 10; n++ {
		cases[fmt.Sprintf("GOSQL_REQ%d", n)] = true
	}
	for _, fx := range goldenFixtures {
		for _, req := range append([]string{fx.req}, fx.also...) {
			if !cases[req] {
				t.Errorf("入力 %s の %q は、要求のケースでない", fx.name, req)
			}
		}
	}
}

// behave は、入力 name の出力（基底 go の出力と合わせたもの）を、本物の SQLite のドライバ（サンプル shop-server と同じもの。addDriver）を
// 足した一時のモジュールに置き、testdata/<name>/behavior_test.go のテスト tests だけを走らせる。
func behave(t *testing.T, name string, tests ...string) {
	t.Helper()
	t.Run(name, func(t *testing.T) {
		t.Parallel()
		root, res := emitFixture(t, name)
		addDriver(t, root)
		writeProject(t, root, name, res.files)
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
