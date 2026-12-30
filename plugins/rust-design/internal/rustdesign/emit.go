package rustdesign

import (
	"encoding/json"
	"fmt"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

// 診断コード（RUSTDESIGN_REQ5〜6 / RUSTDESIGN_REQ11〜14 / RUSTDESIGN_REQ16、warning は RUSTDESIGN_REQ8〜9。TestErrorCodes で仕様と照合）。
const (
	codeOption       = "RUSTDESIGN_REQ5"  // [emit.options.rust-design] に、知らないキーか、型の違う値か、要求の分類でない FQN がある
	codeMethod       = "RUSTDESIGN_REQ6"  // Requirements のメソッドの名前が、語を持たないか、当たる
	codeNothing      = "RUSTDESIGN_REQ8"  // warning: フローがなく、要求が一つもない単位
	codeUnreferenced = "RUSTDESIGN_REQ9"  // warning: どこからも指されていない要求
	codeFlowExport   = "RUSTDESIGN_REQ11" // フローに export がない
	codeFlowShape    = "RUSTDESIGN_REQ12" // フローが、本体を持たない（葉）、または never を返す
	codeFlowCalls    = "RUSTDESIGN_REQ13" // フローの配線が、操作の op（@prd.usecase.of の付いた op）でないものを呼ぶ
	codeFlowHome     = "RUSTDESIGN_REQ14" // フローを持つ名前空間に、@prd.usecase.of の付いた op がある
	codeFlowBy       = "RUSTDESIGN_REQ16" // フローの呼び出しの @prd.by のアクターが、呼んだ op の @prd.usecase.of にない
)

const (
	businessFlow = "prd.business.flow"
	usecaseOf    = "prd.usecase.of"
	prdBy        = "prd.by"
	prdRef       = "prd.satisfies"
	prdRetired   = "prd.retired"
)

// options は [emit.options.rust-design]（RUSTDESIGN_REQ1）。
type options struct {
	Requirements []string `json:"requirements"`
}

// Output は出力 (U, N) の生成結果（Errors 非空時は Files / Warnings とも空）。
type Output struct {
	Files    []plugin.File
	Warnings []plugin.Warning
	Errors   []plugin.Diagnostic
}

// Emit は rust_design.rs とテスト対応表を生成する（配置エラー時はファイルなしで診断・warning のみ返す: RUSTDESIGN_REQ2）。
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

	classes := g.requirementClasses(req) // RUSTDESIGN_REQ5
	g.checkMethods(classes)              // RUSTDESIGN_REQ6
	flows := g.flows()                   // フローの診断も、ここで出す
	if len(g.errs) > 0 {
		return &Output{Errors: g.errs}, nil
	}

	var warnings []plugin.Warning
	n := 0
	for _, c := range classes {
		n += len(c.cases)
	}
	if n == 0 && len(flows) == 0 { // RUSTDESIGN_REQ8
		why := "requirements が空"
		if len(classes) > 0 {
			why = "requirements に並べた分類のケースが、どれも、なくした要求（@" + prdRetired + "）"
		}
		warnings = append(warnings, plugin.Warning{Code: ir.Opt(codeNothing), At: ir.Opt(view.Viewer),
			Message: fmt.Sprintf("[emit.options.%s] の %sなので、名前空間 %s の %s は、ヘッダの一行だけ（要求の、テストの入れ物の口がない）",
				TranspilerName, why, view.Viewer, rustlang.PiggybackModule(TranspilerName)+".rs")})
	}
	for _, c := range classes { // RUSTDESIGN_REQ9
		for i := range c.cases {
			if k := &c.cases[i]; len(k.designs) == 0 {
				warnings = append(warnings, plugin.Warning{Code: ir.Opt(codeUnreferenced), At: ir.Opt(c.decl.Name),
					Message: fmt.Sprintf("要求 %s は、どこからも指されていない（@%s で指す設計がない）", k.label, prdRef)})
			}
		}
	}

	// 配置エラーは基底が RUST_REQ17 / RUST_REQ20 を返すため重ね報告しない
	layout, err := rustlang.LayoutOf(view)
	if err != nil {
		if len(rustlang.Errors(err)) == 0 {
			return nil, fmt.Errorf("名前空間 %s の出力の置き場を求められない: %w", view.Viewer, err)
		}
		return &Output{Warnings: warnings}, nil
	}
	var flowPart string
	if len(flows) > 0 {
		if flowPart, err = renderFlows(view, layout, flows); err != nil {
			return nil, fmt.Errorf("フローの口の型を書けない（生成器の不具合）: %w", err)
		}
	}
	source := plugin.File{Path: layout.PiggybackFile(TranspilerName), Content: render(flowPart, classes, n)}
	files := []plugin.File{source}
	if n > 0 || len(flows) > 0 {
		tests, err := rustlang.TestMap(source.Path, source.Content)
		if err != nil {
			return nil, fmt.Errorf("テストの対応表を作れない（生成器の不具合）: %w", err)
		}
		files = append(files, sdk.TestMapFile(layout.Dir, TranspilerName, tests))
	}
	return &Output{Files: files, Warnings: warnings}, nil
}

type generator struct {
	view *ir.View
	p    *ir.Program
	ns   *ir.Namespace // N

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

// requirementClasses はオプション requirements を解析して要求分類一覧を返す（RUSTDESIGN_REQ1 / RUSTDESIGN_REQ5）。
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
				continue // なくした要求は、口を持たず、warning にもならない（Requirement.RUSTDESIGN_REQ1）
			}
			label := c.Name + "." + k.Name
			cl.cases = append(cl.cases, requirement{method: rustlang.Ident(k.Name), label: label, doc: k.Description, designs: designs[label]})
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

// designs は全仕様から要求名 → `@prd.satisfies` で指す設計 FQN 一覧を収集する（RUSTDESIGN_REQ4）。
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

// checkMethods は Requirements メソッド名の空語・衝突を検査する（RUSTDESIGN_REQ6）。
func (g *generator) checkMethods(classes []class) {
	methods := map[string]string{}
	for _, c := range classes {
		for i := range c.cases {
			k := &c.cases[i]
			if k.method == "" {
				g.errorf(codeMethod, c.decl.Name, "要求 %s の名前は、関数の形にすると語を持たず、Requirements のメソッドの名前にならない（直すのは仕様の名前）", k.label)
				continue
			}
			if prev, dup := methods[k.method]; dup {
				g.errorf(codeMethod, c.decl.Name, "要求 %s の入れ物 %s が、要求 %s の入れ物と当たる（どちらも、Requirements のメソッド %s。直すのは仕様の名前）",
					k.label, k.method, prev, k.method)
				continue
			}
			methods[k.method] = k.label
		}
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

func (f *flow) name() string { return f.op.Name[strings.LastIndex(f.op.Name, ".")+1:] }

func (f *flow) method() string { return rustlang.Ident(f.name()) }
