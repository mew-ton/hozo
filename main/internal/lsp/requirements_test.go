package lsp

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"testing"

	"github.com/mew-ton/hozo/main/internal/gen/hozo/lsp/server/servertest"
)

// TestRequirements は、言語サーバー自身の要求（main/spec/lsp.hozo の hozo.lsp.server.Requirement）を、仕様から作った口
// （servertest.RunRequirements）で走らせる。要求を足せば、requirements のメソッドを書くまで、ここがコンパイルできない。
func TestRequirements(t *testing.T) {
	servertest.RunRequirements(t, requirements{})
}

// requirements は、要求ごとの、テストの入れ物。このパッケージのテスト（test<名前>）を、それが確かめる要求の下で走らせる
// （requirementTests）。定義へジャンプと、ホバーを、一つの筋書きで確かめるテストは、両方の要求の下で走る。
type requirements struct{}

func (requirements) Transport(t *testing.T)         { run(t, "Transport") }
func (requirements) Lifecycle(t *testing.T)         { run(t, "Lifecycle") }
func (requirements) Project(t *testing.T)           { run(t, "Project") }
func (requirements) Diagnostics(t *testing.T)       { run(t, "Diagnostics") }
func (requirements) PluginDiagnostics(t *testing.T) { run(t, "PluginDiagnostics") }
func (requirements) Permission(t *testing.T)        { run(t, "Permission") }
func (requirements) Definition(t *testing.T)        { run(t, "Definition") }
func (requirements) Hover(t *testing.T)             { run(t, "Hover") }
func (requirements) DocumentSymbols(t *testing.T)   { run(t, "DocumentSymbols") }

// named は、名前の付いたテスト一つ。
type named struct {
	name string
	test func(*testing.T)
}

// both は、定義へジャンプと、ホバーを、一つの筋書きで確かめるテスト（Definition と Hover の、両方の下で走る）。
var both = []named{
	{"testStateClassification", testStateClassification},
	{"testReservedWordFields", testReservedWordFields},
	{"testExtendsReadsAsThrow", testExtendsReadsAsThrow},
	{"testRowTransitionAndAbsentCase", testRowTransitionAndAbsentCase},
	{"testCarryingDecorators", testCarryingDecorators},
	{"testValAndCaseTargets", testValAndCaseTargets},
	{"testEffectThrows", testEffectThrows},
	{"testDecoratorBody", testDecoratorBody},
	{"testDeclarationTargets", testDeclarationTargets},
	{"testDocDecoratorTag", testDocDecoratorTag},
	{"testTryHover", testTryHover},
}

