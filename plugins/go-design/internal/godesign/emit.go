package godesign

import (
	"encoding/json"
	"errors"
	"fmt"
	"path"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// 診断コード（GODESIGN_REQ6〜12、warning は GODESIGN_REQ13 / GODESIGN_REQ14。TestErrorCodes で仕様と照合）。
const (
	codeFlowExport   = "GODESIGN_REQ6"  // @prd.business.flow の付いた op に export がない
	codeFlowShape    = "GODESIGN_REQ7"  // @prd.business.flow の付いた op が、本体を持たない（葉）、または never を返す
	codeFlowCalls    = "GODESIGN_REQ8"  // フローの op の配線が、操作の op（@prd.usecase.of の付いた op）でないものを呼ぶ
	codeFlowHome     = "GODESIGN_REQ9"  // フローを持つ名前空間に、@prd.usecase.of の付いた op がある
	codeOption       = "GODESIGN_REQ10" // [emit.options.go-design] に、知らないキーか、型の違う値か、要求の分類でない FQN がある
	codeTestName     = "GODESIGN_REQ11" // テストのパッケージに足す名前が、当たる、または Go の公開の名前にならない
	codeTestDir      = "GODESIGN_REQ12" // テストのパッケージのディレクトリが、同じ単位が出力する子の名前空間の出力先と重なる
	codeNothing      = "GODESIGN_REQ13" // warning: フローがなく、要求が一つもない単位
	codeUnreferenced = "GODESIGN_REQ14" // warning: どこからも指されていない要求
	codeFlowBy       = "GODESIGN_REQ15" // フローの呼び出しの @prd.by のアクターが、呼んだ op の @prd.usecase.of にない
)

// FileName はテストパッケージに出力するファイル名（GO_REQ2）。
const FileName = "design.go"

// 読むデコレータ FQN（actor は印のみのため読まない）。
const (
	businessFlow = "prd.business.flow"
	usecaseOf    = "prd.usecase.of"
	prdBy        = "prd.by"
	prdRef       = "prd.satisfies"
	prdRetired   = "prd.retired"
)

// options は [emit.options.go-design]（GODESIGN_REQ4）。
type options struct {
	Requirements []string `json:"requirements"`
}

// Output は出力 (U, N) の生成結果（Errors 非空時は Files / Warnings とも空）。
type Output struct {
	Files    []plugin.File
	Warnings []plugin.Warning
	Errors   []plugin.Diagnostic
}

// Emit はテストパッケージの design.go を生成する（GODESIGN_REQ2）。
func Emit(req *sdk.TranspileRequest) (*Output, error) {
	view := req.View
	if view == nil || view.Program.Namespace(view.Viewer) == nil {
		viewer := ""
		if view != nil {
			viewer = view.Viewer
		}
		return nil, fmt.Errorf("View に、名前空間 %s の Program がない", viewer)
	}
	g := &generator{view: view, p: &view.Program, ns: view.Program.Namespace(view.Viewer)}
	g.prepare()

	classes := g.requirementClasses(req)

	// module 未設定は基底が GO_REQ22 を返すためファイルは出さず診断・warning のみ返す
	layout, err := golang.LayoutOf(view)
	if err != nil && !errors.Is(err, golang.ErrNoModule) {
		return nil, fmt.Errorf("名前空間 %s の出力先 %q の import パスを求められない: %w", view.Viewer, view.Config.Dir, err)
	}
	g.layout = layout // module がなければ nil

	flows := g.flows()
	if len(flows) > 0 || len(classes) > 0 {
		g.checkTestNames(flows, classes)
		g.checkTestDir(flows, classes)
	}
	if len(g.errs) > 0 {
		return &Output{Errors: g.errs}, nil
	}
	if len(flows) == 0 && len(classes) == 0 {
		return &Output{Warnings: []plugin.Warning{{Code: ir.Opt(codeNothing), At: ir.Opt(view.Viewer),
			Message: fmt.Sprintf("名前空間 %s の単位の対象に @%s の付いた op がなく、[emit.options.%s] の requirements も空なので、%s を出さない",
				view.Viewer, businessFlow, TranspilerName, FileName)}}}, nil
	}
	var warnings []plugin.Warning
	requirements := 0
	for _, c := range classes {
		requirements += len(c.cases)
	}
	if len(flows) == 0 && requirements == 0 { // 並べた分類のケースが、どれも、なくした要求。ファイルは出す
		warnings = append(warnings, plugin.Warning{Code: ir.Opt(codeNothing), At: ir.Opt(view.Viewer),
			Message: fmt.Sprintf("名前空間 %s の単位の対象に @%s の付いた op がなく、[emit.options.%s] の requirements に並べた分類のケースが、どれも、なくした要求（@%s）なので、%s の Requirements にメソッドがない",
				view.Viewer, businessFlow, TranspilerName, prdRetired, FileName)})
	}
	for _, c := range classes {
		for i := range c.cases {
			if k := &c.cases[i]; len(k.designs) == 0 {
				warnings = append(warnings, plugin.Warning{Code: ir.Opt(codeUnreferenced), At: ir.Opt(c.decl.Name),
					Message: fmt.Sprintf("要求 %s は、どこからも指されていない（@%s で指す設計がない）", k.label, prdRef)})
			}
		}
	}
	if g.layout == nil {
		return &Output{Warnings: warnings}, nil
	}
	content, err := g.render(flows, classes)
	if err != nil {
		return nil, err
	}
	file := plugin.File{Path: path.Join(layout.TestDir, FileName), Content: content}
	tests, err := golang.TestMap(file.Path, file.Content)
	if err != nil {
		return nil, fmt.Errorf("テストの対応表を作れない（生成器の不具合）: %w", err)
	}
	return &Output{Files: []plugin.File{file, sdk.TestMapFile(layout.TestDir, TranspilerName, tests)}, Warnings: warnings}, nil
}

type generator struct {
	view   *ir.View
	p      *ir.Program
	ns     *ir.Namespace // N
	layout *golang.Layout

	files map[string]bool // 単位の対象のファイル（View.files）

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
	g.files = map[string]bool{}
	for _, f := range g.view.Files {
		g.files[f] = true
	}
}

func has(d ir.DeclBase, decorator string) bool {
	for i := range d.Decorators {
		if d.Decorators[i].Decorator == decorator {
			return true
		}
	}
	return false
}

type flow struct {
	op *ir.Op
}

func (f *flow) method() string { return golang.MethodName(f.op.Name) }

func (f *flow) hasValue() bool { return f.op.Returns != nil && !ir.IsNever(f.op.Returns) }

// fields は `<Op>FlowCase` の引数フィールド名を返す（Given / Then と衝突時は `_` 付与: GODESIGN_REQ3）。
func (f *flow) fields() []string {
	names := make([]string, len(f.op.Params))
	for i, p := range f.op.Params {
		names[i] = golang.FieldName(p.Name)
		switch names[i] {
		case "Given", "Then":
			names[i] += "_"
		}
	}
	return names
}

// flows は単位対象のフロー op を集め GODESIGN_REQ6〜GODESIGN_REQ9 を検査する（GODESIGN_REQ1）。
func (g *generator) flows() []flow {
	var flows []flow
	for _, d := range g.ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok || !g.files[op.Span.File] || !has(ir.Base(*op), businessFlow) {
			continue
		}
		flows = append(flows, flow{op: op})
		if !op.Exported {
			g.errorf(codeFlowExport, op.Name, "op %s に @%s が付いているが、export がない（走らせる側は、入口の Ops のメソッドとして、フローを呼ぶ）", op.Name, businessFlow)
		}
		switch {
		case ir.IsNever(op.Returns):
			g.errorf(codeFlowShape, op.Name, "フローの op %s が、never を返す（正常に終わる道がないので、E2E テストのケースを、書けない）", op.Name)
		case op.Body == nil:
			g.errorf(codeFlowShape, op.Name, "フローの op %s が、本体を持たない（フローは、操作の op を、順に呼ぶ配線）", op.Name)
		}
		if op.Body != nil {
			g.checkCalls(op)
		}
	}
	if len(flows) == 0 {
		return nil
	}
	// GODESIGN_REQ9 は単位対象外を含む N の全 op を対象とする
	for _, d := range g.ns.Decls {
		if op, ok := ir.As[ir.Op](d); ok && has(ir.Base(*op), usecaseOf) {
			g.errorf(codeFlowHome, op.Name, "op %s に @%s が付いているが、名前空間 %s は、フロー（%s）を持つ（操作の op は、フローとは、別の名前空間に置く）",
				op.Name, usecaseOf, g.view.Viewer, flows[0].op.Name)
		}
	}
	return flows
}

