package gocli

import (
	"errors"
	"fmt"
	"path"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go-valid/govalid"
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// 診断のコード（plugins/go-cli/spec/go-cli.hozo の、断る要求 Requirement.GOCLI_REQ12〜GOCLI_REQ14、GOCLI_REQ19 と、warning で知らせる要求
// GOCLI_REQ20 の名前）。warning のコードは、応答の warnings の要素の code で返す。語彙 cli の、言語に依らない使い方の決まり
// （plugins/cli/spec/requirements.hozo の CLI_REQ*）は、語彙のプラグイン cli が断る（go-cli が返さない理由は plugins/go-cli/docs/plugin-go-cli.md
// 「この文書が決めること」）。
const (
	codeCLIDir        = "GOCLI_REQ12" // ディレクトリ cli が、同じ単位が出力する子の名前空間 N.cli の出力先と重なる
	codeCLIOption     = "GOCLI_REQ13" // [emit.options.go-cli] に、知らないキーがある
	codeCLIValidate   = "GOCLI_REQ14" // Validate を持つ入力の model の置き場の単位が、go-valid を並べていない
	codeCLIDefault    = "GOCLI_REQ19" // @cli.default の値が、フィールドの制約（@valid.*）に合わない
	codeCLINoCommands = "GOCLI_REQ20" // warning: N の単位の対象に、@cli.command の付いた op が一つもない
)

// このトランスパイラが出すただ一つのファイルの置き場（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「相乗りのファイル」）: Dir(U, N) の下のディレクトリ DirName
// （パッケージの名前でもある）の FileName。OutputPath は、Dir(U, N) からの相対パス。
const (
	DirName    = "cli"
	FileName   = "cli.go"
	OutputPath = DirName + "/" + FileName
)

// 読む語彙（このプラグインの cli.hozo。plugins/go-cli/hozo-plugin.toml）。
const (
	cliCommand  = "cli.command"
	cliArg      = "cli.arg"
	cliFlag     = "cli.flag"
	cliEnv      = "cli.env"
	cliRequired = "cli.required"
	cliDefault  = "cli.default"
	cliExitCode = "cli.exitCode"
)

// defaultExitCode は、@cli.exitCode のない例外と、見分けられなかった誤りの終了コード（plugins/cli/spec/cli.hozo の cli.contracts.Run.Outcome）。
const defaultExitCode = 70

// Output は、一つの出力 (U, N) についての応答の中身。Errors が一つでもあれば、Files も Warnings も空。
type Output struct {
	Files    []plugin.File
	Warnings []plugin.Warning
	Errors   []plugin.Diagnostic
}

// Emit は、要求の View の出力 (U, N) の cli/cli.go を作る（plugins/go-cli/spec/go-cli.hozo の Requirement.GOCLI_REQ1）。読むのは、要求だけ
// （ファイルも、環境変数も、読まない）。診断があれば、ファイルは返さない。@cli.command の op が一つもなければ、ファイルを出さず warning を一つ返す。
// 戻り値の error は、利用者の仕様の誤りでないもの（View が欠けている、生成したコードを整形できない）。
func Emit(req *sdk.TranspileRequest) (*Output, error) {
	view := req.View
	if view == nil || view.Program.Namespace(view.Viewer) == nil {
		viewer := ""
		if view != nil {
			viewer = view.Viewer
		}
		return nil, fmt.Errorf("View に、名前空間 %s の Program がない", viewer)
	}
	g := &generator{view: view, p: &view.Program}
	g.prepare()

	// GOCLI_REQ13: オプションはない
	var none struct{}
	unknown, err := sdk.Options(req, &none)
	if err != nil {
		return nil, fmt.Errorf("[emit.options.%s] を読めない: %w", TranspilerName, err)
	}
	for _, key := range unknown {
		g.errorf(codeCLIOption, "", "%d 番目の [[emit]] の [emit.options.%s] に、知らないキー %s がある（%s にオプションはない）", int(view.Config.Index), TranspilerName, key, TranspilerName)
	}

	targets := sdk.OpsWith(view, cliCommand)
	commands := g.check(targets)
	if len(g.errs) > 0 {
		return &Output{Errors: g.errs}, nil
	}
	if len(targets) == 0 {
		return &Output{Warnings: []plugin.Warning{{Code: ir.Opt(codeCLINoCommands), At: ir.Opt(view.Viewer),
			Message: fmt.Sprintf("名前空間 %s の単位の対象に @%s の付いた op がないので、%s を出さない", view.Viewer, cliCommand, OutputPath)}}}, nil
	}
	// 置き場。基底のオプション module がなければ、基底が GO_REQ22 を返すので、ここでは何も返さない
	layout, err := golang.LayoutOf(view)
	if err != nil {
		if errors.Is(err, golang.ErrNoModule) {
			return &Output{}, nil
		}
		return nil, fmt.Errorf("名前空間 %s の出力先 %q の import パスを求められない: %w", view.Viewer, view.Config.Dir, err)
	}
	g.layout = layout
	content, err := g.render(commands)
	if err != nil {
		return nil, err
	}
	return &Output{Files: []plugin.File{{Path: path.Join(layout.Dir, OutputPath), Content: content}}}, nil
}

// generator は一つの出力 (U, N) の cli.go を作る状態。
type generator struct {
	view   *ir.View
	p      *ir.Program
	layout *golang.Layout

	declNS map[string]string // 宣言の FQN → 宣言した名前空間
	models map[string]*model // 確かめた入力の model（同じ model を使う op が複数でも、一度だけ確かめる）

	errs []plugin.Diagnostic
	seen map[string]bool
}

func (g *generator) errorf(code, at, format string, args ...any) {
	d := plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)}
	key := d.Code + "\x00" + ir.Val(d.At) + "\x00" + d.Message
	if g.seen == nil {
		g.seen = map[string]bool{}
	}
	if g.seen[key] {
		return
	}
	g.seen[key] = true
	g.errs = append(g.errs, d)
}

