package clivocab

import (
	"path/filepath"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルと requirements_test.go は、cli の語彙の、使い方の決まり（plugins/cli/spec/requirements.hozo の要求 hozo.cli.Requirement）の
// 統合テスト（CONTRIBUTING.md「プラグインの統合テスト」の `plugins/cli/clivocab`）。
//
// 入力は testdata/<名前>/ の .hozo。このパッケージは、.hozo を自分では解析しない: 本体の、テストの補助
// （plugins/language/go/hozotest の Spec）に解析させて、hozoc が語彙のプラグインに渡すのと同じ仕様（plugins/language/spec/plugin-protocol.hozo「read」の spec）を得る（loadSpec）。
// 期待する診断は testdata/<名前>/expected/errors.txt（一行に、コード、位置、メッセージをタブで区切って。返した順）。

// loadSpec は、入力 name（testdata/<name>/ の .hozo）を、単位のないプロジェクトとして解析して、hozoc が語彙のプラグインに渡すのと同じ
// 仕様を返す（CONTRIBUTING.md「プラグインの統合テスト」）。語彙は、リポジトリの plugins/ の、語彙のプラグインのもの。
func loadSpec(t *testing.T, name string) *ir.Spec {
	t.Helper()
	spec := hozotest.Spec(t, filepath.Join("testdata", name), hozotest.Options{
		PluginDirs:   []string{filepath.Join("..", "..")},
		Vocabularies: []string{"cli", "valid"},
	})
	if len(spec.Program.Namespaces) == 0 {
		t.Fatalf("testdata/%s の仕様に、名前空間がない", name)
	}
	return spec
}

// TestClean: 語彙 cli の正しい使い方は、診断にならない。
func TestClean(t *testing.T) {
	if diags := Check(&loadSpec(t, "clean").Program); len(diags) != 0 {
		t.Errorf("診断 = %+v, want なし", diags)
	}
}

// TestSharedModel: 入力の model の診断は、その model を使うコマンドの op が、いくつあっても、一度だけ（plugins/cli/spec/requirements.hozo の
// 分類 hozo.cli.Requirement の説明）。別の名前空間の、同じ名前のコマンドは、重なりではない（Requirement.CLI_REQ5）。
func TestSharedModel(t *testing.T) {
	diags := Check(&loadSpec(t, "shared").Program)
	if len(diags) != 1 || diags[0].Code != CodeSource || ir.Val(diags[0].At) != "types.In" {
		t.Errorf("診断 = %+v, want types.In の %s を一つだけ", diags, CodeSource)
	}
}