// checkCalls はフロー配線が @prd.usecase.of 付きの op 以外を呼んでいないか検査する（GODESIGN_REQ8）。
func (g *generator) checkCalls(op *ir.Op) {
	check := func(call ir.Call) {
		switch c := call.Callee.(type) {
		case ir.OpCallee:
			if callee, ok := ir.As[ir.Op](g.p.Lookup(c.Op)); ok && has(ir.Base(*callee), usecaseOf) {
				g.checkBy(op, c.Op, call.Decorators, ir.Base(*callee).Decorators)
				return
			}
			g.errorf(codeFlowCalls, op.Name, "フローの op %s が、op %s を呼ぶが、@%s が付いていない（フローが呼べるのは、操作の op だけ）", op.Name, c.Op, usecaseOf)
		case ir.ReadCallee:
			g.errorf(codeFlowCalls, op.Name, "フローの op %s が、read %s を呼ぶ（フローが呼べるのは、操作の op だけ）", op.Name, c.Read)
		case ir.EffectCallee:
			g.errorf(codeFlowCalls, op.Name, "フローの op %s が、効果 %s を呼ぶ（フローが呼べるのは、操作の op だけ）", op.Name, c.String())
		}
	}
	ir.WalkStatements(op.Body.Statements, func(st ir.Statement) {
		expr, ok := ir.StatementExpr(st)
		if !ok {
			return
		}
		switch e := expr.(type) {
		case ir.CallExpr:
			check(e.Call)
		case ir.MatchExpr:
			for _, arm := range e.Match.Arms {
				if body, ok := arm.Body.(ir.CallExpr); ok {
					check(body.Call)
				}
			}
		}
	})
}

