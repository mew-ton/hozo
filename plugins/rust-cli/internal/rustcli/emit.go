package rustcli

import (
	"fmt"
	"math"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

// 診断コード（RUSTCLI_REQ7 / RUSTCLI_REQ9、warning は RUSTCLI_REQ8）。
const (
	codeOption     = "RUSTCLI_REQ7" // [emit.options.rust-cli] に、知らないキーがある
	codeNoCommands = "RUSTCLI_REQ8" // warning: N の単位の対象に、@cli.command の付いた op が一つもない
	codeExitCode   = "RUSTCLI_REQ9" // コマンドが投げうる例外の @cli.exitCode の値が、i32 に入らない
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

// defaultExitCode は @cli.exitCode 未指定例外の終了コード。
const defaultExitCode = 70

// Output は出力 (U, N) の生成結果（Errors 非空時は Files / Warnings とも空）。
type Output struct {
	Files    []plugin.File
	Warnings []plugin.Warning
	Errors   []plugin.Diagnostic
}

// Emit は出力 (U, N) の rust_cli.rs を生成する（配置エラー時はファイルなしで診断・warning のみ返す: RUSTCLI_REQ1）。
func Emit(req *sdk.TranspileRequest) (Output, error) {
	view := req.View
	if view == nil || view.Program.Namespace(view.Viewer) == nil {
		viewer := ""
		if view != nil {
			viewer = view.Viewer
		}
		return Output{}, fmt.Errorf("View に、名前空間 %s の Program がない", viewer)
	}
	g := &generator{view: view, p: &view.Program}

	// RUSTCLI_REQ7: オプションは未定義
	var none struct{}
	unknown, err := sdk.Options(req, &none)
	if err != nil {
		g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] を読めない: %v", int(view.Config.Index), TranspilerName, err)
	}
	for _, key := range unknown {
		g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] に、知らないキー %s がある（%s にオプションはない）",
			int(view.Config.Index), TranspilerName, key, TranspilerName)
	}

	// 配置エラーは基底が RUST_REQ17 / RUST_REQ20 を返すため重ね報告しない
	layout, layoutErr := rustlang.LayoutOf(view)
	if layoutErr != nil {
		if len(rustlang.Errors(layoutErr)) == 0 {
			return Output{}, fmt.Errorf("名前空間 %s の出力の置き場を求められない: %w", view.Viewer, layoutErr)
		}
		layout = nil
	}
	g.types = rustlang.NewTypes(view, layout)

	commands, err := g.commands(sdk.OpsWith(view, cliCommand))
	if err != nil {
		return Output{}, err
	}
	if len(g.errs) > 0 {
		return Output{Errors: g.errs}, nil
	}
	var out Output
	if len(commands) == 0 {
		out.Warnings = []plugin.Warning{{Code: ir.Opt(codeNoCommands), At: ir.Opt(view.Viewer),
			Message: fmt.Sprintf("名前空間 %s の単位の対象に @%s の付いた op がないので、%s は、ヘッダの一行だけ", view.Viewer, cliCommand, rustlang.PiggybackModule(TranspilerName)+".rs")}}
	}
	if layout == nil {
		return out, nil
	}
	content, err := g.render(commands)
	if err != nil {
		return Output{}, err
	}
	out.Files = []plugin.File{{Path: layout.PiggybackFile(TranspilerName), Content: content}}
	return out, nil
}

