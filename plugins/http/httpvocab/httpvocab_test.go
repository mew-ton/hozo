package httpvocab

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルと requirements_test.go は、http の語彙の、使い方の決まり（plugins/http/spec/requirements.hozo の要求 hozo.http.Requirement）と、経路の読み方
// （plugins/http/spec/requirements.hozo）の統合テスト（CONTRIBUTING.md「プラグインの統合テスト」の `plugins/http/httpvocab`）。
//
// 入力は testdata/<名前>/ の .hozo。このパッケージは、.hozo を自分では解析しない: テストの補助
// （plugins/language/go/hozotest の Spec）に解析させて、hozoc が語彙のプラグインに渡すのと同じ仕様（plugins/language/spec/plugin-protocol.hozo「read」の spec）を得る（loadSpec）。
// 期待する診断は testdata/<名前>/expected/errors.txt（一行に、コード、位置、メッセージをタブで区切って。返した順）。

// loadSpec は、入力 name（testdata/<name>/ の .hozo）を、単位のないプロジェクトとして解析して、hozoc が語彙のプラグインに渡すのと同じ
// 仕様を返す（CONTRIBUTING.md「プラグインの統合テスト」）。語彙は、リポジトリの plugins/ の、語彙のプラグインのもの。
func loadSpec(t *testing.T, name string) *ir.Spec {
	t.Helper()
	spec := hozotest.Spec(t, filepath.Join("testdata", name), hozotest.Options{
		PluginDirs:   []string{filepath.Join("..", "..")},
		Vocabularies: []string{"browser", "db", "design", "fs", "http", "ui", "valid"},
	})
	if len(spec.Program.Namespaces) == 0 {
		t.Fatalf("testdata/%s の仕様に、名前空間がない", name)
	}
	return spec
}

// TestDiagnosticPositions は、診断の位置（plugins/http/spec/requirements.hozo の、例外の説明）: 説明に書いた宣言の FQN。
func TestDiagnosticPositions(t *testing.T) {
	for name, want := range map[string][]string{
		"http1": {"app.hidden", "app.also"},
		"http2": {"app.two", "app.core", "app.byId", "app.optional", "app.many", "app.either", "app.byIndex"},
		"http3": {"app.In"},
		// 全体の形で受け取る model のフィールドの型は、その model の位置
		"http4":  {"app.HeaderIn", "app.QueryIn", "app.PathIn", "app.Meta", "app.Paging"},
		"http5":  {"app.putShape", "app.putAlbum", "app.putDrawing", "app.getDrawing", "app.getShapes", "app.getSame", "app.getEmpty", "app.getSub", "app.getIndexed", "app.clash", "app.refused", "app.getTwice", "app.getSameTag"},
		"http6":  {"app.fetch", "app.both", "app.whole", "app.remove"},
		"http7":  {"app.relative", "app.empty", "app.absolute", "app.partial", "app.badName", "app.unclosed", "app.brace", "app.noName"},
		"http8":  {"app.second", "app.third", "app.byKey", "app.again"},
		"http9":  {"app.In", "app.More"},
		"http10": {"app.Twice", "app.Mixed"},
		// 全体の形のフィールドは入力の model、その中のフィールドは、全体の形で受け取る model の位置
		"http11": {"app.In", "app.Paging", "app.ById"},
		"http12": {"app.In"},
		"http13": {"app.In"},
		"http14": {"app.In"},
		"http15": {"app.In"},
		"http16": {"app.putItem"},
		"http17": {"app.Taken"},
		"http18": {"app.Broken", "app.Early"},
		"http19": {"app.Unknown", "app.Open", "app.Close"},
		"http27": {"app.noInput", "app.missing", "app.noField", "app.extra", "app.renamed", "app.twice"},
	} {
		got := map[string]bool{}
		for _, d := range Check(&loadSpec(t, name).Program) {
			got[ir.Val(d.At)] = true
		}
		if len(got) != len(want) {
			t.Errorf("%s: 位置 = %v, want %v", name, got, want)
		}
		for _, w := range want {
			if !got[w] {
				t.Errorf("%s: 位置 %q の診断がない（%v）", name, w, got)
			}
		}
	}
}

