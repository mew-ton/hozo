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

// outputPlacement は hozo.gocli.Requirement.GOCLI_REQ1 の置き場と、公開の名前: cli.go は、Dir(U, N) の下のディレクトリ cli に一つ（パッケージ cli）。
// N の入口のパッケージを import し、内側のパッケージは import しない。公開の名前は Main、Presenter、Failure、JSONPresenter。
// 非公開の名前は、パッケージ名になりうる形（小文字と数字だけ）にしない（名前空間のパッケージの import の名前と当たらないように）。
func outputPlacement(t *testing.T) {
	_, files := emitFixture(t, "commands")
	if got := strings.Join(sortedPaths(files), " "); got != "gen/bare/cli/cli.go gen/demo/cli/cli.go gen/tool/cli/cli.go" {
		t.Fatalf("ファイル = %s", got)
	}
	tool := files["gen/tool/cli/cli.go"]
	for _, want := range []string{
		"\npackage cli\n",
		"\t\"example.com/app/gen/tool\"\n",
		"\t\"example.com/app/gen/fail\"\n",
		"\nfunc Main(ctx context.Context, ops tool.Ops, p Presenter, args []string, env func(string) string, stdout, stderr io.Writer) int {\n",
		"\ntype Presenter interface {\n",
		"\tPresent(w io.Writer, command string, input any, result any) error\n",
		"\tPresentError(w io.Writer, command string, input any, f Failure) error\n",
		"\ntype Failure struct {\n\tName  string\n\tValue any\n\tErr   error\n}\n",
		"\ntype JSONPresenter struct{}\n",
	} {
		if !strings.Contains(tool, want) {
			t.Errorf("gen/tool/cli/cli.go に %q がない", want)
		}
	}
	if strings.Contains(tool, "/inner\"") {
		t.Error("gen/tool/cli/cli.go が、内側のパッケージを import している")
	}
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

// functionLines は hozo.gocli.Requirement.GOCLI_REQ3: run<Op> は `var in <Model>` と `line := cliLine{…}` で始まり、フィールドに付いた cli の
// デコレータごとに一行を、フィールドの順、その中はデコレータを書いた順に並べる。行に書くのは、デコレータの引数（名前を省いて
// いれば、フィールドの名前）と、読む先だけ。fail<Op> は、Signature.exceptions の順に、例外ごとに一行。
func functionLines(t *testing.T) {
	_, files := emitFixture(t, "commands")
	tool, demo := files["gen/tool/cli/cli.go"], files["gen/demo/cli/cli.go"]
	for _, c := range []struct{ file, name, want string }{
		{tool, "tool の emit", `	var in tool.EmitInput
	line := cliLine{args: args, getenv: env}
	line.flag("config", &in.Config)
	line.env("TOOL_CONFIG", &in.Config)
	line.arg(1, &in.Names)
	line.flag("dry-run", &in.DryRun)
	if code, done := line.read(prog, usageEmit(), stdout, stderr); done {
		return code
	}
	if !cliValidate(stderr, prog, in) {
		return 64
	}
	result, err := ops.Emit(ctx, in)
`},
		{demo, "demo の add（@cli.required、@cli.default、名前を省いた @cli.flag / @cli.env）", `	var in demo.AddInput
	line := cliLine{args: args, getenv: env}
	line.required(&in.A)
	line.arg(1, &in.A)
	line.arg(2, &in.B)
	line.flag("count", &in.Count)
	line.orDefault(&in.Count, 1)
	line.flag("verbose", &in.Verbose)
	line.flag("label", &in.Label)
	line.env("DEMO_LABEL", &in.Label)
	line.env("DEMO_SCALE", &in.Scale)
	line.flag("mode", &in.Mode)
	line.required(&in.Mode)
	line.env("tag", &in.Tag)
	line.orDefault(&in.Tag, "none")
	if code, done := line.read(prog, usageAdd(), stdout, stderr); done {
`},
		{demo, "demo の copy（補う値のリテラル）", `	line.flag("ratio", &in.Ratio)
	line.orDefault(&in.Ratio, 0.5)
	line.flag("force", &in.Force)
	line.env("DEMO_FORCE", &in.Force)
	line.flag("offset", &in.Offset)
	line.orDefault(&in.Offset, -1)
	line.arg(2, &in.To)
`},
		{demo, "demo の move（フィールドの順。位置の順ではない）", `	line.arg(3, &in.Rest)
	line.env("DEMO_REST", &in.Rest)
	line.required(&in.Rest)
	line.arg(2, &in.To)
	line.arg(1, &in.From)
	line.flag("keep", &in.Keep)
	line.orDefault(&in.Keep, true)
	line.flag("suffix", &in.Suffix)
	line.orDefault(&in.Suffix, "~")
	line.flag("weight", &in.Weight)
	line.orDefault(&in.Weight, 2)
`},
		{demo, "引数のない op（入力も、制約の検査もない）", `func runPing(ctx context.Context, ops demo.Ops, p Presenter, prog string, args []string, env func(string) string, stdout, stderr io.Writer) int {
	line := cliLine{args: args, getenv: env}
	if code, done := line.read(prog, usagePing(), stdout, stderr); done {
		return code
	}
	if err := ops.Ping(ctx); err != nil {
`},
		{tool, "tool の check の例外（引数を持つもの、持たないもの、別の名前空間のもの）", `	f, code := Failure{Err: err}, 70
	switch {
	case cliThrown[tool.CheckFailed](err, 1, &f, &code):
	case cliThrown[tool.ConfigInvalid](err, 2, &f, &code):
	case cliThrown[tool.Busy](err, 70, &f, &code):
	case cliThrown[fail.Crashed](err, 70, &f, &code):
	}
	if err := p.PresentError(stderr, "check", input, f); err != nil {
`},
		{tool, "例外を持たない op", `	f, code := Failure{Err: err}, 70
	if err := p.PresentError(stderr, "serve", input, f); err != nil {
`},
	} {
		if !strings.Contains(c.file, c.want) {
			t.Errorf("%s: 次のテキストがない:\n%s", c.name, c.want)
		}
	}
}

// functionHelpers: 補助と import は、使うものだけを出す（使わない import はコンパイルできない）。何を使うかは、付いたデコレータと、
// 入力と例外の有無で決まり、型では決まらない: 入力を持つコマンドは、入力が Validate を持つかどうかによらず、同じ補助 cliValidate を呼ぶ。
// 基底は、初めの値を入れる関数を出さない（New<Model> を呼ばない）。
func functionHelpers(t *testing.T) {
	_, files := emitFixture(t, "commands")
	tool, demo, bare := files["gen/tool/cli/cli.go"], files["gen/demo/cli/cli.go"], files["gen/bare/cli/cli.go"]
	methods := map[string]string{"flag": "func (l *cliLine) flag(", "env": "func (l *cliLine) env(", "arg": "func (l *cliLine) arg(",
		"required": "func (l *cliLine) required(", "orDefault": "func (l *cliLine) orDefault("}
	newModel := regexp.MustCompile(`\.New[A-Z]\w*\(\)`)
	for _, c := range []struct {
		name, file string
		methods    string // 出す行のメソッド（空白区切り）
		validate   int    // cliValidate の呼び出しの数（入力を持つコマンドの数）
		thrown     bool   // cliThrown を出すか（例外を持つコマンドがあるか）
	}{
		{"tool", tool, "flag env arg", 3, true},                    // @cli.required も @cli.default もない
		{"demo", demo, "flag env arg required orDefault", 3, true}, // add、copy、move（ping と quit は入力を持たない）
		{"bare", bare, "", 0, false},                               // 入力も例外もないコマンドだけ
	} {
		for name, decl := range methods {
			if want := strings.Contains(" "+c.methods+" ", " "+name+" "); strings.Contains(c.file, decl) != want {
				t.Errorf("%s: cliLine の %s を出すか = %v, want %v", c.name, name, !want, want)
			}
		}
		if n := strings.Count(c.file, "\tif !cliValidate(stderr, prog, in) {\n"); n != c.validate {
			t.Errorf("%s: cliValidate の呼び出しが %d 回, want %d（入力を持つコマンドごとに一つ）", c.name, n, c.validate)
		}
		if got := strings.Contains(c.file, "\nfunc cliValidate("); got != (c.validate > 0) {
			t.Errorf("%s: cliValidate を出すか = %v", c.name, got)
		}
		if got := strings.Contains(c.file, "\nfunc cliThrown["); got != c.thrown {
			t.Errorf("%s: cliThrown を出すか = %v, want %v", c.name, got, c.thrown)
		}
		if got := strings.Contains(c.file, "\t\"github.com/mew-ton/hozo/plugins/go/runtime\"\n"); got != (c.validate > 0 || c.thrown) {
			t.Errorf("%s: runtime を import するか = %v", c.name, got)
		}
		if strings.Contains(c.file, "in.Validate()") {
			t.Errorf("%s: 入力の Validate を、補助を通さずに呼んでいる", c.name)
		}
		if newModel.MatchString(c.file) {
			t.Errorf("%s: 初めの値を入れる関数（New<Model>）を呼んでいる", c.name)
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