type generator struct {
	view  *ir.View
	p     *ir.Program
	types *rustlang.Types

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

type command struct {
	name    string // @cli.command の name
	op      *ir.Op
	summary string // Op.description.summary を一行にしたもの
	input   *model // 入力の model。引数のない op なら nil
	void    bool   // 値を返さない op（returns がない）
	never   bool   // never を返す op
	thrown  []exception
}

type model struct {
	fqn    string
	fields []field // フィールドの順
}

// field は入力フィールドの生成情報（型ごとの解釈はランタイム補助に委ね、デコレータ引数のみ保持する）。
type field struct {
	name     string // 仕様の名前
	ident    string // 基底の構造体のフィールドの名前
	summary  string
	typeName string   // 使い方に出す、宣言の型の名前（typeName）
	lines    []string // デコレータを書いた順の、`line.<method>(f<n>…)` の、f<n> の後ろ（`, "count")` など）とメソッドの名前
}

type exception struct {
	fqn      string
	exitCode int64
}

// commands は対象 op をコマンド一覧に変換する（cli 語彙検査未通過時は error）。
func (g *generator) commands(targets []string) ([]command, error) {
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
		c := command{op: op, void: op.Returns == nil, never: ir.IsNever(op.Returns)}
		c.name, _ = stringArg(app, "name")
		if op.Description != nil {
			c.summary = oneLine(op.Description.Summary)
		}
		if len(op.Params) > 1 {
			return nil, fmt.Errorf("語彙 cli の検査（CLI_REQ1）を通っていない仕様を受け取った: @%s の op %s が、引数を %d 個持つ", cliCommand, op.Name, len(op.Params))
		}
		if len(op.Params) == 1 {
			m, err := g.model(op, op.Params[0].Type)
			if err != nil {
				return nil, err
			}
			c.input = m
		}
		for _, x := range op.Signature.Exceptions {
			ex, ok := ir.As[ir.Exception](g.p.Lookup(x))
			if !ok {
				continue
			}
			e := exception{fqn: ex.Name, exitCode: defaultExitCode}
			if app := application(ex.Decorators, cliExitCode); app != nil {
				if code, ok := intArg(app, "code"); ok {
					e.exitCode = code
					// RUSTCLI_REQ9: 終了コードは Rust の i32 範囲内
					if code < math.MinInt32 || code > math.MaxInt32 {
						g.errorf(codeExitCode, ex.Name, "例外 %s の @cli.exitCode の値 %d は、i32 に入らない（%d から %d。終了コードは、Rust の i32 で返す）",
							ex.Name, code, math.MinInt32, math.MaxInt32)
					}
				}
			}
			c.thrown = append(c.thrown, e)
		}
		commands = append(commands, c)
	}
	return commands, nil
}

// typeName は使い方表示用の型名（`?` と `[]` を外した核型名または宣言名）を返す（RUSTCLI_REQ3）。
func typeName(t ir.Type) string {
	for {
		switch x := t.(type) {
		case ir.OptionalType:
			t = x.Of
		case ir.ArrayType:
			t = x.Of
		case ir.RefType:
			return short(x.Target)
		default:
			return ir.Text(t)
		}
	}
}

func (g *generator) model(op *ir.Op, t ir.Type) (*model, error) {
	var decl *ir.Model
	if r, isRef := t.(ir.RefType); isRef {
		decl, _ = ir.As[ir.Model](g.p.Lookup(r.Target))
	}
	if decl == nil {
		return nil, fmt.Errorf("語彙 cli の検査（CLI_REQ1）を通っていない仕様を受け取った: @%s の op %s の引数の型 %s が、model への参照でない", cliCommand, op.Name, ir.Text(t))
	}
	m := &model{fqn: decl.Name}
	for i := range decl.Fields {
		fd := &decl.Fields[i]
		f := field{name: fd.Name, ident: rustlang.Ident(fd.Name), typeName: typeName(fd.Type)}
		if fd.Description != nil {
			f.summary = oneLine(fd.Description.Summary)
		}
		sourced := false
		for j := range fd.Decorators {
			app := &fd.Decorators[j]
			switch app.Decorator {
			case cliFlag:
				f.lines = append(f.lines, "flag(%s, "+rustlang.RustString(nameArg(app, fd.Name))+")")
				sourced = true
			case cliEnv:
				f.lines = append(f.lines, "env(%s, "+rustlang.RustString(nameArg(app, fd.Name))+")")
				sourced = true
			case cliArg:
				position, _ := intArg(app, "position")
				f.lines = append(f.lines, "arg(%s, "+strconv.FormatInt(position, 10)+")")
				sourced = true
			case cliRequired:
				f.lines = append(f.lines, "required(%s)")
			case cliDefault:
				f.lines = append(f.lines, "or_default(%s, "+rustlang.RustString(defaultText(literalArg(app, "value")))+")")
			}
		}
		if !sourced {
			return nil, fmt.Errorf("語彙 cli の検査（CLI_REQ2）を通っていない仕様を受け取った: 入力の model %s のフィールド %s が、値の出どころを持たない", decl.Name, fd.Name)
		}
		m.fields = append(m.fields, f)
	}
	return m, nil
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

// defaultText は @cli.default のリテラルをランタイムへ渡す文字列にする（RUSTCLI_REQ3）。
func defaultText(l ir.Literal) string {
	switch x := l.(type) {
	case ir.StringLiteral:
		return x.Value
	case ir.IntLiteral:
		return strconv.FormatInt(x.Value, 10)
	case ir.FloatLiteral:
		return strconv.FormatFloat(x.Value, 'g', -1, 64)
	case ir.BooleanLiteral:
		return strconv.FormatBool(x.Value)
	}
	return ""
}

func oneLine(s string) string {
	s = strings.Join(strings.Fields(s), " ")
	s = strings.TrimSuffix(s, "。")
	return strings.TrimSuffix(s, ".")
}
