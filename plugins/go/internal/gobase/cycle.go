package gobase

import (
	"fmt"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 出力間の import 循環検出（GO_REQ17）。
// テストパッケージのみが import する葉戻り値の絞り込み分類は他出力から参照されないため循環に含めない。

type outputKey struct {
	index int
	ns    string
}

// uses は名前空間 nsName の出力が参照する他名前空間を辞書順で返す。
func (e *emitter) uses(nsName string, inUnit func(*ir.Op) bool, typesOnly bool) []string {
	ns := e.p.Namespace(nsName)
	if ns == nil {
		return nil
	}
	seen := map[string]bool{}
	decl := func(fqn string) {
		if m, known := e.declNS[fqn]; known && m != nsName {
			seen[m] = true
		}
	}
	var typ func(t ir.Type)
	typ = func(t ir.Type) {
		switch x := t.(type) {
		case ir.RefType:
			decl(x.Target)
		case ir.OptionalType:
			typ(x.Of)
		case ir.ArrayType:
			typ(x.Of)
		case ir.CaseType:
			typ(x.Of)
		}
	}
	signature := func(o *ir.Op) {
		for _, p := range o.Params {
			typ(p.Type)
		}
		typ(o.Returns)
	}
	for _, d := range ns.Decls {
		switch x := d.(type) {
		case ir.Model:
			if !e.typeDeclOf(&x) {
				continue
			}
			for _, f := range x.Fields {
				typ(f.Type)
			}
			if x.Index != nil {
				typ(x.Index.Key)
				typ(x.Index.Value)
			}
		case ir.Scalar:
			typ(x.Base)
		case ir.Union:
			for _, a := range x.Arms {
				typ(a.Type)
			}
		case ir.Exception:
			for _, p := range x.Params {
				typ(p.Type)
			}
			if x.Shape != nil {
				typ(ir.Ref(*x.Shape))
			}
		case ir.Classify:
			typ(x.SubjectType())
			for _, cs := range x.Cases {
				for _, as := range cs.As {
					typ(as.Type)
				}
			}
		}
		if typesOnly {
			// types パッケージの依存はここまで（関数側の参照は型パッケージ循環にならない: GO_REQ2）
			continue
		}
		switch x := d.(type) {
		case ir.State:
			typ(x.Type)
		case ir.Read:
			for _, p := range x.Params {
				typ(p.Type)
			}
			typ(x.Returns)
		case ir.Effect:
			for _, p := range x.Params {
				typ(p.Type)
				if c, _, ok := golang.PredicateNarrowing(e.p, p.Type); ok {
					decl(c)
				}
			}
		case ir.Op:
			if !inUnit(&x) {
				continue
			}
			signature(&x)
			for _, ex := range x.Signature.Exceptions {
				decl(ex)
			}
			if x.Body == nil {
				continue
			}
			var all []ir.Statement
			ir.WalkStatements(x.Body.Statements, func(st ir.Statement) { all = append(all, st) })
			for _, st := range all {
				eachCallIn(st, func(c *ir.Call) {
					if callee := e.op(c.CalledOp()); callee != nil {
						signature(callee)
					}
				})
				eachMatchIn(st, func(m *ir.Match) {
					if cl, ok := ir.As[ir.Classify](e.lookup(m.Classify)); ok && cl.DecidedBy == ir.DecidedPredicate {
						decl(cl.Name)
					}
				})
			}
		}
	}
	var out []string
	for m := range seen {
		out = append(out, m)
	}
	sort.Strings(out)
	return out
}

func (e *emitter) typeDeclOf(m *ir.Model) bool {
	return m.SynthesizedFrom == nil || e.op(ir.Val(m.SynthesizedFrom)) == nil
}

func eachCallIn(st ir.Statement, fn func(c *ir.Call)) {
	expr := func(x ir.Expr) {
		switch y := x.(type) {
		case ir.CallExpr:
			fn(&y.Call)
		case ir.MatchExpr:
			for j := range y.Match.Arms {
				if ce, ok := y.Match.Arms[j].Body.(ir.CallExpr); ok {
					fn(&ce.Call)
				}
			}
		}
	}
	if x, ok := ir.StatementExpr(st); ok {
		expr(x)
	}
}

func eachMatchIn(st ir.Statement, fn func(m *ir.Match)) {
	if x, ok := ir.StatementExpr(st); ok {
		if m, isMatch := x.(ir.MatchExpr); isMatch {
			fn(&m.Match)
		}
	}
}

// home は単位 index から見た名前空間 m の型置き場出力を返す。
func (e *emitter) home(index int, m string) (outputKey, bool) {
	list := e.view.Namespaces[m]
	for _, c := range list {
		if int(c.Index) == index {
			return outputKey{int(c.Index), m}, true
		}
	}
	for _, c := range list {
		if c.Base == e.view.Config.Base {
			return outputKey{int(c.Index), m}, true
		}
	}
	return outputKey{}, false
}

// edges は出力 k が import する出力一覧を返す（別単位は View に in がないため全 op 対象として数える）。
func (e *emitter) edges(k outputKey) []outputKey {
	inUnit := func(*ir.Op) bool { return true }
	if k.index == int(e.view.Config.Index) {
		inUnit = e.inUnit
	}
	var out []outputKey
	for _, m := range e.uses(k.ns, inUnit, true) {
		if to, ok := e.home(k.index, m); ok {
			out = append(out, to)
		}
	}
	return out
}

// checkImportCycle は自出力から BFS で最短の import 循環を検出して GO_REQ17 を報告する。
func (e *emitter) checkImportCycle() {
	self := outputKey{int(e.view.Config.Index), e.view.Viewer}
	prev := map[outputKey]outputKey{}
	queue := []outputKey{self}
	visited := map[outputKey]bool{self: true}
	for len(queue) > 0 {
		k := queue[0]
		queue = queue[1:]
		for _, to := range e.edges(k) {
			if to == self {
				path := []outputKey{k}
				for at := k; at != self; {
					at = prev[at]
					path = append(path, at)
				}
				var names []string
				for i := len(path) - 1; i >= 0; i-- {
					names = append(names, label(path[i]))
				}
				names = append(names, label(self))
				e.errorf(codeImportCycle, "", "型のパッケージどうしの import が循環している（型と、値の分類・op の分類が、互いの名前空間の型を使う）: %s。互いに使う型を、一方か、第三の名前空間に寄せる", strings.Join(names, " → "))
				return
			}
			if !visited[to] {
				visited[to] = true
				prev[to] = k
				queue = append(queue, to)
			}
		}
	}
}

func label(k outputKey) string {
	return fmt.Sprintf("%d 番目の [[emit]] の名前空間 %s", k.index, k.ns)
}