// TestRoutesByNamespace は「対象」: 経路は、名前空間ごとに読み、HTTP_REQ14（同じメソッドとパス）は、一つの名前空間の中でだけ比べる。
// target で絞れば、絞った op だけが、経路になる（トランスパイラが、自分の出力の op だけを読むときの形）。
func TestRoutesByNamespace(t *testing.T) {
	spec := loadSpec(t, "namespaces")
	if diags := Check(&spec.Program); len(diags) != 0 {
		t.Fatalf("別の名前空間の、同じ経路が、診断になった: %+v", diags)
	}
	r := NewReader(&spec.Program)
	a, b := r.Routes("a", nil), r.Routes("b", nil)
	if len(a) != 2 || len(b) != 1 || a[0].Method != "GET" || a[0].Path != "/items" || b[0].Path != "/items" {
		t.Fatalf("経路 a = %+v, b = %+v", a, b)
	}
	if a[1].Model == nil || len(a[1].Inputs) != 1 || a[1].Inputs[0].Location() != "body.name" || !a[1].Inputs[0].Required || !a[1].HasBody() {
		t.Errorf("入力の読み方 = %+v", a[1].Inputs)
	}
	only := NewReader(&spec.Program).Routes("a", func(op *ir.Op) bool { return op.Name == "a.put" })
	if len(only) != 1 || only[0].Op.Name != "a.put" {
		t.Errorf("絞った経路 = %+v", only)
	}
	if got := NewReader(&spec.Program).Routes("nowhere", nil); got != nil {
		t.Errorf("ない名前空間の経路 = %+v", got)
	}
}

// TestWireUnions は「通信の形」の「union」: 通信に出せる union の、アームの見分け方（リテラルの型のアームは、そのリテラルの JSON。
// 印を持つ union の model のアームは、印の値。印を持たない union の model のアームは、決め手）と、通信に出る、リテラルの型の
// フィールドを持つ model（LiteralModels。最初に現れた順）。期待は、文書から、手で書いた。入力は http5（通信に出せる union も持つ）。
func TestWireUnions(t *testing.T) {
	r := NewReader(&loadSpec(t, "http5").Program)
	r.Routes("app", nil)
	got := map[string]string{}
	for _, u := range r.Unions() {
		var arms []string
		for _, a := range u.Arms {
			switch {
			case a.Literal != nil:
				arms = append(arms, a.Name+" lit="+LiteralJSON(a.Literal))
			case a.TagValue != nil:
				arms = append(arms, a.Name+" "+u.Tag+"="+LiteralJSON(a.TagValue))
			default:
				arms = append(arms, a.Name+" keys="+strings.Join(a.Keys, ","))
			}
		}
		got[u.Decl.Name] = strings.Join(arms, " | ")
	}
	want := map[string]string{
		"app.Fine":   "Card keys=n | Text keys=text",
		"app.Level":  `Low lit="low" | High lit="high" | Zero lit=0 | Yes lit=true | Big lit=9007199254740992 | Bigger lit=9007199254740993`,
		"app.Tagged": `A kind="a" | B kind="b"`,
		"app.Mixed":  `Card keys=n | None lit="none"`,
	}
	if len(got) != len(want) {
		t.Errorf("通信に出せる union = %v, want %v", got, want)
	}
	for name, w := range want {
		if got[name] != w {
			t.Errorf("union %s のアーム = %s, want %s", name, got[name], w)
		}
	}
	var models []string
	for _, m := range r.LiteralModels() {
		models = append(models, m.Name)
	}
	if w := "app.SameTag.A,app.SameTag.B,app.Tagged.A,app.Tagged.B"; strings.Join(models, ",") != w {
		t.Errorf("リテラルの型のフィールドを持つ model = %v, want %s", models, w)
	}
}