// prepare は、View から、検査と生成の間ずっと使う表を作る。
func (g *generator) prepare() {
	g.declNS, g.models = map[string]string{}, map[string]*model{}
	for i := range g.p.Namespaces {
		for _, d := range g.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := g.declNS[ir.Base(d).Name]; !dup {
				g.declNS[ir.Base(d).Name] = g.p.Namespaces[i].Name
			}
		}
	}
}

// command は、サブコマンド一つ: @cli.command の付いた op。
type command struct {
	name    string // @cli.command の name
	op      *ir.Op
	method  string // Ops のメソッドの名前
	summary string // Op.description.summary を一行にしたもの
	input   *model // 入力の model。引数のない op なら nil
	// void は、呼ぶ相手の、基底のメソッドの形: 結果の値がないか（returns が null か never。plugins/go/spec/go.hozo の Requirement.GO_REQ6）。
	void       bool
	exceptions []exception
}

// model は、入力の model。
type model struct {
	decl   *ir.Model
	fields []*field // フィールドの順
}

// field は、入力の model のフィールド一つについて、cli.go に書くもの: 名前と、説明と、cli のデコレータごとの一行。
// フィールドの型は、ここに持たない: 出すコードは、デコレータの引数だけから作る（plugins/language/docs/requirements.md「出力を推論しない」）。
type field struct {
	name    string // 仕様の名前
	summary string
	lines   []line // デコレータを書いた順
}

// line は、cli のデコレータ一つが出す、run<Op> の一行（plugins/go-cli/spec/go-cli.hozo の Requirement.GOCLI_REQ3）: `line.<method>(…)`。
type line struct {
	method string // cliLine のメソッド: flag / env / arg / required / orDefault
	arg    string // デコレータの引数の、Go での書き方: 名前の文字列、位置、補う値のリテラル。required は ""
}

// 行のメソッド（生成する cliLine のメソッドの名前）。
const (
	lineFlag     = "flag"
	lineEnv      = "env"
	lineArg      = "arg"
	lineRequired = "required"
	lineDefault  = "orDefault"
)

// exception は、op が投げうる例外一つ（Signature.exceptions の順）。
type exception struct {
	decl     *ir.Exception
	exitCode int64
}