type class struct {
	decl  *ir.Classify
	cases []requirement
}

type requirement struct {
	method  string
	label   string
	doc     *ir.Doc
	designs []string
}

// requirementClasses はオプション requirements を解析して要求分類一覧を返す（GODESIGN_REQ4 / GODESIGN_REQ10）。
func (g *generator) requirementClasses(req *sdk.TranspileRequest) []class {
	var opts options
	index := int(g.view.Config.Index)
	unknown, err := sdk.Options(req, &opts)
	if err != nil {
		opts = options{}
		value, _ := json.Marshal(g.view.Config.Options[TranspilerName]["requirements"])
		g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] の requirements の値 %s が、文字列の配列でない", index, TranspilerName, value)
	}
	for _, key := range unknown {
		g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] に、知らないキー %s がある（あるのは requirements）", index, TranspilerName, key)
	}
	designs := g.designs()
	var classes []class
	listed := map[string]bool{}
	for _, fqn := range opts.Requirements {
		if listed[fqn] {
			g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] の requirements に、%s が二度ある", index, TranspilerName, fqn)
			continue
		}
		listed[fqn] = true
		c, ok := ir.As[ir.Classify](g.p.Lookup(fqn))
		switch {
		case g.p.Lookup(fqn) == nil:
			g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] の requirements の %s という宣言がない（書くのは、要求の分類の FQN）", index, TranspilerName, fqn)
			continue
		case !ok:
			g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] の requirements の %s は、分類でない（書くのは、要求の分類の FQN）", index, TranspilerName, fqn)
			continue
		case !c.IsSubjectless():
			g.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.%s] の requirements の分類 %s は、対象を持つ（要求の分類は、対象のない分類: classify … of never）", index, TranspilerName, fqn)
			continue
		}
		cl := class{decl: c}
		for i := range c.Cases {
			k := &c.Cases[i]
			if retired(k) {
				continue // なくした要求は、口を持たず、warning にもならない（Requirement.GODESIGN_REQ4、GODESIGN_REQ14）
			}
			label := c.Name + "." + k.Name
			cl.cases = append(cl.cases, requirement{method: golang.Capitalize(k.Name), label: label, doc: k.Description, designs: designs[label]})
		}
		classes = append(classes, cl)
	}
	return classes
}

func retired(k *ir.ClassifyCase) bool {
	for i := range k.Decorators {
		if k.Decorators[i].Decorator == prdRetired {
			return true
		}
	}
	return false
}

