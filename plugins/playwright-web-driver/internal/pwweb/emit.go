package pwweb

import (
	"fmt"
	"slices"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/playwright/e2eapp"
)

// 診断コード（PLAYWRIGHTWEB_REQ4〜6・8）。
const (
	codeLocator  = "PLAYWRIGHTWEB_REQ4" // 一歩が使う要素の見分け方が一つでない
	codeWithin   = "PLAYWRIGHTWEB_REQ5" // @html.within が輪になる
	codeOutside  = "PLAYWRIGHTWEB_REQ6" // 絞り込みの中の要素が、入れ物の中にない
	codeExpect   = "PLAYWRIGHTWEB_REQ8" // @e2e.expect のケースの確かめ方がない
	codeInternal = "PLAYWRIGHTWEB-INTERNAL"
)

// 読むデコレータの FQN。
const (
	businessFlow = "prd.business.flow"
	usecaseOf    = "prd.usecase.of"
	onClick      = "ui.onClick"
	onSubmit     = "ui.onSubmit"
	onLoad       = "ui.onLoad"
	onOpen       = "browser.onOpen"
	browserAt    = "browser.at"
	browserPage  = "browser.page"
	within       = "html.within"
	valueOf      = "html.valueOf"
	e2eParam     = "e2e.param"
	locateIn     = "ui.locateIn"
	uiAt         = "ui.at"
	browserPath  = "browser.path"
	browserQuery = "browser.query"
	e2eExpect    = "e2e.expect"
	e2eUpdate    = "e2e.updateActorParams"
	uiSimulate   = "ui.simulate"
	uiRender     = "ui.render"
	uiRenderWith = "ui.renderWith"
)

// unsupportedEntries は、一歩を出さずに断る入口。
var unsupportedEntries = []string{"ui.onInput", "ui.onChange", "browser.onBeforeLeave"}

// Output は、出力 (U, N) の生成結果（Errors があれば Files は空）。
type Output struct {
	Files  []plugin.File
	Errors []plugin.Diagnostic
}

// step は、一歩の中身（PLAYWRIGHTWEB_REQ2）。式は、TypeScript の式。
type step struct {
	op      string
	params  []ir.OpParam
	url     string // 移る先の URL の式。移らなければ空
	inputs  []input
	scope   string // 絞った入れ物 $in の Locator の式。絞らなければ空
	trigger string // onClick か onSubmit。押さなければ空
	target  string // 押す要素の Locator の式
	checks  []check
	els     []string
}

// check は、@e2e.expect のケース一つの確かめ方（PLAYWRIGHTWEB_REQ7）。
type check struct {
	key     string // ケースの FQN
	visible []string
	hidden  []string
}

type input struct {
	element string
	param   string
	update  string // @e2e.updateActorParams の項目。なければ空
}

type generator struct {
	unit     *ir.View
	p        *ir.Program
	errs     []plugin.Diagnostic
	seen     map[string]bool
	locators map[string]string // 要素の FQN → Locator の式
	finders  map[string]string // 要素の FQN → 自分の見分け方の呼び出し
	withins  map[string]string // 要素の FQN → @html.within の先
	use      map[string]bool   // 使う補う関数
	expects  map[string][]expectAt
}

// expectAt は、フローが op の呼び出しに付けた @e2e.expect のケース一つ。
type expectAt struct {
	flow string
	c    ir.CaseValue
}

// Emit は、view の名前空間のフローが使うアプリのうち、画面の入口を持つものごとに、接続と一歩の中身を出す（PLAYWRIGHTWEB_REQ1）。
func Emit(view *ir.View) (*Output, error) {
	ns := view.Program.Namespace(view.Viewer)
	if ns == nil {
		return nil, fmt.Errorf("View に、名前空間 %s の Program がない", view.Viewer)
	}
	out := &Output{}
	for _, app := range e2eapp.Of(view) {
		if !slices.Equal(app.Drivers, []string{e2eapp.WebDriver}) {
			continue
		}
		g := &generator{unit: view, p: &view.Program, locators: map[string]string{}, finders: map[string]string{}, withins: map[string]string{}, use: map[string]bool{}, expects: map[string][]expectAt{}}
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

// usecases は、単位の対象のフローの本体が呼ぶ操作の op（FQN の辞書順）。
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
			if op, ok := ir.As[ir.Op](g.p.Lookup(oc.Op)); ok && has(op.Decorators, usecaseOf) {
				byName[op.Name] = op
				for _, a := range applications(c.Decorators, e2eExpect) {
					for _, arg := range a.Args {
						for _, cv := range caseValues(arg.Value) {
							g.expects[op.Name] = append(g.expects[op.Name], expectAt{flow: flow.Name, c: cv})
						}
					}
				}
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
