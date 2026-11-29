package gohttp

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/go-http/internal/spec/gohttptest"
)

// TestRequirements は、go-http の要求を、仕様から作った口（gohttptest.RunRequirements）で走らせる: go-http 自身の要求
// （plugins/go-http/spec/go-http.hozo の hozo.gohttp.Requirement）と、語彙 http の、言語に依らない約束（plugins/http/spec/http.hozo の
// http.contracts.Wire）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	gohttptest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は golden_test.go と testfile_test.go の関数で、振る舞いは、入力の
// behavior_test.go のテスト（behaviorTests）で確かめる。
type requirements struct{}

// ---- go-http 自身の要求（hozo.gohttp.Requirement）

func (requirements) Options(t *testing.T) {
	t.Run("optionValidate", optionValidate)
}

func (requirements) Output(t *testing.T) {
	t.Run("goldens", goldens)
	t.Run("placement", placement)
	t.Run("helpers", helpers)
	t.Run("uniform", uniform)
	t.Run("thrown", thrown)
	t.Run("handlerLines", handlerLines)
	t.Run("noRoutes", noRoutes)
	t.Run("unitTargets", unitTargets)
}

func (requirements) Validation(t *testing.T) {
	t.Run("validateHome", validateHome)
	behave(t, "routes", "TestValidate")
}

func (requirements) IntegrationPort(t *testing.T) {
	t.Run("httpCaseResults", httpCaseResults)
	t.Run("httpCaseLines", httpCaseLines)
	t.Run("httpCaseHelpers", httpCaseHelpers)
	t.Run("httpCasesWithoutBaseTests", httpCasesWithoutBaseTests)
	t.Run("httpCasesWithoutFakes", httpCasesWithoutFakes)
	t.Run("httpCases", httpCases)
	t.Run("httpMadeCases", httpMadeCases)
	t.Run("blockedComposition", blockedComposition)
	t.Run("httpMismatch", httpMismatch)
	t.Run("incompleteHTTPCasesDoNotCompile", incompleteHTTPCasesDoNotCompile)
	t.Run("httpCaseDir", httpCaseDir)
	behave(t, "literals", "TestRunHTTP")
	behave(t, "unions", "TestRunHTTP")
}

func (requirements) BodyLimit(t *testing.T)         { behave(t, "limits", "TestBodyLimit") }
func (requirements) NullIsAbsent(t *testing.T)      { behave(t, "routes", "TestNullIsAbsent") }
func (requirements) FiniteFloat(t *testing.T)       { behave(t, "routes", "TestFiniteFloat") }
func (requirements) InternalErrorHook(t *testing.T) { behave(t, "routes", "TestInternalErrorHook") }
func (requirements) ScalarJSON(t *testing.T)        { behave(t, "scalars", "TestScalarJSON") }

// ---- 語彙 http の、言語に依らない約束（http.contracts.Wire）

func (requirements) Request(t *testing.T) {
	behave(t, "routes", "TestNoInput", "TestRouting", "TestHeadersAndBodies", "TestQuery", "TestWholeForms")
}

// ValueJSON は、値の JSON に、HTTP が足す分: 読めない値は body: invalid JSON、op の結果そのものが空の配列なら []。
func (requirements) ValueJSON(t *testing.T) {
	behave(t, "literals", "TestUnreadable")
	behave(t, "routes", "TestResults")
}

// Union は、union に、HTTP が足す分: アームを決められない本文は body: invalid JSON。
func (requirements) Union(t *testing.T) {
	behave(t, "unions", "TestUnreadable")
}

// ---- 言語の基底への約束（language.contracts.Base）。今、Go で満たしているのは go-http（基底 go に移すまでの間の形: 決定 D828）

func (requirements) JSON(t *testing.T) {
	behave(t, "literals", "TestRoundTrip", "TestItems")
	behave(t, "unknown", "TestUnknownJSON")
}

func (requirements) UnionJSON(t *testing.T) {
	behave(t, "unions", "TestArms", "TestInside")
}

func (requirements) Success(t *testing.T) {
	behave(t, "routes", "TestResults")
	behave(t, "unions", "TestResults")
	behave(t, "literals", "TestResults")
}

func (requirements) Failure(t *testing.T) {
	behave(t, "routes", "TestErrors", "TestNoStatus")
}

func (requirements) BeforeOp(t *testing.T) {
	behave(t, "routes", "TestUnreadableRequests", "TestBadRequestShape")
	behave(t, "unions", "TestUnreadable")
	behave(t, "literals", "TestUnreadable")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior_test.go のテスト。TestEveryBehaviorIsRequired が、入力の
// behavior_test.go のテストと、ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"limits":   {"TestBodyLimit"},
	"literals": {"TestItems", "TestResults", "TestRoundTrip", "TestRunHTTP", "TestUnreadable"},
	"routes": {"TestBadRequestShape", "TestErrors", "TestFiniteFloat", "TestHeadersAndBodies", "TestInternalErrorHook", "TestNoInput", "TestNoStatus",
		"TestNullIsAbsent", "TestQuery", "TestResults", "TestRouting", "TestUnreadableRequests", "TestValidate", "TestWholeForms"},
	"scalars": {"TestScalarJSON"},
	"unknown": {"TestUnknownJSON"},
	"unions":  {"TestArms", "TestInside", "TestResults", "TestRunHTTP", "TestUnreadable"},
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