// requirementTests は、要求（hozo.lsp.server.Requirement のケース）ごとの、それを確かめるテスト。
// TestEveryTestIsRequired が、このパッケージの test<名前> が、どれも、ここにあることを確かめる。
var requirementTests = map[string][]named{
	// 位置のエンコーディング（コードポイントと、utf-16 / utf-8 の桁）と、URI。JSON-RPC の読み書きは、main/internal/lsp/jsonrpc のテスト
	"Transport": {
		{"testPositionEncoding", testPositionEncoding},
		{"testEncodingConversion", testEncodingConversion},
		{"testURI", testURI},
	},
	// 台本どおりのセッション（initialize から exit まで）と、initialize の前の要求
	"Lifecycle": {
		{"testSession", testSession},
		{"testLifecycleErrors", testLifecycleErrors},
	},
	// hozo.toml のないワークスペース（LSP_REQ1）と、didChange をまとめること。解析し直しと、診断の出し直しは、台本どおりのセッション
	"Project": {
		{"testNoConfig", testNoConfig},
		{"testDebounce", testDebounce},
		{"testSession", testSession},
	},
	// hozoc build --no-emit と同じ診断、位置のない診断、ほかの規則と同じ道で出る診断
	"Diagnostics": {
		{"testCheckAgreement", testCheckAgreement},
		{"testConfigDiagnostic", testConfigDiagnostic},
		{"testFiniteTypeDiagnostic", testFiniteTypeDiagnostic},
		{"testUnionArmDiagnostic", testUnionArmDiagnostic},
	},
	"PluginDiagnostics": {
		{"testPluginDiagnosticsOnOpen", testPluginDiagnosticsOnOpen},
		{"testPluginDiagnosticsOnSave", testPluginDiagnosticsOnSave},
		{"testNoPluginCheckDiagnostics", testNoPluginCheckDiagnostics},
		{"testPluginCheckDoesNotBlock", testPluginCheckDoesNotBlock},
		{"testStalePluginDiagnosticsDropped", testStalePluginDiagnosticsDropped},
		{"testPluginDiagnosticsFollowContent", testPluginDiagnosticsFollowContent},
		{"testPluginCheckSkippedOnErrors", testPluginCheckSkippedOnErrors},
		{"testPluginCheckOnWatchedFiles", testPluginCheckOnWatchedFiles},
		{"testPluginCheckCrash", testPluginCheckCrash},
		{"testPluginCheckStopsStuckPlugin", testPluginCheckStopsStuckPlugin},
		{"testPluginCheckExit", testPluginCheckExit},
		{"testVocabularyPluginChecks", testVocabularyPluginChecks},
	},
	"Permission": {
		{"testPluginChecksNeedPermission", testPluginChecksNeedPermission},
		{"testPluginChecksRevoked", testPluginChecksRevoked},
		{"testPluginChecksRevokedWhileRunning", testPluginChecksRevokedWhileRunning},
		{"testPluginChecksGranted", testPluginChecksGranted},
	},
	"Definition": both,
	"Hover": append(append([]named{}, both...),
		named{"testIndexModel", testIndexModel},
		named{"testCoreMarkHover", testCoreMarkHover},
		named{"testLiteralTypeHover", testLiteralTypeHover},
	),
	// 台本どおりのセッションの documentSymbol と、宣言の種類ごとのシンボル
	"DocumentSymbols": {
		{"testSession", testSession},
		{"testStateClassification", testStateClassification},
		{"testIndexModel", testIndexModel},
		{"testRowTransitionAndAbsentCase", testRowTransitionAndAbsentCase},
		{"testCarryingDecorators", testCarryingDecorators},
		{"testEffectThrows", testEffectThrows},
	},
}

// run は、要求 requirement のテストを、順に走らせる。
func run(t *testing.T, requirement string) {
	tests := requirementTests[requirement]
	if len(tests) == 0 {
		t.Fatalf("要求 %s を確かめるテストが、一つもない", requirement)
	}
	for _, n := range tests {
		t.Run(n.name, n.test)
	}
}

// TestEveryTestIsRequired は、このパッケージのテスト（*_test.go の `func test<名前>(t *testing.T)`）が、どれも、どれかの要求の下で
// 走ること: 要求に結んでいないテストを足せば、ここが落ちる。
func TestEveryTestIsRequired(t *testing.T) {
	bound := map[string]bool{}
	for _, tests := range requirementTests {
		for _, n := range tests {
			bound[n.name] = true
		}
	}
	files, err := filepath.Glob("*_test.go")
	if err != nil {
		t.Fatal(err)
	}
	decl := regexp.MustCompile(`(?m)^func (test[A-Z]\w*)\(t \*testing\.T\) \{`)
	var missing []string
	declared := map[string]bool{}
	for _, f := range files {
		src, err := os.ReadFile(f)
		if err != nil {
			t.Fatal(err)
		}
		for _, m := range decl.FindAllSubmatch(src, -1) {
			name := string(m[1])
			declared[name] = true
			if !bound[name] {
				missing = append(missing, name)
			}
		}
	}
	sort.Strings(missing)
	if len(missing) > 0 {
		t.Errorf("要求に結んでいないテスト: %v（requirementTests に足す）", missing)
	}
	for name := range bound {
		if !declared[name] {
			t.Errorf("requirementTests の %s が、このパッケージのテストにない", name)
		}
	}
}
