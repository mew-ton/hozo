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

// エラーコード: 仕様（plugins/rust-design/spec/rust-design.hozo）の、断る要求と、warning で知らせる要求のケースの名前。条件の持ち主は、その要求。
// warning のコード（RUSTDESIGN_REQ8、RUSTDESIGN_REQ9）は、応答の warnings の要素の code で返す。返してよいコードが、仕様の例外（デコレータ error）の
// 指す要求と、ちょうど同じであることは、golden_test.go の TestErrorCodes が確かめる。
const (
	codeOption       = "RUSTDESIGN_REQ5"  // [emit.options.rust-design] に、知らないキーか、型の違う値か、要求の分類でない FQN がある
	codeMethod       = "RUSTDESIGN_REQ6"  // Requirements のメソッドの名前が、語を持たないか、当たる
	codeNothing      = "RUSTDESIGN_REQ8"  // warning: フローがなく、要求が一つもない単位
	codeUnreferenced = "RUSTDESIGN_REQ9"  // warning: どこからも指されていない要求
	codeFlowExport   = "RUSTDESIGN_REQ11" // フローに export がない
	codeFlowShape    = "RUSTDESIGN_REQ12" // フローが、本体を持たない（葉）、または never を返す
	codeFlowCalls    = "RUSTDESIGN_REQ13" // フローの配線が、操作の op（@prd.usecase.of の付いた op）でないものを呼ぶ
	codeFlowHome     = "RUSTDESIGN_REQ14" // フローを持つ名前空間に、@prd.usecase.of の付いた op がある
	codeFlowCase     = "RUSTDESIGN_REQ15" // 二つのフローの <Op>FlowCase が、同じ名前になる
)

// 読む語彙（plugins/rust-design/hozo-plugin.toml の interprets）。
const (
	businessFlow = "prd.business.flow"
	usecaseOf    = "prd.usecase.of"
	prdRef       = "prd.ref"
	prdRetired   = "prd.retired"
)

// options は [emit.options.rust-design]（Requirement.RUSTDESIGN_REQ1（対象））。
type options struct {
	// Requirements は、要求の分類の FQN（書かれた順）。
	Requirements []string `json:"requirements"`
}

// Output は、一つの出力 (U, N) についての応答の中身。Errors が一つでもあれば、Files も Warnings も空。
type Output struct {
	Files    []plugin.File
	Warnings []plugin.Warning
	Errors   []plugin.Diagnostic
}

// Emit は、要求の View の出力 (U, N) の rust_design.rs と、テストの対応表を作る（Requirement.RUSTDESIGN_REQ2（出力））。読むのは、要求の View だけ
// （ファイルも、環境変数も、読まない）。診断があれば、ファイルも warning も返さない。出力の置き場を求められなければ（基底が RUST_REQ17、
// RUST_REQ20 で断る設定）、ファイルを返さず、置き場によらない診断と warning だけを返す。
// 戻り値の error は、利用者の仕様の誤りでないもの（View が欠けている、出したテキストからテストの対応表を作れない）。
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
	flows := g.flows()                   // RUSTDESIGN_REQ11〜RUSTDESIGN_REQ15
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

	// 置き場。求められなければ、基底が RUST_REQ17、RUST_REQ20 を返すので、重ねて返さない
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

// generator は一つの出力 (U, N) の検査の状態。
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

// class は、要求の分類一つ（オプション requirements の項目）と、そのケース（宣言順。なくした要求を除く）。
type class struct {
	decl  *ir.Classify
	cases []requirement
}

// requirement は、要求一つ: 要求の分類のケース。
type requirement struct {
	// method は、Requirements のメソッドの名前: ケースの名前の関数の形（rustlang.Ident。決まりは plugins/rust/spec/rust.hozo の Requirement.RUST_REQ3）。
	method string
	// label は、要求の名前（<分類の FQN>.<ケース>）。テストの名前でもある。
	label string
	doc   *ir.Doc
	// designs は、この要求を指している設計の FQN。名前空間の FQN の辞書順、その中は宣言順。
	designs []string
}

