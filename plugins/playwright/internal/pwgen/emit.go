package pwgen

import (
	"fmt"
	"slices"
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/playwright/e2eapp"
)

// 診断コード（PLAYWRIGHT_REQ6・7・9〜14・16〜18）。
const (
	codeCallActor   = "PLAYWRIGHT_REQ6"  // フローの操作の op の呼び出しに @prd.by がない
	codeExample     = "PLAYWRIGHT_REQ7"  // 同じアクターの @e2e.example が二つ以上の model にある
	codeFlowExport  = "PLAYWRIGHT_REQ9"  // フローに export がない
	codeFlowShape   = "PLAYWRIGHT_REQ10" // フローが本体を持たないか never を返す
	codeFlowCalls   = "PLAYWRIGHT_REQ11" // フローが操作の op でないものを呼ぶ
	codeFlowHome    = "PLAYWRIGHT_REQ12" // フローを持つ名前空間に操作の op がある
	codeFlowBy      = "PLAYWRIGHT_REQ13" // @prd.by のアクターが、呼んだ op の @prd.usecase.of にない
	codeWithExample = "PLAYWRIGHT_REQ14" // @e2e.with の呼び出しのアクターに @e2e.example がない
	codeSeedTable   = "PLAYWRIGHT_REQ16" // @e2e.seed の model の表の状態が、ちょうど一つでない
	codeSeedSqlite  = "PLAYWRIGHT_REQ17" // 行を入れる名前空間の型の定義元の単位に ts-sqlite がない
	codeBefore      = "PLAYWRIGHT_REQ18" // @e2e.before の先が N のフローでないか、輪になる
	codeNames       = "PLAYWRIGHT_REQ21" // ユースケースの名前か、アクターのフィクスチャの名前が当たる
	codeDriver      = "PLAYWRIGHT_REQ22" // アプリのドライバが U にない
	codeInternal    = "PLAYWRIGHT-INTERNAL"
)

// 読むデコレータの FQN。
const (
	businessFlow = "prd.business.flow"
	usecaseOf    = "prd.usecase.of"
	prdBy        = "prd.by"
	e2eExample   = "e2e.example"
	e2eWith      = "e2e.with"
	e2eExpect    = "e2e.expect"
	e2eReset     = "e2e.reset"
	e2eBefore    = "e2e.before"
)

// Output は、出力 (U, N) の生成結果（Errors があれば Files は空）。
type Output struct {
	Files  []plugin.File
	Errors []plugin.Diagnostic
}

// Emit は、view の名前空間のフローから、Playwright のテスト一式とテストの対応表を出す。
func Emit(view *ir.View) (*Output, error) {
	ns := view.Program.Namespace(view.Viewer)
	if ns == nil {
		return nil, fmt.Errorf("View に、名前空間 %s の Program がない", view.Viewer)
	}
	g := &generator{view: view, p: &view.Program, ns: ns, examples: map[string]*example{}}
	flows := g.flows()
	if len(flows) == 0 {
		return &Output{Errors: g.errs}, nil
	}
	g.collectExamples()
	seeds, err := g.collectSeeds()
	if err != nil {
		return nil, err
	}
	for _, f := range flows {
		if has(f.Decorators, e2eReset) {
			g.seeds = seeds
			break
		}
	}
	steps := g.steps(flows)
	befores := g.befores(flows)
	apps := e2eapp.Of(view)
	g.checkNames(steps, flows)
	g.checkDrivers(apps)
	if len(g.errs) > 0 {
		return &Output{Errors: g.errs}, nil
	}
	files, tests, err := g.render(steps, befores, apps)
	if err != nil {
		return nil, err
	}
	if len(g.errs) > 0 {
		return &Output{Errors: g.errs}, nil
	}
	return &Output{Files: append(files, sdk.TestMapFile(view.Config.Dir, TranspilerName, tests))}, nil
}