// check は、対象の op（@cli.command の付いた、単位の対象の op。宣言順）を見て、診断（GOCLI_REQ12、GOCLI_REQ14、GOCLI_REQ19）を集め、
// サブコマンドを返す（対象は plugins/go-cli/docs/plugin-go-cli.md「対象」）。op と入力の model は、語彙のプラグイン cli の決まり
// （plugins/cli/spec/requirements.hozo の CLI_REQ*）を通っている（plugins/go-cli/docs/plugin-go-cli.md「この文書が決めること」）: 引数は、0 個か、入力の model 一つ。
func (g *generator) check(targets []string) []command {
	var commands []command
	for _, fqn := range targets {
		op, _ := ir.As[ir.Op](g.p.Lookup(fqn))
		if op == nil {
			continue
		}
		app := application(op.Decorators, cliCommand)
		if app == nil {
			continue
		}
		c := command{op: op, method: golang.MethodName(op.Name), void: op.Returns == nil || ir.IsNever(op.Returns)}
		c.name, _ = stringArg(app, "name")
		if op.Description != nil {
			c.summary = oneLine(op.Description.Summary)
		}
		var decl *ir.Model
		if len(op.Params) == 1 {
			if r, isRef := op.Params[0].Type.(ir.RefType); isRef {
				decl, _ = ir.As[ir.Model](g.p.Lookup(r.Target))
			}
		}
		if decl != nil {
			c.input = g.model(decl)
			// GOCLI_REQ14
			g.checkValidateHome(op, decl)
		}
		for _, x := range op.Signature.Exceptions {
			ex, ok := ir.As[ir.Exception](g.p.Lookup(x))
			if !ok {
				continue
			}
			e := exception{decl: ex, exitCode: defaultExitCode}
			if app := application(ex.Decorators, cliExitCode); app != nil {
				if code, ok := intArg(app, "code"); ok {
					e.exitCode = code
				}
			}
			c.exceptions = append(c.exceptions, e)
		}
		commands = append(commands, c)
	}
	if len(targets) > 0 {
		g.checkDir()
	}
	return commands
}

// checkDir は GOCLI_REQ12: このトランスパイラのディレクトリ cli が、同じ単位が出力する子の名前空間 N.cli の出力先と重なる
// （Dir(U, N.cli) は `<Dir(U, N)>/cli`）。位置なし。cli.go を出すとき（@cli.command の op があるとき）だけ確かめる。
func (g *generator) checkDir() {
	child := g.view.Viewer + "." + DirName
	for _, c := range g.view.Namespaces[child] {
		if int(c.Index) != int(g.view.Config.Index) {
			continue
		}
		g.errorf(codeCLIDir, "", "名前空間 %s の %s を置くディレクトリ %s が、同じ単位（%d 番目の [[emit]]）が出力する子の名前空間 %s の出力先と重なる",
			g.view.Viewer, FileName, path.Join(g.view.Config.Dir, DirName), int(c.Index), child)
		return
	}
}

// checkValidateHome は GOCLI_REQ14: 入力の model m が Validate を持ち（govalid.HasValidate）、別の名前空間 M のものなら、M の型の置き場
// （main/docs/config.md「型の置き場」）の単位が、transpilers に go-valid を並べていなければならない。並べていなければ、その入力は、
// 確かめられないまま op に渡る（cli.go は、どの入力にも同じ補助を呼び、補助は、入力が Validate を持つかを実行時に見るので、
// コンパイルはできてしまう）。書いたものの整合の検査で、出力は変えない（plugins/go-cli/spec/go-cli.hozo の Requirement.GOCLI_REQ2）。N の model は、
// 自分の単位が go-valid を並べている（CFG_REQ12）。置き場は、View だけから求まる（govalid.Unlisted）。
func (g *generator) checkValidateHome(op *ir.Op, m *ir.Model) {
	ns := g.declNS[m.Name]
	if ns == g.view.Viewer || !govalid.HasValidate(g.p, m.Name) {
		return
	}
	if unit, unlisted := govalid.Unlisted(g.view, ns); unlisted {
		g.errorf(codeCLIValidate, op.Name, "@%s の op %s の入力 %s は制約を持つ（Validate を持つ型）が、名前空間 %s の型の置き場の単位（%d 番目の [[emit]]）が、transpilers に %s を並べていない（Validate のメソッドが出ないので、入力が、確かめられないまま op に渡る）",
			cliCommand, op.Name, m.Name, ns, unit, govalid.Transpiler)
	}
}

// model は、入力の model decl のフィールドごとの行。GOCLI_REQ19 を報告する（位置は model）。同じ model は、一度だけ確かめる。
func (g *generator) model(decl *ir.Model) *model {
	if m, ok := g.models[decl.Name]; ok {
		return m
	}
	m := &model{decl: decl}
	g.models[decl.Name] = m
	for i := range decl.Fields {
		fd := &decl.Fields[i]
		f := &field{name: fd.Name}
		if fd.Description != nil {
			f.summary = oneLine(fd.Description.Summary)
		}
		// 行: フィールドに付いた cli のデコレータごとに一つ、書いた順
		var def *ir.Application
		for j := range fd.Decorators {
			app := &fd.Decorators[j]
			switch app.Decorator {
			case cliFlag:
				f.lines = append(f.lines, line{lineFlag, strconv.Quote(nameArg(app, fd.Name))})
			case cliEnv:
				f.lines = append(f.lines, line{lineEnv, strconv.Quote(nameArg(app, fd.Name))})
			case cliArg:
				position, _ := intArg(app, "position")
				f.lines = append(f.lines, line{lineArg, strconv.FormatInt(position, 10)})
			case cliRequired:
				f.lines = append(f.lines, line{lineRequired, ""})
			case cliDefault:
				def = app
				f.lines = append(f.lines, line{lineDefault, goLiteral(literalArg(app, "value"))})
			}
		}
		m.fields = append(m.fields, f)
		// GOCLI_REQ19: 書いたものの整合の検査で、出力（f.lines）は変えない
		if def != nil {
			g.checkDefault(decl, fd, def)
		}
	}
	return m
}