// requirementClasses は、オプション requirements を読み、要求の分類と、そのケースと、指している設計を返す（Requirement.RUSTDESIGN_REQ1（対象））。
// 断る設定（Requirement.RUSTDESIGN_REQ5）を集める。
func (g *generator) requirementClasses(req *sdk.TranspileRequest) []class {
	var opts options
	index := int(g.view.Config.Index)
	unknown, err := sdk.Options(req, &opts)
	if err != nil {
		// オプションは requirements だけなので、型の違う値は、その値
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

// retired は、ケース k が、なくした要求か: 印 prd.retired が付いている（plugins/design/spec/prd.hozo）。
func retired(k *ir.ClassifyCase) bool {
	for i := range k.Decorators {
		if k.Decorators[i].Decorator == prdRetired {
			return true
		}
	}
	return false
}

// designs は、要求の名前（<分類の FQN>.<ケース>）→ それを指している設計（@prd.ref の引数に、その要求を持つ宣言の FQN）。仕様の全体から
// 集める。並びは、名前空間の FQN の辞書順、その中は宣言順。同じ宣言は、一度だけ（Requirement.RUSTDESIGN_REQ4（指している設計））。
func (g *generator) designs() map[string][]string {
	namespaces := make([]*ir.Namespace, 0, len(g.p.Namespaces))
	for i := range g.p.Namespaces {
		namespaces = append(namespaces, &g.p.Namespaces[i])
	}
	sort.SliceStable(namespaces, func(i, j int) bool { return namespaces[i].Name < namespaces[j].Name })
	out := map[string][]string{}
	for _, ns := range namespaces {
		for _, d := range ns.Decls {
			if d == nil {
				continue
			}
			base := ir.Base(d)
			pointed := map[string]bool{}
			for i := range base.Decorators {
				app := &base.Decorators[i]
				if app.Decorator != prdRef {
					continue
				}
				for _, arg := range app.Args {
					for _, c := range caseValues(arg.Value) {
						label := c.Classify + "." + c.Case
						if !pointed[label] {
							pointed[label] = true
							out[label] = append(out[label], base.Name)
						}
					}
				}
			}
		}
	}
	return out
}

// caseValues は、デコレータの引数の値 v が指す、分類のケース（列の中のものも）。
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

// checkMethods は RUSTDESIGN_REQ6: Requirements のメソッドの名前が、語を持たない（位置は、その要求の分類）か、ほかの要求のメソッドの名前と
// 当たる（位置は、後に並んだ要求の分類）。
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

// has は、宣言 d に、デコレータ decorator が付いているか。
func has(d ir.DeclBase, decorator string) bool {
	for i := range d.Decorators {
		if d.Decorators[i].Decorator == decorator {
			return true
		}
	}
	return false
}

// flow は、フロー一つ: @prd.business.flow の付いた、単位の対象の op。
type flow struct {
	op *ir.Op
}

// name は、op の名前（FQN の最後のセグメント）。
func (f *flow) name() string { return f.op.Name[strings.LastIndex(f.op.Name, ".")+1:] }

// method は、FlowCases のメソッドの名前: フローの Ops のメソッドの名前（rustlang.Ident）。
func (f *flow) method() string { return rustlang.Ident(f.name()) }

// caseType は、<Op>FlowCase の名前（<Op> は、op 名の型の形）。
func (f *flow) caseType() string { return rustlang.TypeForm(f.name()) + "FlowCase" }

// hasValue は、フローが、値を返すか（never を返すフローは、RUSTDESIGN_REQ12 が断る）。
func (f *flow) hasValue() bool { return f.op.Returns != nil && !ir.IsNever(f.op.Returns) }

// fields は、<Op>FlowCase の、フローの引数のフィールドの名前（Op.params の順）: Ops のメソッドの引数の名前。given か then と当たれば、
// 当たらなくなるまで、末尾に _（Requirement.RUSTDESIGN_REQ10（E2E テストの口））。
func (f *flow) fields() []string {
	names := make([]string, len(f.op.Params))
	for i, p := range f.op.Params {
		names[i] = rustlang.Ident(p.Name)
		for names[i] == "given" || names[i] == "then" {
			names[i] += "_"
		}
	}
	return names
}

// flows は、N の単位の対象の op を宣言順に見て、フローを集め（約束 prd.contracts.FlowTests.Flows）、診断（RUSTDESIGN_REQ11〜RUSTDESIGN_REQ15）を
// 集める。
func (g *generator) flows() []flow {
	files := map[string]bool{}
	for _, f := range g.view.Files {
		files[f] = true
	}
	var flows []flow
	types := map[string]string{} // <Op>FlowCase → それを持つフロー
	for _, d := range g.ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok || !files[op.Span.File] || !has(ir.Base(*op), businessFlow) {
			continue
		}
		f := flow{op: op}
		flows = append(flows, f)
		// RUSTDESIGN_REQ11
		if !op.Exported {
			g.errorf(codeFlowExport, op.Name, "op %s に @%s が付いているが、export がない（run_flows は、入口の Ops のメソッドとして、フローを呼ぶ）", op.Name, businessFlow)
		}
		// RUSTDESIGN_REQ12
		switch {
		case ir.IsNever(op.Returns):
			g.errorf(codeFlowShape, op.Name, "フローの op %s が、never を返す（正常に終わる道がないので、E2E テストのケースを、書けない）", op.Name)
		case op.Body == nil:
			g.errorf(codeFlowShape, op.Name, "フローの op %s が、本体を持たない（フローは、操作の op を、順に呼ぶ配線）", op.Name)
		}
		// RUSTDESIGN_REQ13
		if op.Body != nil {
			g.checkCalls(op)
		}
		// RUSTDESIGN_REQ15
		if prev, dup := types[f.caseType()]; dup {
			g.errorf(codeFlowCase, op.Name, "フロー %s のケースの型 %s が、フロー %s のケースの型と当たる（直すのは仕様の名前）", op.Name, f.caseType(), prev)
		} else {
			types[f.caseType()] = op.Name
		}
	}
	if len(flows) == 0 {
		return nil
	}
	// RUSTDESIGN_REQ14: N の op のすべて（単位の対象でないものも）
	for _, d := range g.ns.Decls {
		if op, ok := ir.As[ir.Op](d); ok && has(ir.Base(*op), usecaseOf) {
			g.errorf(codeFlowHome, op.Name, "op %s に @%s が付いているが、名前空間 %s は、フロー（%s）を持つ（操作の op は、フローとは、別の名前空間に置く）",
				op.Name, usecaseOf, g.view.Viewer, flows[0].op.Name)
		}
	}
	return flows
}

// checkCalls は RUSTDESIGN_REQ13（約束 prd.contracts.FlowTests.Calls）: フローの配線の呼び出し（文と、match のアームの本体。for と disjoint の
// 中も）の先が、どれも、@prd.usecase.of の付いた op であること。呼んだ先ごとに、診断を一つ（同じ先を二度呼んでも、一つ: errorf が重ねない）。
func (g *generator) checkCalls(op *ir.Op) {
	check := func(call ir.Call) {
		switch c := call.Callee.(type) {
		case ir.OpCallee:
			if callee, ok := ir.As[ir.Op](g.p.Lookup(c.Op)); ok && has(ir.Base(*callee), usecaseOf) {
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

// renderFlows は、rust_design.rs の、フローの部分のテキスト（Requirement.RUSTDESIGN_REQ10（E2E テストの口））: フローごとの <Op>FlowCase、
// FlowCases、run_flows。宣言の間は、一行空ける。型と N の入口の口は、完全なパスで書く（rustlang.Types の Qualified）。
func renderFlows(view *ir.View, layout *rustlang.Layout, flows []flow) (string, error) {
	types := rustlang.NewTypes(view, layout).Qualified()
	const errType = "hozo_runtime::Error"
	var b strings.Builder
	for i := range flows {
		f := &flows[i]
		b.WriteString("/// " + f.caseType() + " は、フロー " + f.op.Name + " の、E2E テストのケース: フローの引数と、今の状態の用意と、足りない確かめ。\n")
		if f.op.Description != nil && strings.TrimSpace(f.op.Description.Body) != "" {
			b.WriteString(docLines("", "フロー: "+strings.TrimSpace(f.op.Description.Body)))
		}
		b.WriteString("pub struct " + f.caseType() + " {\n")
		for j, name := range f.fields() {
			ty, err := types.Type(f.op.Params[j].Type)
			if err != nil {
				return "", err
			}
			b.WriteString("    pub " + name + ": " + ty + ",\n")
		}
		b.WriteString("    /// given は、フローを呼ぶ前に、今の状態を用意する（None なら、呼ばない）。Err を返せば、そのケースは、そこで落ちる。\n")
		b.WriteString("    pub given: Option<Box<dyn Fn() -> Result<(), " + errType + ">>>,\n")
		if f.hasValue() {
			ty, err := types.Type(f.op.Returns)
			if err != nil {
				return "", err
			}
			b.WriteString("    /// then は、フローが正常に終わった後に、フローが返した値を受け取り、後の状態と返り値を確かめる（None なら、呼ばない）。\n")
			b.WriteString("    pub then: Option<Box<dyn Fn(&" + ty + ")>>,\n")
		} else {
			b.WriteString("    /// then は、フローが正常に終わった後に、後の状態を確かめる（None なら、呼ばない）。\n")
			b.WriteString("    pub then: Option<Box<dyn Fn()>>,\n")
		}
		b.WriteString("}\n\n")
	}
	b.WriteString("/// FlowCases は、フローごとの、E2E テストのケース。フローごとに、メソッド一つ（宣言順）。中身は、人か AI が書く。\n")
	b.WriteString("/// メソッドが一つでも足りない impl は、コンパイルできない。\n")
	b.WriteString("pub trait FlowCases {\n")
	for i := range flows {
		b.WriteString("    fn " + flows[i].method() + "(&self) -> " + flows[i].caseType() + ";\n")
	}
	b.WriteString("}\n\n")
	b.WriteString("/// run_flows は、フローごとに、E2E テストのケースを一つずつ走らせる（呼んだテスト一つの中で。hozo_runtime::testing::Suite）。\n")
	b.WriteString("/// ケースの名前は、フローの FQN。ケースごとに、given を呼び、フローを ops から呼び、正常に終わったことを確かめてから、then を呼ぶ。\n")
	b.WriteString("/// ops は、すべてのフローで使う（フローの間で、状態は、引き継がれる）。\n")
	b.WriteString("pub fn run_flows(ops: &dyn " + layout.Path() + "::Ops, c: &dyn FlowCases) {\n")
	b.WriteString("    let mut s = hozo_runtime::testing::Suite::new();\n")
	for i := range flows {
		f := &flows[i]
		args := make([]string, 0, len(f.op.Params))
		for _, name := range f.fields() {
			args = append(args, "&k."+name)
		}
		call := "ops." + f.method() + "(" + strings.Join(args, ", ") + ")"
		b.WriteString("    s.case(" + rustlang.RustString(f.op.Name) + ", || {\n")
		b.WriteString("        let k = c." + f.method() + "();\n")
		b.WriteString("        if let Some(given) = &k.given {\n")
		b.WriteString("            if let Err(err) = given() {\n")
		b.WriteString("                panic!(\"given: {}\", err);\n")
		b.WriteString("            }\n")
		b.WriteString("        }\n")
		if f.hasValue() {
			b.WriteString("        let got = match " + call + " {\n")
			b.WriteString("            Ok(got) => got,\n")
			b.WriteString("            Err(err) => panic!(\"want no error, got {}\", err),\n")
			b.WriteString("        };\n")
			b.WriteString("        if let Some(then) = &k.then {\n")
			b.WriteString("            then(&got);\n")
			b.WriteString("        }\n")
		} else {
			b.WriteString("        if let Err(err) = " + call + " {\n")
			b.WriteString("            panic!(\"want no error, got {}\", err);\n")
			b.WriteString("        }\n")
			b.WriteString("        if let Some(then) = &k.then {\n")
			b.WriteString("            then();\n")
			b.WriteString("        }\n")
		}
		b.WriteString("    });\n")
	}
	b.WriteString("    s.finish();\n}\n")
	return b.String(), nil
}

// docLines は、text の行ごとの `///` のコメント（字下げ indent）。空の行は `///`、行の終わりの空白は落とす。
func docLines(indent, text string) string {
	var b strings.Builder
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimRight(line, " \t")
		if line == "" {
			b.WriteString(indent + "///\n")
		} else {
			b.WriteString(indent + "/// " + line + "\n")
		}
	}
	return b.String()
}

// render は、rust_design.rs のテキスト（Requirement.RUSTDESIGN_REQ2（出力）、RUSTDESIGN_REQ3（要求の、テストの入れ物の口））。flowPart は、
// フローの部分（renderFlows。フローがなければ空）、n は、要求の数。
func render(flowPart string, classes []class, n int) string {
	var b strings.Builder
	b.WriteString("// Code generated by hozoc " + TranspilerName + " " + sdk.Version + "; DO NOT EDIT.\n")
	if n == 0 && flowPart == "" {
		return b.String()
	}
	b.WriteString("\n#![allow(dead_code)]\n\n")
	b.WriteString(flowPart)
	if n == 0 {
		return b.String()
	}
	if flowPart != "" {
		b.WriteString("\n")
	}
	const suite = "hozo_runtime::testing::Suite"
	fqns := make([]string, len(classes))
	for i, c := range classes {
		fqns[i] = c.decl.Name
	}
	b.WriteString("/// Requirements は、要求ごとの、テストの入れ物。要求（" + strings.Join(fqns, "、") + " のケース）ごとに、メソッド一つ（分類の順、その中は宣言順）。中身は、人か AI が書く。\n")
	b.WriteString("/// メソッドが一つでも足りない impl は、コンパイルできない。\n")
	b.WriteString("pub trait Requirements {\n")
	for _, c := range classes {
		for i := range c.cases {
			k := &c.cases[i]
			b.WriteString(methodComment(k))
			b.WriteString("    fn " + k.method + "(&self, t: &mut " + suite + ");\n")
		}
	}
	b.WriteString("}\n\n")
	b.WriteString("/// run_requirements は、要求ごとに、入れ物を一つずつ走らせる（呼んだテスト一つの中で。hozo_runtime::testing::Suite）。\n")
	b.WriteString("/// ケースの名前は、要求の名前（<分類の FQN>.<ケース>）。ケースごとに、新しい Suite を入れ物に渡し、入れ物が返った後に、その Suite の finish を呼ぶ。\n")
	b.WriteString("pub fn run_requirements(c: &dyn Requirements) {\n")
	b.WriteString("    let mut s = " + suite + "::new();\n")
	for _, c := range classes {
		for i := range c.cases {
			k := &c.cases[i]
			b.WriteString("    s.case(" + rustlang.RustString(k.label) + ", || {\n")
			b.WriteString("        let mut t = " + suite + "::new();\n")
			b.WriteString("        c." + k.method + "(&mut t);\n")
			b.WriteString("        t.finish();\n")
			b.WriteString("    });\n")
		}
	}
	b.WriteString("    s.finish();\n}\n")
	return b.String()
}

// methodComment は、要求のメソッドのコメント（字下げ四つの `///`）: 一行目は「<メソッド名> は、要求 <要求の名前>: <説明>」（説明がなければ
// 「<メソッド名> は、要求 <要求の名前>。」）。説明の二行目から先は、行ごとに続け、空の行は `///`。最後に、指している設計の一行。
func methodComment(k *requirement) string {
	text := k.method + " は、要求 " + k.label + "。"
	if k.doc != nil && strings.TrimSpace(k.doc.Body) != "" {
		text = k.method + " は、要求 " + k.label + ": " + strings.TrimSpace(k.doc.Body)
	}
	designs := "なし"
	if len(k.designs) > 0 {
		designs = strings.Join(k.designs, "、")
	}
	text += "\n指している設計: " + designs
	return docLines("    ", text)
}
