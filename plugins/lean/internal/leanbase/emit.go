package leanbase

import (
	"fmt"
	"path"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

const (
	codeType     = "LEAN_REQ2"
	codeClassify = "LEAN_REQ3"
	codeImports  = "LEAN_REQ4"
	designProof  = "lean.designProof"
)

type options struct {
	Imports []string `json:"imports"`
}

// proof は、印一つ: 付いた宣言の FQN と、定理の名前。classify は、分類に付いた印なら、その分類。
type proof struct {
	at       string
	theorems []string
	classify *ir.Classify
}

// Emit は、出力 (U, N) の Spec.lean と Check.lean を返す（LEAN_REQ1）。仕様を断るなら、診断だけを返す。
func Emit(req *sdk.TranspileRequest) ([]plugin.File, []plugin.Diagnostic, error) {
	view := req.View
	ns := view.Program.Namespace(view.Viewer)
	if ns == nil {
		return nil, nil, fmt.Errorf("namespace %s is not in the program", view.Viewer)
	}
	proofs := collect(ns)
	var opts options
	unknown, err := sdk.Options(req, &opts)
	var errs []plugin.Diagnostic
	if err != nil || len(unknown) > 0 {
		errs = append(errs, plugin.Diagnostic{Code: codeImports, Message: fmt.Sprintf("lean のオプションは imports（文字列の配列）だけ: %s", strings.Join(unknown, ", "))})
	} else if len(proofs) > 0 && len(opts.Imports) == 0 {
		errs = append(errs, plugin.Diagnostic{Code: codeImports, Message: fmt.Sprintf("名前空間 %s に印 lean.designProof があるのに、lean のオプション imports がない", view.Viewer)})
	}
	if len(proofs) == 0 {
		return nil, errs, nil
	}
	w := &writer{program: &view.Program, ns: view.Viewer, written: map[string]bool{}}
	var spec strings.Builder
	for _, p := range proofs {
		if p.classify == nil {
			continue
		}
		subject, ok := w.subject(p)
		if !ok {
			continue
		}
		c := p.classify
		local := ident(strings.TrimPrefix(c.Name, view.Viewer+"."))
		names := make([]string, len(c.Cases))
		for i, k := range c.Cases {
			names[i] = ident(k.Name)
		}
		fmt.Fprintf(&spec, "inductive %s | %s\n\n", local, strings.Join(names, " | "))
		fmt.Fprintf(&spec, "def %s.ExactlyOne (is : %s → %s → Bool) : Prop :=\n  ∀ v, ∃ c, is c v ∧ ∀ c', is c' v → c' = c\n\n", local, local, subject)
	}
	errs = append(errs, w.errs...)
	if len(errs) > 0 {
		return nil, errs, nil
	}
	dir := view.Config.Dir
	specFile := "namespace " + view.Viewer + "\n\n" + w.types.String() + spec.String() + "end " + view.Viewer + "\n"
	return []plugin.File{
		{Path: path.Join(dir, "Spec.lean"), Content: specFile},
		{Path: path.Join(dir, "Check.lean"), Content: check(opts.Imports, proofs)},
	}, nil, nil
}

// collect は、N の印を、宣言の順に集める。分類のケースの印は、分類の後ろに、ケースの順に。
func collect(ns *ir.Namespace) []proof {
	var out []proof
	for _, d := range ns.Decls {
		c, ok := ir.As[ir.Classify](d)
		if !ok {
			continue
		}
		fqn := c.Name
		if ts := theorems(c.Decorators); len(ts) > 0 {
			out = append(out, proof{at: fqn, theorems: ts, classify: c})
		}
		for _, k := range c.Cases {
			if ts := theorems(k.Decorators); len(ts) > 0 {
				out = append(out, proof{at: fqn + "." + k.Name, theorems: ts})
			}
		}
	}
	return out
}

func theorems(apps []ir.Application) []string {
	var out []string
	for _, a := range apps {
		if a.Decorator != designProof {
			continue
		}
		for _, arg := range a.Args {
			out = append(out, texts(arg.Value)...)
		}
	}
	return out
}

func texts(v ir.ArgValue) []string {
	switch v := v.(type) {
	case ir.LiteralValue:
		if s, ok := v.Literal.(ir.StringLiteral); ok {
			return []string{s.Value}
		}
	case ir.ListValue:
		var out []string
		for _, item := range v.Items {
			out = append(out, texts(item)...)
		}
		return out
	}
	return nil
}