// designs は全仕様から要求名 → `@prd.satisfies` で指す設計 FQN 一覧を収集する（GODESIGN_REQ5）。
func (g *generator) designs() map[string][]string {
	namespaces := make([]*ir.Namespace, 0, len(g.p.Namespaces))
	for i := range g.p.Namespaces {
		namespaces = append(namespaces, &g.p.Namespaces[i])
	}
	sort.SliceStable(namespaces, func(i, j int) bool { return namespaces[i].Name < namespaces[j].Name })
	out := map[string][]string{}
	collect := func(name string, decos []ir.Application) {
		pointed := map[string]bool{}
		for i := range decos {
			app := &decos[i]
			if app.Decorator != prdRef {
				continue
			}
			for _, arg := range app.Args {
				for _, c := range caseValues(arg.Value) {
					label := c.Classify + "." + c.Case
					if !pointed[label] {
						pointed[label] = true
						out[label] = append(out[label], name)
					}
				}
			}
		}
	}
	for _, ns := range namespaces {
		for _, d := range ns.Decls {
			if d == nil {
				continue
			}
			base := ir.Base(d)
			collect(base.Name, base.Decorators)
			if m, ok := ir.As[ir.Model](d); ok {
				for i := range m.Fields {
					collect(base.Name+"."+m.Fields[i].Name, m.Fields[i].Decorators)
				}
			}
			if c, ok := ir.As[ir.Classify](d); ok {
				for i := range c.Cases {
					collect(base.Name+"."+c.Cases[i].Name, c.Cases[i].Decorators)
				}
			}
		}
	}
	return out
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

// テストパッケージに足す固定公開識別子（GODESIGN_REQ2）。
const (
	flowCaseSuffix   = "FlowCase"
	flowCasesName    = "FlowCases"       // フローのケースのまとめ
	runFlowsName     = "RunFlows"        // フローを走らせる関数
	requirementsName = "Requirements"    // 要求ごとの、テストの入れ物
	runReqsName      = "RunRequirements" // 要求の入れ物を走らせる関数
)

// checkTestNames はテストパッケージの公開識別子衝突・`_` 始まりを検査する（GODESIGN_REQ11）。
func (g *generator) checkTestNames(flows []flow, classes []class) {
	type owner struct{ what, decl string }
	taken := map[string]owner{}
	for _, n := range golang.PublicTestNames(g.view) {
		if _, dup := taken[n.Name]; !dup {
			taken[n.Name] = owner{"基底 go の、" + n.What, n.Decl}
		}
	}
	add := func(name, what, decl string) {
		prev, dup := taken[name]
		if !dup {
			taken[name] = owner{what, decl}
			return
		}
		at := decl
		if at == "" {
			at = prev.decl
		}
		g.errorf(codeTestName, at, "%s が、%s と当たる（どちらも、テストのパッケージの名前 %s。直すのは仕様の名前）", what, prev.what, name)
	}
	if len(flows) > 0 {
		add(flowCasesName, TranspilerName+" の、フローのケースのまとめ "+flowCasesName, "")
		add(runFlowsName, TranspilerName+" の、フローを走らせる "+runFlowsName, "")
	}
	for i := range flows {
		f := &flows[i]
		if strings.HasPrefix(short(f.op.Name), "_") {
			g.errorf(codeTestName, f.op.Name, "フローの op %s の名前が、_ で始まる（Go の公開の名前にならず、口を、別のパッケージから満たせない）", f.op.Name)
			continue
		}
		name := f.method() + flowCaseSuffix
		add(name, TranspilerName+" の、フロー "+f.op.Name+" のケース "+name, f.op.Name)
		// 引数同士の衝突は通常 RES_REQ12 で前段拒否済み
		fields := map[string]string{"Given": "今の状態の用意 Given", "Then": "足りない確かめ Then"}
		for j, field := range f.fields() {
			what := "引数 " + f.op.Params[j].Name
			if prev, dup := fields[field]; dup {
				g.errorf(codeTestName, f.op.Name, "フロー %s のケース %s の、%s のフィールド %s が、%s と当たる（直すのは仕様の名前）", f.op.Name, name, what, field, prev)
				continue
			}
			fields[field] = what
		}
	}
	if len(classes) > 0 {
		add(requirementsName, TranspilerName+" の、要求ごとの、テストの入れ物 "+requirementsName, "")
		add(runReqsName, TranspilerName+" の、要求の入れ物を走らせる "+runReqsName, "")
	}
	methods := map[string]string{}
	for _, c := range classes {
		for i := range c.cases {
			k := &c.cases[i]
			if strings.HasPrefix(k.method, "_") {
				g.errorf(codeTestName, c.decl.Name, "要求 %s のケースの名前が、_ で始まる（Go の公開の名前にならず、口を、別のパッケージから満たせない）", k.label)
				continue
			}
			if prev, dup := methods[k.method]; dup {
				g.errorf(codeTestName, c.decl.Name, "要求 %s の入れ物 %s が、要求 %s の入れ物と当たる（どちらも、%s のメソッド %s。直すのは仕様の名前）",
					k.label, k.method, prev, requirementsName, k.method)
				continue
			}
			methods[k.method] = k.label
		}
	}
}

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

// checkTestDir はテストパッケージのディレクトリ衝突を検査する（基底が GO_REQ18 を出す出力では重複報告しない: GODESIGN_REQ12）。
func (g *generator) checkTestDir(flows []flow, classes []class) {
	if g.layout == nil || len(golang.PublicTestNames(g.view)) > 0 {
		return
	}
	child := g.view.Viewer + "." + g.layout.TestName
	for _, c := range g.view.Namespaces[child] {
		if int(c.Index) != int(g.view.Config.Index) {
			continue
		}
		var at string
		if len(flows) > 0 {
			at = flows[0].op.Name
		} else {
			at = classes[0].decl.Name
		}
		g.errorf(codeTestDir, at, "名前空間 %s は、E2E テストの口と、要求の入れ物の口を、テストのパッケージ %s に置くが、同じ単位（%d 番目の [[emit]]）が出力する子の名前空間 %s の出力先と重なる",
			g.view.Viewer, g.layout.TestDir, int(c.Index), child)
		return
	}
}
