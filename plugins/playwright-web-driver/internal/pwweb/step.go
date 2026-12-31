package pwweb

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

var entries = []string{onClick, onSubmit, onLoad, onOpen}

// step は、op の一歩の中身を組む。入口のない op は、出さない（false）。
func (g *generator) step(op *ir.Op) (step, bool) {
	var found []ir.Application
	for _, a := range op.Decorators {
		if slices.Contains(entries, a.Decorator) || slices.Contains(unsupportedEntries, a.Decorator) {
			found = append(found, a)
		}
	}
	if len(found) == 0 {
		return step{}, false
	}
	switch {
	case len(found) > 1:
		g.errorf(codeInternal, op.Name, "まだ実装していない: 入口のデコレータを二つ以上持つ op %s", op.Name)
		return step{}, false
	case slices.Contains(unsupportedEntries, found[0].Decorator):
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の入口 @%s", op.Name, found[0].Decorator)
		return step{}, false
	case len(op.Params) > 0:
		g.errorf(codeInternal, op.Name, "まだ実装していない: 引数を持つ op %s", op.Name)
		return step{}, false
	case op.Returns != nil:
		g.errorf(codeInternal, op.Name, "まだ実装していない: 値を返す op %s", op.Name)
		return step{}, false
	}
	entry := found[0]
	s := step{op: op.Name, path: g.path(op, entry)}
	for _, st := range slices.Sorted(slices.Values(op.Inferred.Reads)) {
		in, ok := g.input(st)
		if ok && g.locator(in.element, nil) != "" {
			s.inputs = append(s.inputs, in)
		}
	}
	if entry.Decorator == onClick || entry.Decorator == onSubmit {
		ref, ok := argOf(entry, "target").(ir.RefValue)
		if _, amb := ir.As[ir.Ambient](g.p.Lookup(ref.Target)); !ok || !amb {
			g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の @%s の、ambient の名前でない引数", op.Name, entry.Decorator)
			return step{}, false
		}
		s.trigger, s.target = entry.Decorator, ref.Target
		g.locator(ref.Target, nil)
	}
	return s, true
}

// path は、一歩が移る先のパス。移らなければ空。
func (g *generator) path(op *ir.Op, entry ir.Application) string {
	var places []ir.CaseValue
	if entry.Decorator == onOpen {
		if cv, ok := argOf(entry, "page").(ir.CaseValue); ok {
			places = append(places, cv)
		}
	} else {
		for _, a := range applications(op.Decorators, browserAt) {
			places = append(places, caseValues(argOf(a, "places"))...)
		}
	}
	if len(places) != 1 {
		return ""
	}
	pattern, ok := g.pattern(places[0])
	switch {
	case !ok && entry.Decorator == onOpen:
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、@%s のないページ %s.%s", op.Name, browserPage, places[0].Classify, places[0].Case)
		return ""
	case !ok:
		return ""
	case strings.Contains(pattern, ":"):
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、:名前 を持つページのパターン %q", op.Name, pattern)
		return ""
	}
	return pattern
}

func (g *generator) pattern(cv ir.CaseValue) (string, bool) {
	c, ok := ir.As[ir.Classify](g.p.Lookup(cv.Classify))
	if !ok {
		return "", false
	}
	for _, k := range c.Cases {
		if k.Name != cv.Case {
			continue
		}
		for _, a := range applications(k.Decorators, browserPage) {
			return stringArg(a, "pattern")
		}
	}
	return "", false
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

// input は、状態 fqn が @html.valueOf と @e2e.param を持てば、その入力。
func (g *generator) input(fqn string) (input, bool) {
	st, ok := ir.As[ir.State](g.p.Lookup(fqn))
	if !ok {
		return input{}, false
	}
	var in input
	for _, a := range applications(st.Decorators, valueOf) {
		if ref, ok := argOf(a, "control").(ir.RefValue); ok {
			in.element = ref.Target
		}
	}
	for _, a := range applications(st.Decorators, e2eParam) {
		in.param, _ = stringArg(a, "name")
	}
	return in, in.element != "" && in.param != ""
}
