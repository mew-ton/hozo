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
	// reads と effects は、基本状態の FQN から、その状態ストアに置く read と効果（宣言順）。
	reads   map[string][]*ir.Read
	effects map[string][]*ir.Effect
	// commands は、基本状態の FQN から、単位の対象の配線と calls の op が呼ぶ組み込みの効果の操作。
	commands map[string]map[string]bool
	// others は、単位の対象の配線と calls の op が呼ぶ、別の名前空間の op の FQN の集まり（名前空間ごと）。
	others map[string]map[string]bool
	// wiring は、単位の対象の配線の FQN。
	wiring map[string]bool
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
	m := &opsModel{reads: map[string][]*ir.Read{}, effects: map[string][]*ir.Effect{}, commands: map[string]map[string]bool{}, others: map[string]map[string]bool{}, wiring: map[string]bool{}}
	var candidates []*ir.Op
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.State:
			m.states = append(m.states, &x)
		case ir.Read:
			if !x.Implicit && x.State != nil {
				m.reads[*x.State] = append(m.reads[*x.State], &x)
			}
		case ir.Effect:
			if x.Implicit {
				continue
			}
			if len(x.Writes) != 1 {
				e.notYet(x.Name, "宛先の基本状態が一つでない効果")
				continue
			}
			m.effects[x.Writes[0]] = append(m.effects[x.Writes[0]], &x)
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
	for _, o := range candidates {
		if e.isCallsOp(o) {
			for _, c := range o.Calls {
				use(c)
			}
		}
		if o.Body != nil && e.view.InUnit(o.Name) {
			m.wiring[o.Name] = true
			tslang.EachCall(o.Body, func(c *ir.Call) { use(c.Callee) })
		}
	}
	for _, o := range candidates {
		if e.view.InUnit(o.Name) || called[o.Name] {
			m.ops = append(m.ops, o)
		}
	}
	if len(m.ops) == 0 && len(m.states) == 0 {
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
