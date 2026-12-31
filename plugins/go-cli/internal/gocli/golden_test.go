package gocli

import (
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる plugins/go-cli/spec/go-cli.hozo の見出し。
// behavior は、生成したコードを動かすテスト testdata/<名前>/behavior_test.go を持つもの。
var goldenFixtures = []struct {
	name     string
	covers   string
	behavior bool
}{
	{name: "commands", covers: "hozo.gocli.Requirement.GOCLI_REQ1、Requirement.GOCLI_REQ2、Requirement.GOCLI_REQ3、Requirement.GOCLI_REQ4、Requirement.GOCLI_REQ5 と、cli.contracts.Run の各行", behavior: true},
	{name: "shapes", covers: "hozo.gocli.Requirement.GOCLI_REQ3: フィールドの型と、例外が引数を持つかどうかによらず、同じ形（CONTRIBUTING.md「プラグインの統合テスト」の「型に依らない形の確かめ」）", behavior: true},
	{name: "locals", covers: "名前空間のパッケージの名前が、生成したコードの局所の名前や、標準ライブラリのパッケージの名前と当たるとき（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「パッケージと import パス」の import の名前）", behavior: true},
}

// TestGolden は、入力ごとに、出力がゴールデン testdata/<名前>/expected/ とバイト単位で同じこと、go/format を通した形で
// あること、同じ View から同じバイト列を返すこと、依存するトランスパイラ（基底 go と go-valid）の出力と合わせてコンパイルできる
// （一時のモジュールで go vet を通る）ことを確かめる。
func TestGolden(t *testing.T) {
	for _, fx := range goldenFixtures {
		t.Run(fx.name, func(t *testing.T) {
			t.Parallel()
			views := loadViews(t, fx.name)
			root, files := emitFixture(t, fx.name)
			checkFormatted(t, files)
			compareTree(t, fx.name, files)
			// 決定性: もう一度、別のルート（同じモジュールのパス）で出力しても、同じバイト列
			again, _, _ := emitViews(t, newRoot(t), views)
			if len(again) != len(files) {
				t.Errorf("二度目の出力のファイルの数が違う: %d と %d", len(files), len(again))
			}
			for p, content := range files {
				if again[p] != content {
					t.Errorf("%s が、二度目の出力で変わった", p)
				}
			}
			vet(t, root, views, files)
		})
	}
}

// outputPlacement は hozo.gocli.Requirement.GOCLI_REQ1 の公開の名前: 公開の名前は Main、Presenter、Failure、JSONPresenter。
// 非公開の名前は、パッケージ名になりうる形（小文字と数字だけ）にしない（名前空間のパッケージの import の名前と当たらないように）。
func outputPlacement(t *testing.T) {
	_, files := emitFixture(t, "commands")
	public := map[string]bool{"Main": true, "Presenter": true, "Failure": true, "JSONPresenter": true}
	lower := regexp.MustCompile(`^[a-z0-9]+$`)
	for p, content := range files {
		for _, line := range strings.Split(content, "\n") {
			var name string
			switch {
			case strings.HasPrefix(line, "func ") && !strings.HasPrefix(line, "func ("):
				name = strings.TrimPrefix(line, "func ")
			case strings.HasPrefix(line, "type "):
				name = strings.TrimPrefix(line, "type ")
			case strings.HasPrefix(line, "var "), strings.HasPrefix(line, "const "):
				t.Errorf("%s: パッケージの変数か定数を持つ: %s", p, line)
				continue
			default:
				continue
			}
			name = name[:strings.IndexAny(name, "([ ")]
			switch {
			case name[0] >= 'A' && name[0] <= 'Z':
				if !public[name] {
					t.Errorf("%s: 文書にない公開の名前 %s", p, name)
				}
			case lower.MatchString(name):
				t.Errorf("%s: 非公開の名前 %s が、パッケージ名になりうる形（小文字と数字だけ）", p, name)
			}
		}
	}
}

// functionHelpers: 入力の Validate は、補助を通して呼ぶ。基底は、初めの値を入れる関数を出さない（New<Model> を呼ばない）。
func functionHelpers(t *testing.T) {
	newModel := regexp.MustCompile(`\.New[A-Z]\w*\(\)`)
	for _, name := range []string{"commands", "shapes", "locals"} {
		_, files := emitFixture(t, name)
		for p, content := range files {
			if strings.Contains(content, "in.Validate()") {
				t.Errorf("%s: 入力の Validate を、補助を通さずに呼んでいる", p)
			}
			if newModel.MatchString(content) {
				t.Errorf("%s: 初めの値を入れる関数（New<Model>）を呼んでいる", p)
			}
		}
	}
}

// functionSameShape は、型に依らない形の確かめ（CONTRIBUTING.md「プラグインの統合テスト」、plugins/language/spec/plugin-requirements.hozo「出力を推論しない」）: 入力 shapes の
// 二つの名前空間は、宣言の名前と cli のデコレータが同じで、型だけが違う（核の型と scalar、省略可能とそうでないもの、文字列と真偽値、
// 一つの値と array、引数を持つ例外と持たない例外、戻り値と省略可能な戻り値、制約を持つ入力と持たない入力）。出る cli.go は、
// 名前空間の名前のほかは、同じテキスト。違いが実行時に出ることは、testdata/shapes/behavior_test.go が確かめる。
func functionSameShape(t *testing.T) {
	_, files := emitFixture(t, "shapes")
	a, b := files["gen/shapea/cli/cli.go"], files["gen/shapeb/cli/cli.go"]
	if a == "" || b == "" {
		t.Fatalf("ファイル = %v", sortedPaths(files))
	}
	if !strings.Contains(a, "shapea.RunInput") || !strings.Contains(b, "shapeb.RunInput") {
		t.Fatal("入力の model の名前がない")
	}
	if got := strings.ReplaceAll(b, "shapeb", "shapea"); got != a {
		t.Errorf("型だけが違う二つの入力から、違うテキストが出た:\n%s", firstDiff(a, got))
	}
}

// outputNoCommands は hozo.gocli.Requirement.GOCLI_REQ1 と GOCLI_REQ20: @cli.command の op が一つもなければ、ファイルを出さず
// warning（コードは GOCLI_REQ20）を一つ返す。
func outputNoCommands(t *testing.T) {
	root := newRoot(t)
	files, diags, warnings := emitViews(t, root, loadViews(t, "nocommands"))
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 1 {
		t.Fatalf("files=%v 診断=%+v warnings=%+v, want warning が一つだけ", sortedPaths(files), diags, warnings)
	}
	if ir.Val(warnings[0].Code) != codeCLINoCommands || ir.Val(warnings[0].At) != "app" || !strings.Contains(warnings[0].Message, "@cli.command") {
		t.Errorf("warning = %+v, want コードが %s、At が app", warnings[0], codeCLINoCommands)
	}
}

// TestUnitTargets は「対象」: サブコマンドにするのは、単位の対象の op（View.files にあるファイルの op。plugins/language/spec/config.hozo「in」）だけ。
// 単位の対象でない op は、@cli.command が付いていても、サブコマンドにならない。
func TestUnitTargets(t *testing.T) {
	var demo *ir.View
	for _, v := range loadViews(t, "commands") {
		if v.Viewer == "demo" {
			demo = v
		}
	}
	root := newRoot(t)
	files, diags, warnings := emitViews(t, root, []*ir.View{demo})
	if len(files) != 1 || len(diags) != 0 || len(warnings) != 0 {
		t.Fatalf("files=%v 診断=%+v warnings=%+v, want ファイルが一つ", sortedPaths(files), diags, warnings)
	}
	outside := *demo
	outside.Files = []string{"elsewhere.hozo"}
	files, diags, warnings = emitViews(t, root, []*ir.View{&outside})
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 1 {
		t.Errorf("単位の対象でない op だけ: files=%v 診断=%+v warnings=%+v, want warning が一つだけ", sortedPaths(files), diags, warnings)
	}
}
