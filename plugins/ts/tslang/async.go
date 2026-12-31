package tslang

import (
	"fmt"
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// OptionAsync は、付いた宣言を非同期にするデコレータを並べる、language_options の鍵（TS_REQ11）。
const OptionAsync = "async"

// Async は、単位から見た、非同期の op、read、効果、基本状態の FQN の集まり（TS_REQ11）。
type Async map[string]bool

// AsyncOf は、view の単位から見た Async を返す。async の値が文字列の配列でないマニフェストは、error（TS_REQ11: 異常終了）。
func AsyncOf(view *ir.View) (Async, error) {
	decorators, err := asyncDecorators(view.Config)
	if err != nil {
		return nil, err
	}
	marked := func(apps []ir.Application) bool {
		for _, a := range apps {
			if decorators[a.Decorator] {
				return true
			}
		}
		return false
	}
	async := Async{}
	var ops []ir.Op
	bodies := map[string]*ir.Wiring{}
	for _, ns := range view.Program.Namespaces {
		for _, d := range ns.Decls {
			switch x := d.(type) {
			case ir.State:
				if marked(x.Decorators) {
					async[x.Name] = true
				}
			case ir.Decorator:
				if x.Body != nil {
					bodies[x.Name] = x.Body
				}
			}
		}
	}
	for _, ns := range view.Program.Namespaces {
		for _, d := range ns.Decls {
			switch x := d.(type) {
			case ir.Read:
				async[x.Name] = marked(x.Decorators) || (x.State != nil && async[*x.State])
			case ir.Effect:
				async[x.Name] = marked(x.Decorators) || anyOf(async, x.Writes)
			case ir.Op:
				async[x.Name] = marked(x.Decorators)
				ops = append(ops, x)
			case ir.Classify:
				if s, ok := x.Subject.(ir.StatesSubject); ok {
					async[x.Name] = anyOf(async, s.States)
				}
			}
		}
	}
	for changed := true; changed; {
		changed = false
		for i := range ops {
			o := &ops[i]
			if !async[o.Name] && async.calls(o, func(name string) *ir.Wiring { return bodies[name] }) {
				async[o.Name] = true
				changed = true
			}
		}
	}
	for k, v := range async {
		if !v {
			delete(async, k)
		}
	}
	return async, nil
}

// Callee は、呼び出し先 c が非同期か。
func (a Async) Callee(c ir.Callee) bool {
	switch x := c.(type) {
	case ir.OpCallee:
		return a[x.Op]
	case ir.ReadCallee:
		return a[x.Read]
	case ir.EffectCallee:
		switch r := x.Effect.(type) {
		case ir.NamedEffect:
			return a[r.Effect]
		case ir.DirectEffect:
			return a[r.State]
		}
	}
	return false
}

func (a Async) calls(o *ir.Op, body func(decorator string) *ir.Wiring) bool {
	if anyOf(a, o.Inferred.Reads) {
		return true
	}
	for _, c := range o.Calls {
		if a.Callee(c) {
			return true
		}
	}
	if o.Body != nil && a.Reaches(o.Body, body) {
		return true
	}
	for _, d := range o.Decorators {
		if w := body(d.Decorator); w != nil && a.Reaches(w, body) {
			return true
		}
	}
	return false
}

// Reaches は、配線 w か、その呼び出しに付けた本体のある層の本体が、非同期のものを呼ぶか。body は、デコレータの本体（なければ nil）。
func (a Async) Reaches(w *ir.Wiring, body func(decorator string) *ir.Wiring) bool {
	seen := map[string]bool{}
	var reaches func(w *ir.Wiring) bool
	reaches = func(w *ir.Wiring) bool {
		found := false
		EachCall(w, func(c *ir.Call) {
			found = found || a.Callee(c.Callee)
			for _, d := range c.Decorators {
				if l := body(d.Decorator); l != nil && !seen[d.Decorator] {
					seen[d.Decorator] = true
					found = found || reaches(l)
				}
			}
		})
		return found
	}
	return reaches(w)
}

func anyOf(a Async, names []string) bool {
	for _, n := range names {
		if a[n] {
			return true
		}
	}
	return false
}

// EachCall は、配線 w の呼び出しを、書いた順に渡す。
func EachCall(w *ir.Wiring, fn func(c *ir.Call)) {
	ir.WalkStatements(w.Statements, func(st ir.Statement) {
		e, ok := ir.StatementExpr(st)
		if !ok {
			return
		}
		switch x := e.(type) {
		case ir.CallExpr:
			fn(&x.Call)
		case ir.MatchExpr:
			for j := range x.Match.Arms {
				if ce, isCall := x.Match.Arms[j].Body.(ir.CallExpr); isCall {
					fn(&ce.Call)
				}
			}
		}
	})
}

func asyncDecorators(cfg ir.NamespaceConfig) (map[string]bool, error) {
	names := make([]string, 0, len(cfg.LanguageOptions))
	for t := range cfg.LanguageOptions {
		names = append(names, t)
	}
	sort.Strings(names)
	out := map[string]bool{}
	for _, t := range names {
		v, ok := cfg.LanguageOptions[t][OptionAsync]
		if !ok {
			continue
		}
		list, isList := v.([]any)
		if !isList {
			return nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options の async が、文字列の配列でない: %#v", t, v)
		}
		for _, item := range list {
			s, isString := item.(string)
			if !isString {
				return nil, fmt.Errorf("トランスパイラ %s のマニフェストの language_options の async に、文字列でない値がある: %#v", t, item)
			}
			out[s] = true
		}
	}
	return out, nil
}
