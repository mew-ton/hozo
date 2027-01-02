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
	case op.Returns != nil:
		g.errorf(codeInternal, op.Name, "まだ実装していない: 値を返す op %s", op.Name)
		return step{}, false
	}
	entry := found[0]
	s := step{op: op.Name}
	s.checks, s.els = g.checks(op)
	param, model, ok := g.param(op, entry)
	if !ok {
		return step{}, false
	}
	if param != nil {
		s.params = []ir.OpParam{*param}
	}
	if s.url, ok = g.url(op, entry, param, model); !ok {
		return step{}, false
	}
	for _, st := range slices.Sorted(slices.Values(op.Inferred.Reads)) {
		in, ok := g.input(st)
		if !ok && in.update != "" {
			g.errorf(codeInternal, op.Name, "まだ実装していない: op %s が読む、入力でない状態 %s の @%s", op.Name, st, e2eUpdate)
		}
		if ok && g.locator(in.element, nil) != "" {
			s.inputs = append(s.inputs, in)
			s.els = append(s.els, in.element)
		}
	}
	if entry.Decorator != onClick && entry.Decorator != onSubmit {
		return s, true
	}
	ref, ok := argOf(entry, "target").(ir.RefValue)
	if _, amb := ir.As[ir.Ambient](g.p.Lookup(ref.Target)); !ok || !amb {
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の @%s の、ambient の名前でない引数", op.Name, entry.Decorator)
		return step{}, false
	}
	s.trigger = entry.Decorator
	if param == nil {
		if g.locator(ref.Target, nil) != "" {
			s.target = element(ref.Target)
			s.els = append(s.els, ref.Target)
		}
		return s, true
	}
	container := refArg(applications(param.Decorators, locateIn)[0], "target")
	if g.locator(container, nil) == "" {
		return s, true
	}
	s.els = append(s.els, container)
	s.scope = element(container)
	for _, f := range model.Fields {
		at := applications(f.Decorators, uiAt)
		if len(at) == 0 {
			continue
		}
		chain, ok := g.relative(refArg(at[0], "target"), container)
		if !ok {
			g.outside(op, refArg(at[0], "target"), container)
			continue
		}
		g.use["exact"] = true
		s.scope += ".filter({ has: connection.page" + chain + ".filter({ hasText: $exact(" + param.Name + "." + f.Name + ") }) })"
	}
	chain, ok := g.relative(ref.Target, container)
	if !ok {
		g.outside(op, ref.Target, container)
	}
	s.target = "$in" + chain
	return s, true
}

func (g *generator) outside(op *ir.Op, el, container string) {
	if g.locator(el, nil) != "" {
		g.errorf(codeOutside, op.Name, "op %s の要素 %s が、@html.within をたどって、入れ物 %s に着かない", op.Name, el, container)
	}
}

func refArg(a ir.Application, param string) string {
	ref, _ := argOf(a, param).(ir.RefValue)
	return ref.Target
}