// checkDefault は GOCLI_REQ19: @cli.default（適用 def）の値が、フィールドの制約（@valid.*）に合うこと。リテラルがフィールドの型に渡せることは、
// 語彙のプラグイン cli が確かめてある（plugins/cli/spec/requirements.hozo の CLI_REQ10）。補う値の検査は、ここだけ。
func (g *generator) checkDefault(decl *ir.Model, fd *ir.Field, def *ir.Application) {
	lit := literalArg(def, "value")
	if lit == nil {
		return
	}
	for _, miss := range validvocab.CheckLiteral(g.p, fd, lit) {
		where := "フィールドの制約"
		if miss.Scalar != "" {
			where = "型 " + miss.Scalar + " の制約"
		}
		g.errorf(codeCLIDefault, decl.Name, "入力の model %s のフィールド %s の @%s の値 %s が、%s %s に合わない（このフィールドを与えない呼び出しが、いつも誤りになる）",
			decl.Name, fd.Name, cliDefault, goLiteral(lit), where, miss.Text)
	}
}

// application は、apps のうち、デコレータ decorator（FQN）の適用。なければ nil。名前付きデコレータは展開済み。
func application(apps []ir.Application, decorator string) *ir.Application {
	for i := range apps {
		if apps[i].Decorator == decorator {
			return &apps[i]
		}
	}
	return nil
}

// literalArg は、適用 app の引数 param のリテラル。なければ nil。
func literalArg(app *ir.Application, param string) ir.Literal {
	for _, a := range app.Args {
		if a.Param == param {
			if l, ok := a.Value.(ir.LiteralValue); ok {
				return l.Literal
			}
		}
	}
	return nil
}

// stringArg は、適用 app の引数 param の文字列のリテラル。
func stringArg(app *ir.Application, param string) (string, bool) {
	s, ok := literalArg(app, param).(ir.StringLiteral)
	return s.Value, ok
}

// intArg は、適用 app の引数 param の整数のリテラル。
func intArg(app *ir.Application, param string) (int64, bool) {
	n, ok := literalArg(app, param).(ir.IntLiteral)
	return n.Value, ok
}

// nameArg は、名前を取るデコレータ（@cli.flag、@cli.env）の適用 app の名前: 引数 name。省いていれば、フィールドの名前
// （plugins/cli/spec/cli.hozo）。
func nameArg(app *ir.Application, fieldName string) string {
	if name, ok := stringArg(app, "name"); ok {
		return name
	}
	return fieldName
}

// goLiteral は、リテラル l の Go での書き方。基底と同じ（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の表の literal の行）: 文字列は strconv.Quote、
// 整数は 10 進、小数は strconv.FormatFloat(v, 'g', -1, 64)（`.` も `e` も含まなければ `.0` を足す）、真偽値は true / false。
// フィールドの型への変換は書かない（補助が、実行時に、読む先の型に変える）。
func goLiteral(l ir.Literal) string {
	switch x := l.(type) {
	case ir.StringLiteral:
		return strconv.Quote(x.Value)
	case ir.IntLiteral:
		return strconv.FormatInt(x.Value, 10)
	case ir.FloatLiteral:
		s := strconv.FormatFloat(x.Value, 'g', -1, 64)
		if !strings.ContainsAny(s, ".e") {
			s += ".0"
		}
		return s
	case ir.BooleanLiteral:
		return strconv.FormatBool(x.Value)
	}
	return "nil"
}

// oneLine は、summary を使い方の一行にする: 改行と連続する空白を一つの空白にし、末尾の句点を落とす。
func oneLine(s string) string {
	s = strings.Join(strings.Fields(s), " ")
	s = strings.TrimSuffix(s, "。")
	return strings.TrimSuffix(s, ".")
}
