package rustdesign

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
)

func (f *flow) caseType() string { return rustlang.TypeForm(f.name()) + "FlowCase" }

func (f *flow) hasValue() bool { return f.op.Returns != nil && !ir.IsNever(f.op.Returns) }

// fields は `<Op>FlowCase` の引数フィールド名を返す（given / then 衝突時は `_` 付与: RUSTDESIGN_REQ10）。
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

// flows は単位対象のフロー op を集め RUSTDESIGN_REQ11〜RUSTDESIGN_REQ14 を検査する。
func (g *generator) flows() []flow {
	files := map[string]bool{}
	for _, f := range g.view.Files {
		files[f] = true
	}
	var flows []flow
	for _, d := range g.ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok || !files[op.Span.File] || !has(ir.Base(*op), businessFlow) {
			continue
		}
		f := flow{op: op}
		flows = append(flows, f)
		if !op.Exported {
			g.errorf(codeFlowExport, op.Name, "op %s に @%s が付いているが、export がない（run_flows は、入口の Ops のメソッドとして、フローを呼ぶ）", op.Name, businessFlow)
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
	// RUSTDESIGN_REQ14 は単位対象外を含む N の全 op を対象とする
	for _, d := range g.ns.Decls {
		if op, ok := ir.As[ir.Op](d); ok && has(ir.Base(*op), usecaseOf) {
			g.errorf(codeFlowHome, op.Name, "op %s に @%s が付いているが、名前空間 %s は、フロー（%s）を持つ（操作の op は、フローとは、別の名前空間に置く）",
				op.Name, usecaseOf, g.view.Viewer, flows[0].op.Name)
		}
	}
	return flows
}

// checkCalls はフロー配線が @prd.usecase.of 付きの op 以外を呼んでいないか検査する（RUSTDESIGN_REQ13）。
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

// renderFlows は `<Op>FlowCase` / `FlowCases` / `run_flows` を生成する（RUSTDESIGN_REQ10）。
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

// render は rust_design.rs 全体を生成する（RUSTDESIGN_REQ2 / RUSTDESIGN_REQ3）。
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