// param は、op の引数（一つまで）と、その型の model を確かめる（PLAYWRIGHTWEB_REQ1）。
func (g *generator) param(op *ir.Op, entry ir.Application) (*ir.OpParam, *ir.Model, bool) {
	if len(op.Params) == 0 {
		return nil, nil, true
	}
	p := &op.Params[0]
	model := g.modelOf(p.Type)
	var marks []string
	var allowOptional bool
	switch {
	case len(op.Params) > 1:
		g.errorf(codeInternal, op.Name, "まだ実装していない: 二つ以上の引数を持つ op %s", op.Name)
		return nil, nil, false
	case p.Name == "connection" || p.Name == "actor" || p.Name == "step":
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、名前が %s の引数", op.Name, p.Name)
		return nil, nil, false
	case model == nil:
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、model でない型の引数 %s", op.Name, p.Name)
		return nil, nil, false
	case entry.Decorator == onOpen:
		marks = []string{browserPath, browserQuery}
		allowOptional = true
	case (entry.Decorator == onClick || entry.Decorator == onSubmit) && has(p.Decorators, locateIn):
		in := refArg(applications(p.Decorators, locateIn)[0], "target")
		if at := applications(model.Decorators, uiAt); len(at) == 0 || refArg(at[0], "target") != in {
			g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の引数 %s の型 %s に、@%s(%s) がない", op.Name, p.Name, model.Name, uiAt, in)
			return nil, nil, false
		}
		marks = []string{uiAt}
	default:
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、@%s の入口の引数 %s", op.Name, entry.Decorator, p.Name)
		return nil, nil, false
	}
	for _, f := range model.Fields {
		for _, m := range marks {
			if has(f.Decorators, m) && !plain(f.Type, allowOptional && m == browserQuery) {
				g.errorf(codeInternal, op.Name, "まだ実装していない: @%s を持つフィールド %s.%s の型", m, model.Name, f.Name)
				return nil, nil, false
			}
		}
	}
	return p, model, true
}

func (g *generator) modelOf(t ir.Type) *ir.Model {
	if r, ok := t.(ir.RefType); ok {
		if m, ok := ir.As[ir.Model](g.p.Lookup(r.Target)); ok {
			return m
		}
	}
	return nil
}

// plain は、t が string・int・boolean（optional なら、その省略できる型も）か。
func plain(t ir.Type, optional bool) bool {
	if o, ok := t.(ir.OptionalType); ok && optional {
		t = o.Of
	}
	c, ok := t.(ir.CoreType)
	return ok && (c.Name == ir.CoreString || c.Name == ir.CoreInt || c.Name == ir.CoreBoolean)
}

// url は、一歩が移る先の URL の式。移らなければ空。
func (g *generator) url(op *ir.Op, entry ir.Application, param *ir.OpParam, model *ir.Model) (string, bool) {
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
		return "", true
	}
	pattern, ok := g.pattern(places[0])
	switch {
	case !ok && entry.Decorator == onOpen:
		g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、@%s のないページ %s.%s", op.Name, browserPage, places[0].Classify, places[0].Case)
		return "", false
	case !ok:
		return "", true
	case entry.Decorator != onOpen && strings.Contains(pattern, ":"):
		return "", true
	}
	var fields map[string]bool
	var query []string
	if model != nil {
		fields = map[string]bool{}
		for _, f := range model.Fields {
			switch {
			case has(f.Decorators, browserPath):
				fields[f.Name] = true
			case has(f.Decorators, browserQuery):
				query = append(query, f.Name+": "+param.Name+"."+f.Name)
			}
		}
	}
	var parts []string
	lit := ""
	for i, seg := range strings.Split(pattern, "/") {
		if i > 0 {
			lit += "/"
		}
		name, isParam := strings.CutPrefix(seg, ":")
		if !isParam {
			lit += seg
			continue
		}
		if !fields[name] {
			g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、ページのパターン %q の :%s に当たる @%s のフィールドがない", op.Name, pattern, name, browserPath)
			return "", false
		}
		parts = append(parts, jsString(lit), "encodeURIComponent(String("+param.Name+"."+name+"))")
		lit = ""
	}
	if lit != "" || len(parts) == 0 {
		parts = append(parts, jsString(lit))
	}
	g.use["goto"] = true
	u := strings.Join(parts, " + ")
	if len(query) > 0 {
		g.use["url"] = true
		u = "$url(" + u + ", { " + strings.Join(query, ", ") + " })"
	}
	return u, true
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
		in.element = refArg(a, "control")
	}
	for _, a := range applications(st.Decorators, e2eParam) {
		in.param, _ = stringArg(a, "name")
	}
	for _, a := range applications(st.Decorators, e2eUpdate) {
		in.update, _ = stringArg(a, "name")
	}
	return in, in.element != "" && in.param != ""
}
