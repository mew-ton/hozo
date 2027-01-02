package pwcli

import (
	"fmt"
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/playwright/e2eapp"
)

const codeInternal = "PLAYWRIGHTCLI-INTERNAL"

// 読むデコレータの FQN。
const (
	businessFlow = "prd.business.flow"
	command      = "cli.command"
	cliArg       = "cli.arg"
	cliFlag      = "cli.flag"
	cliEnv       = "cli.env"
)

// Output は、出力 (U, N) の生成結果（Errors があれば Files は空）。
type Output struct {
	Files  []plugin.File
	Errors []plugin.Diagnostic
}

// step は、一歩の中身（PLAYWRIGHTCLI_REQ2）。式は、TypeScript の式。
type step struct {
	op        string
	namespace string
	command   string
	param     string
	paramType string   // 引数の型
	paramNS   string   // 引数の型の名前空間
	flags     []string // $flag(…) の式
	args      []string // $arg(…) の式（位置の順）
	env       []string // "<名前>": $env(…)
	returns   string   // 戻り値の型の定数。返さなければ空
	returnsNS string   // 戻り値の型の名前空間
}

type generator struct {
	view *ir.View
	p    *ir.Program
	errs []plugin.Diagnostic
	use  map[string]bool // 使う補う関数
}

// Emit は、view の名前空間のフローが使うアプリのうち、コマンドの入口を持つものごとに、接続と一歩の中身を出す（PLAYWRIGHTCLI_REQ1）。
func Emit(view *ir.View) (*Output, error) {
	ns := view.Program.Namespace(view.Viewer)
	if ns == nil {
		return nil, fmt.Errorf("View に、名前空間 %s の Program がない", view.Viewer)
	}
	out := &Output{}
	for _, app := range e2eapp.Of(view) {
		if !slices.Equal(app.Drivers, []string{e2eapp.CLIDriver}) {
			continue
		}
		g := &generator{view: view, p: &view.Program, use: map[string]bool{}}
		var steps []step
		var rest []*ir.Op
		for _, op := range g.usecases(view, ns) {
			if !slices.Contains(app.Usecases, op.Name) {
				continue
			}
			if s, ok := g.step(op); ok {
				steps = append(steps, s)
			} else {
				rest = append(rest, op)
			}
		}
		out.Errors = append(out.Errors, g.errs...)
		content, err := g.render(app, steps, rest)
		if err != nil {
			return nil, err
		}
		out.Files = append(out.Files, plugin.File{Path: view.Config.Dir + "/" + app.File(), Content: content})
	}
	if len(out.Errors) > 0 {
		return &Output{Errors: out.Errors}, nil
	}
	return out, nil
}

func (g *generator) errorf(at, format string, args ...any) {
	g.errs = append(g.errs, plugin.Diagnostic{Code: codeInternal, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)})
}

// usecases は、単位の対象のフローの本体が呼ぶ op（FQN の辞書順）。操作の op でない呼び出しは、playwright が断る。
func (g *generator) usecases(view *ir.View, ns *ir.Namespace) []*ir.Op {
	files := map[string]bool{}
	for _, f := range view.Files {
		files[f] = true
	}
	byName := map[string]*ir.Op{}
	for _, d := range ns.Decls {
		flow, ok := ir.As[ir.Op](d)
		if !ok || !files[flow.Span.File] || !has(flow.Decorators, businessFlow) || flow.Body == nil {
			continue
		}
		for _, st := range flow.Body.Statements {
			var c ir.Call
			switch s := st.(type) {
			case ir.CallStmt:
				c = s.Call
			case ir.ValStmt:
				ce, ok := s.Expr.(ir.CallExpr)
				if !ok {
					continue
				}
				c = ce.Call
			default:
				continue
			}
			oc, ok := c.Callee.(ir.OpCallee)
			if !ok {
				continue
			}
			if op, ok := ir.As[ir.Op](g.p.Lookup(oc.Op)); ok {
				byName[op.Name] = op
			}
		}
	}
	names := make([]string, 0, len(byName))
	for n := range byName {
		names = append(names, n)
	}
	slices.Sort(names)
	out := make([]*ir.Op, len(names))
	for i, n := range names {
		out[i] = byName[n]
	}
	return out
}

func applications(d []ir.Application, decorator string) []ir.Application {
	var out []ir.Application
	for _, a := range d {
		if a.Decorator == decorator {
			out = append(out, a)
		}
	}
	return out
}

func has(d []ir.Application, decorator string) bool { return len(applications(d, decorator)) > 0 }

func argOf(a ir.Application, param string) ir.ArgValue {
	for _, arg := range a.Args {
		if arg.Param == param {
			return arg.Value
		}
	}
	return nil
}

func stringArg(a ir.Application, param string) (string, bool) {
	if l, ok := argOf(a, param).(ir.LiteralValue); ok {
		if s, ok := l.Literal.(ir.StringLiteral); ok {
			return s.Value, true
		}
	}
	return "", false
}

func namespaceOf(fqn string) string { return fqn[:strings.LastIndex(fqn, ".")] }
