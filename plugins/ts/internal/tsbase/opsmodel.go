package tsbase

import (
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// opsModel は、ops.ts に出すもの（TS_REQ12）。
type opsModel struct {
	// ops は、N の op（宣言順）: 単位の対象の op と、単位の対象の calls の op が呼ぶもの。implicit と extern は除く。
	ops    []*ir.Op
	states []*ir.State
	// stores は、状態ストアの並び: 基本状態と、述語で決まる状態の分類（宣言順。TS_REQ20）。
	stores []ir.Decl
	// cases は、単位の対象の配線が match に使うか、$checked が使う、述語で決まる値の分類と op の分類の FQN（TS_REQ21、TS_REQ22）。
	cases map[string]bool
	// reads と effects は、基本状態か述語で決まる状態の分類の FQN から、その状態ストアに置く read と効果（宣言順）。
	reads   map[string][]*ir.Read
	effects map[string][]*ir.Effect
	// commands は、基本状態の FQN から、単位の対象の配線と calls の op が呼ぶ組み込みの効果の操作。
	commands map[string]map[string]bool
	// others は、単位の対象の配線と calls の op が呼ぶ、別の名前空間の op の FQN の集まり（名前空間ごと）。
	others map[string]map[string]bool
	// wiring は、単位の対象の配線の FQN。
	wiring map[string]bool
	// checked は、確かめる引数を持つ効果（状態ストアの並び、その中は宣言順。TS_REQ22）。
	checked []*ir.Effect
}

var operations = []string{"post", "put", "delete"}

func operationName(o ir.Operation) string {
	switch o.(type) {
	case ir.OperationPost:
		return "post"
	case ir.OperationPut:
		return "put"
	}
	return "delete"
}

// isCallsOp は、o が、口を受け取る calls の op か（TS_REQ12）。
func (e *emitter) isCallsOp(o *ir.Op) bool { return len(o.Calls) > 0 && e.view.InUnit(o.Name) }

func isNever(o *ir.Op) bool {
	_, never := o.Returns.(ir.NeverType)
	return never
}

// collectOps は、N の opsModel を集める。出すものがなければ nil。
func (e *emitter) collectOps() *opsModel {
	m := &opsModel{reads: map[string][]*ir.Read{}, effects: map[string][]*ir.Effect{}, commands: map[string]map[string]bool{}, others: map[string]map[string]bool{}, wiring: map[string]bool{}, cases: map[string]bool{}}
	var candidates []*ir.Op
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.State:
			m.states = append(m.states, &x)
			m.stores = append(m.stores, d)
		case ir.Classify:
			if byPredicate(&x) && ofStates(&x) {
				m.stores = append(m.stores, d)
			}
		case ir.Read:
			if !x.Implicit && x.State != nil {
				m.reads[*x.State] = append(m.reads[*x.State], &x)
			}
		case ir.Effect:
			if x.Implicit {
				continue
			}
			store, ok := e.effectStore(&x)
			if !ok {
				e.notYet(x.Name, "宛先の基本状態が一つでない効果")
				continue
			}
			m.effects[store] = append(m.effects[store], &x)
		case ir.Op:
			if !x.Implicit && x.Extern == nil {
				candidates = append(candidates, &x)
			}
		}
	}
	called := map[string]bool{}
	use := func(c ir.Callee) {
		switch x := c.(type) {
		case ir.OpCallee:
			if ns := e.declNS[x.Op]; ns == e.ns.Name {
				called[x.Op] = true
			} else {
				add(m.others, ns, x.Op)
			}
		case ir.EffectCallee:
			if d, direct := x.Effect.(ir.DirectEffect); direct {
				add(m.commands, d.State, operationName(d.Operation))
			}
		}
	}
	// layered は、見た、呼び出しに付けた本体のある層の本体
	layered := map[string]bool{}
	for _, o := range candidates {
		if e.isCallsOp(o) {
			for _, c := range o.Calls {
				use(c)
			}
		}
		var walk func(w *ir.Wiring)
		walk = func(w *ir.Wiring) {
			tslang.EachCall(w, func(c *ir.Call) {
				use(c.Callee)
				for _, a := range c.Decorators {
					if d := e.decoratorFn(a.Decorator); d != nil && d.Body != nil && !layered[d.Name] {
						layered[d.Name] = true
						walk(d.Body)
					}
				}
			})
			ir.WalkStatements(w.Statements, func(st ir.Statement) {
				if x, ok := ir.StatementExpr(st); ok {
					if mx, ok := x.(ir.MatchExpr); ok {
						if c, ok := ir.As[ir.Classify](e.p.Lookup(mx.Match.Classify)); ok && byPredicate(c) && !ofStates(c) {
							m.cases[c.Name] = true
						}
					}
				}
			})
		}
		if o.Body != nil && e.view.InUnit(o.Name) {
			m.wiring[o.Name] = true
			walk(o.Body)
		}
		for _, l := range e.layers(o) {
			if l.dec != nil {
				walk(l.dec.Body)
			}
		}
	}
	for _, o := range candidates {
		if e.view.InUnit(o.Name) || called[o.Name] {
			m.ops = append(m.ops, o)
		}
	}
	for _, d := range m.stores {
		for _, f := range m.effects[ir.NameOf(d)] {
			if checks := e.checks(f); len(checks) > 0 {
				m.checked = append(m.checked, f)
				for _, c := range checks {
					m.cases[c.classify] = true
				}
			}
		}
	}
	if len(m.ops) == 0 && len(m.stores) == 0 {
		return nil
	}
	return m
}

func add(m map[string]map[string]bool, key, value string) {
	if m[key] == nil {
		m[key] = map[string]bool{}
	}
	m[key][value] = true
}

// effectStore は、効果 f を置く状態ストアの FQN: 宛先が述語で決まる状態の分類の遷移なら、その分類。ほかは、ただ一つの書く基本状態。
func (e *emitter) effectStore(f *ir.Effect) (string, bool) {
	if t, ok := f.Target.(ir.TransitionTarget); ok {
		if c, ok := ir.As[ir.Classify](e.p.Lookup(t.Of)); ok && byPredicate(c) {
			return c.Name, true
		}
	}
	if len(f.Writes) != 1 {
		return "", false
	}
	return f.Writes[0], true
}

// storeKey は、状態ストア fqn の Deps のキー（TS_REQ12、TS_REQ20）。
func (e *emitter) storeKey(fqn string) string {
	if _, ok := ir.As[ir.Classify](e.p.Lookup(fqn)); ok {
		return tslang.Lower(lastName(fqn))
	}
	return lastName(fqn)
}

// leaves は、Leaves に置く op（TS_REQ12 の「op の置き場」の 3）。
func (m *opsModel) leaves() []*ir.Op {
	var out []*ir.Op
	for _, o := range m.ops {
		if !isNever(o) && !m.wiring[o.Name] {
			out = append(out, o)
		}
	}
	return out
}

// otherNamespaces は、単位の対象の配線と calls の op が呼ぶ別の名前空間（FQN の辞書順）。
func (m *opsModel) otherNamespaces() []string { return sortedSet(m.others) }

func sortedSet[V any](m map[string]V) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

// lastName は、FQN の最後のセグメント（状態の名前、op の名前）。
func lastName(fqn string) string { return fqn[strings.LastIndex(fqn, ".")+1:] }
