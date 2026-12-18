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

// 診断コード（GOCLI_REQ12〜14 / GOCLI_REQ19、warning は GOCLI_REQ20）。語彙共通検査は cli プラグインが担う。
const (
	codeCLIDir        = "GOCLI_REQ12" // ディレクトリ cli が、同じ単位が出力する子の名前空間 N.cli の出力先と重なる
	codeCLIOption     = "GOCLI_REQ13" // [emit.options.go-cli] に、知らないキーがある
	codeCLIValidate   = "GOCLI_REQ14" // Validate を持つ入力の model の置き場の単位が、go-valid を並べていない
	codeCLIDefault    = "GOCLI_REQ19" // @cli.default の値が、フィールドの制約（@valid.*）に合わない
	codeCLINoCommands = "GOCLI_REQ20" // warning: N の単位の対象に、@cli.command の付いた op が一つもない
)

// 生成ファイルの配置（`<Dir(U, N)>/cli/cli.go`: GO_REQ2）。
const (
	DirName    = "cli"
	FileName   = "cli.go"
	OutputPath = DirName + "/" + FileName
)

const (
	cliCommand  = "cli.command"
	cliArg      = "cli.arg"
	cliFlag     = "cli.flag"
	cliEnv      = "cli.env"
	cliRequired = "cli.required"
	cliDefault  = "cli.default"
	cliExitCode = "cli.exitCode"
)

// defaultExitCode は @cli.exitCode 未指定例外およびその他エラーの終了コード。
const defaultExitCode = 70

// Output は出力 (U, N) の生成結果（Errors 非空時は Files / Warnings とも空）。
type Output struct {
	Files    []plugin.File
	Warnings []plugin.Warning
	Errors   []plugin.Diagnostic
}

// Emit は出力 (U, N) の cli/cli.go を生成する（@cli.command 0 件時はファイルなしで GOCLI_REQ20 warning: GOCLI_REQ1）。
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

	// GOCLI_REQ13: オプションは未定義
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
	// module 未設定は基底が GO_REQ22 を返すためここでは無出力とする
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

type command struct {
	name       string // @cli.command の name
	op         *ir.Op
	method     string // Ops のメソッドの名前
	summary    string // Op.description.summary を一行にしたもの
	input      *model // 入力の model。引数のない op なら nil
	void       bool
	exceptions []exception
}

type model struct {
	decl   *ir.Model
	fields []*field // フィールドの順
}

// field は入力フィールドの生成情報（型ごとの解釈はランタイム補助に委ね、デコレータ引数のみ保持する）。
type field struct {
	name    string // 仕様の名前
	summary string
	lines   []line // デコレータを書いた順
}

type line struct {
	method string // cliLine のメソッド: flag / env / arg / required / orDefault
	arg    string // デコレータの引数の、Go での書き方: 名前の文字列、位置、補う値のリテラル。required は ""
}

const (
	lineFlag     = "flag"
	lineEnv      = "env"
	lineArg      = "arg"
	lineRequired = "required"
	lineDefault  = "orDefault"
)

type exception struct {
	decl     *ir.Exception
	exitCode int64
}

// check は対象 op を検査して（GOCLI_REQ12 / GOCLI_REQ14 / GOCLI_REQ19）サブコマンド一覧を返す。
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

// checkDir は cli ディレクトリが子名前空間 N.cli の出力先と衝突する GOCLI_REQ12 を検査する。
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

// checkValidateHome は GOCLI_REQ14（Validate を持つ他名前空間の入力 model の置き場単位に go-valid がない）。
// 実行時型アサーションによりコンパイル自体は通ってしまい未検証のまま op へ渡るため静的に弾く（GOCLI_REQ2）。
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
		if def != nil {
			g.checkDefault(decl, fd, def)
		}
	}
	return m
}

// checkDefault は @cli.default の値が @valid.* 制約を満たすか検査する（GOCLI_REQ19。型適合は CLI_REQ10 済み）。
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

func application(apps []ir.Application, decorator string) *ir.Application {
	for i := range apps {
		if apps[i].Decorator == decorator {
			return &apps[i]
		}
	}
	return nil
}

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

func stringArg(app *ir.Application, param string) (string, bool) {
	s, ok := literalArg(app, param).(ir.StringLiteral)
	return s.Value, ok
}

func intArg(app *ir.Application, param string) (int64, bool) {
	n, ok := literalArg(app, param).(ir.IntLiteral)
	return n.Value, ok
}

func nameArg(app *ir.Application, fieldName string) string {
	if name, ok := stringArg(app, "name"); ok {
		return name
	}
	return fieldName
}

// goLiteral はリテラルの Go 表記を返す（型変換は実行時補助が行うため書かない）。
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

func oneLine(s string) string {
	s = strings.Join(strings.Fields(s), " ")
	s = strings.TrimSuffix(s, "。")
	return strings.TrimSuffix(s, ".")
}
