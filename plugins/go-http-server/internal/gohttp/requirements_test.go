package gohttp

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/go-http-server/internal/spec/gohttptest"
)

// TestRequirements は、go-http-server の要求を、仕様から作った口（gohttptest.RunRequirements）で走らせる: go-http-server 自身の要求
// （plugins/go-http-server/spec/go-http-server.hozo の hozo.gohttp.Requirement）と、語彙 http の、言語に依らない約束（plugins/http/spec/http.hozo の
// http.contracts.Wire）の、ケースごとに一つ。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	gohttptest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。生成したコードの形は golden_test.go と testfile_test.go の関数で、振る舞いは、入力の
// behavior_test.go のテスト（behaviorTests）で確かめる。
type requirements struct{}

// ---- go-http-server 自身の要求（hozo.gohttp.Requirement）

func (requirements) GOHTTP_REQ1(t *testing.T) {
	t.Run("optionValidate", optionValidate)
}

func (requirements) GOHTTP_REQ2(t *testing.T) {
	t.Run("goldens", goldens)
	t.Run("placement", placement)
	t.Run("helpers", helpers)
	t.Run("uniform", uniform)
	t.Run("thrown", thrown)
	t.Run("handlerLines", handlerLines)
	t.Run("noRoutes", noRoutes)
	t.Run("unitTargets", unitTargets)
}

func (requirements) GOHTTP_REQ3(t *testing.T) {
	behave(t, "routes", "TestValidate")
}

func (requirements) GOHTTP_REQ4(t *testing.T) {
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
	behave(t, "literals", "TestRunHTTP")
	behave(t, "unions", "TestRunHTTP")
}

func (requirements) GOHTTP_REQ5(t *testing.T) { behave(t, "limits", "TestBodyLimit") }
func (requirements) GOHTTP_REQ6(t *testing.T) { behave(t, "routes", "TestNullIsAbsent") }
func (requirements) GOHTTP_REQ7(t *testing.T) { behave(t, "routes", "TestFiniteFloat") }
func (requirements) GOHTTP_REQ8(t *testing.T) { behave(t, "routes", "TestInternalErrorHook") }
func (requirements) GOHTTP_REQ9(t *testing.T) { behave(t, "scalars", "TestScalarJSON") }

// ---- 仕様を断る要求。入力は、診断のゴールデン（testdata/<名前>/expected/errors.txt）

func (requirements) GOHTTP_REQ10(t *testing.T) { rejects(t, "gohttp9", codeHTTPOption) }
func (requirements) GOHTTP_REQ11(t *testing.T) { rejects(t, "gohttp10", codeHTTPName) }

func (requirements) GOHTTP_REQ12(t *testing.T) {
	rejects(t, "gohttp11", codeHTTPValidate)
	t.Run("validateHome", validateHome)
}

func (requirements) GOHTTP_REQ13(t *testing.T) { rejects(t, "gohttp16", codeHTTPResult) }
func (requirements) GOHTTP_REQ14(t *testing.T) { rejects(t, "gohttp20", codeHTTPTestName) }

func (requirements) GOHTTP_REQ15(t *testing.T) {
	rejects(t, "gohttp21", codeHTTPTestDir)
	t.Run("httpCaseDir", httpCaseDir)
}

// ---- 断らずに、warning で知らせる要求

func (requirements) GOHTTP_REQ16(t *testing.T) { noRoutes(t) }
func (requirements) GOHTTP_REQ17(t *testing.T) { blockedComposition(t) }

// ---- 語彙 http の、言語に依らない約束（http.contracts.Wire）

func (requirements) HTTP_REQ1(t *testing.T) {
	behave(t, "routes", "TestNoInput", "TestRouting", "TestHeadersAndBodies", "TestDuplicateKeys", "TestQuery", "TestWholeForms")
}

// HTTP_REQ2（値の JSON）は、値の JSON が、HTTP の本文と結果でも、言語の基底への約束の形（language.contracts.Base.JSON。満たすのは基底 go）で
// あることと、HTTP が足す分: 読めない値は body: invalid JSON、op の結果そのものが空の配列なら []。
func (requirements) HTTP_REQ2(t *testing.T) {
	behave(t, "literals", "TestRoundTrip", "TestItems", "TestUnreadable")
	behave(t, "unknown", "TestUnknownJSON")
	behave(t, "routes", "TestResults")
}

// HTTP_REQ3（union）は、union が、HTTP の本文と結果でも、同じ約束の形（Base.UnionJSON）であることと、HTTP が足す分: アームを決められない本文は
// body: invalid JSON。
func (requirements) HTTP_REQ3(t *testing.T) {
	behave(t, "unions", "TestArms", "TestInside", "TestUnreadable")
}

func (requirements) HTTP_REQ4(t *testing.T) {
	behave(t, "routes", "TestResults")
	behave(t, "unions", "TestResults")
	behave(t, "literals", "TestResults")
}

func (requirements) HTTP_REQ5(t *testing.T) {
	behave(t, "routes", "TestErrors", "TestNoStatus")
}

func (requirements) HTTP_REQ6(t *testing.T) {
	behave(t, "routes", "TestUnreadableRequests", "TestBadRequestShape")
	behave(t, "unions", "TestUnreadable")
	behave(t, "literals", "TestUnreadable")
}

// behaviorTests は、要求が走らせる、入力ごとの behavior_test.go のテスト。TestEveryBehaviorIsRequired が、入力の
// behavior_test.go のテストと、ちょうど同じであることを確かめる。
var behaviorTests = map[string][]string{
	"limits":   {"TestBodyLimit"},
	"literals": {"TestItems", "TestResults", "TestRoundTrip", "TestRunHTTP", "TestUnreadable"},
	"routes": {"TestBadRequestShape", "TestDuplicateKeys", "TestErrors", "TestFiniteFloat", "TestHeadersAndBodies", "TestInternalErrorHook", "TestNoInput", "TestNoStatus",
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