type generator struct {
	view *ir.View
	p    *ir.Program
	ns   *ir.Namespace

	examples map[string]*example // アクターの FQN → @e2e.example
	seeds    []*seedsOf

	errs []plugin.Diagnostic
	seen map[string]bool
}

// example は、アクターの初めの値: 付けた model と、レコード。
type example struct {
	model  string
	record ir.ArgValue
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

// flows は、単位の対象のフローを宣言順に集め、PLAYWRIGHT_REQ9・10・12 を検査する。
func (g *generator) flows() []*ir.Op {
	files := map[string]bool{}
	for _, f := range g.view.Files {
		files[f] = true
	}
	var flows []*ir.Op
	for _, d := range g.ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok || !files[op.Span.File] || !has(op.Decorators, businessFlow) {
			continue
		}
		flows = append(flows, op)
		if !op.Exported {
			g.errorf(codeFlowExport, op.Name, "op %s に @%s が付いているが、export がない", op.Name, businessFlow)
		}
		switch {
		case ir.IsNever(op.Returns):
			g.errorf(codeFlowShape, op.Name, "フローの op %s が、never を返す（正常に終わる道がない）", op.Name)
		case op.Body == nil:
			g.errorf(codeFlowShape, op.Name, "フローの op %s が、本体を持たない（フローは、操作の op を、順に呼ぶ配線）", op.Name)
		}
	}
	if len(flows) == 0 {
		return nil
	}
	for _, d := range g.ns.Decls {
		if op, ok := ir.As[ir.Op](d); ok && has(op.Decorators, usecaseOf) {
			g.errorf(codeFlowHome, op.Name, "op %s に @%s が付いているが、名前空間 %s は、フロー（%s）を持つ（操作の op は、別の名前空間に置く）",
				op.Name, usecaseOf, g.view.Viewer, flows[0].Name)
		}
	}
	return flows
}

// collectExamples は、すべての model の @e2e.example を、アクターごとに集め、PLAYWRIGHT_REQ7 を検査する。
func (g *generator) collectExamples() {
	names := make([]string, 0, len(g.p.Namespaces))
	for i := range g.p.Namespaces {
		names = append(names, g.p.Namespaces[i].Name)
	}
	sort.Strings(names)
	for _, n := range names {
		for _, d := range g.p.Namespace(n).Decls {
			m, ok := ir.As[ir.Model](d)
			if !ok {
				continue
			}
			for _, a := range applications(m.Decorators, e2eExample) {
				actor, record := argOf(a, "actor"), argOf(a, "params")
				cv, ok := actor.(ir.CaseValue)
				if !ok {
					continue
				}
				key := cv.Classify + "." + cv.Case
				if prev, dup := g.examples[key]; dup {
					if prev.model != m.Name {
						g.errorf(codeExample, m.Name, "アクター %s の @%s が、model %s と %s の二つにある", key, e2eExample, prev.model, m.Name)
					}
					continue
				}
				if _, err := jsonOf(record); err != nil {
					g.errorf(codeInternal, m.Name, "まだ実装していない: @%s の値の %v", e2eExample, err)
				}
				g.examples[key] = &example{model: m.Name, record: record}
			}
		}
	}
}

func argOf(a ir.Application, param string) ir.ArgValue {
	for _, arg := range a.Args {
		if arg.Param == param {
			return arg.Value
		}
	}
	return nil
}

func caseValues(v ir.ArgValue) []ir.CaseValue {
	switch x := v.(type) {
	case ir.CaseValue:
		return []ir.CaseValue{x}
	case ir.ListValue:
		var out []ir.CaseValue
		for _, item := range x.Items {
			out = append(out, caseValues(item)...)
		}
		return out
	}
	return nil
}

func actorsOf(d []ir.Application, decorator string) []string {
	var out []string
	for _, a := range applications(d, decorator) {
		for _, arg := range a.Args {
			for _, c := range caseValues(arg.Value) {
				if k := c.Classify + "." + c.Case; !slices.Contains(out, k) {
					out = append(out, k)
				}
			}
		}
	}
	return out
}
