package sema

import (
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// callCarrier はデコレータの implicit calls を集約する対象宣言（op / read / effect）。
type callCarrier struct {
	kind   siteKind
	sym    *symbol
	decl   *appSite
	params []paramSite
	out    *[]ir.CarriedCall
	read   *ir.Read
	effect *ir.Effect
}

// lowerCarriedCalls は宣言・引数に付いたデコレータの implicit calls を carried.calls に展開する（重複は残す）。
// implicit read/effect の相手には付与先の state / target・writes を当てはめる。作用の検証（DEC_REQ28）は check 側で行う。
func (a *analyzer) lowerCarriedCalls() {
	for _, c := range a.callCarriers {
		*c.out = []ir.CarriedCall{}
		if c.decl != nil {
			for i, l := range c.decl.lowered {
				a.carryCalls(c, l.generic, ir.DeclOrigin{Index: int64(i)})
			}
		}
		for _, p := range c.params {
			for i, l := range p.site.lowered {
				a.carryCalls(c, l.generic, ir.ParamOrigin{Param: p.name, Index: int64(i)})
			}
		}
	}
}

func (a *analyzer) carryCalls(c *callCarrier, dec *ir.Decorator, from ir.CarriedFrom) {
	if dec == nil {
		return
	}
	for _, callee := range dec.ImplicitCalls {
		cc := ir.CarriedCall{Callee: callee, From: from}
		switch x := callee.(type) {
		case ir.ReadCallee:
			if c.read != nil && a.implicitFQN(x.Read) {
				cc.State = c.read.State
			}
		case ir.EffectCallee:
			if named, ok := x.Effect.(ir.NamedEffect); ok && c.effect != nil && a.implicitFQN(named.Effect) {
				cc.Target = c.effect.Target
				cc.Writes = append([]string(nil), c.effect.Writes...)
			}
		}
		*c.out = append(*c.out, cc)
	}
}

func (a *analyzer) implicitFQN(fqn string) bool {
	sym := a.syms[fqn]
	return sym != nil && isImplicit(sym)
}

// lowerImplicitCalls はデコレータ宣言の implicit calls 節を解決する（RES_REQ4 / NS_REQ4 / NS_REQ5 / DEC_REQ26 / DEC_REQ27）。
// implicit 関数は export 不要で名前空間をまたいで参照できる。
func (a *analyzer) lowerImplicitCalls(s *symbol, d *ast.DecoratorDecl, dec *ir.Decorator, sc *scope) {
	dec.ImplicitCalls = []ir.Callee{}
	for _, c := range d.Clauses {
		ic, ok := c.(*ast.ImplicitCallsClause)
		if !ok {
			continue
		}
		for _, n := range ic.Calls {
			r, ok := a.resolve(n, sc, acCallPos)
			if !ok {
				continue
			}
			if r.kind == rStateOp {
				a.errorf("RES_REQ4", n.Span, "デコレータ %s の implicit calls に、状態の操作 %s は書けない（書けるのは、関数の名前: implicit の付いた関数、op、read、effect）", s.fqn, n.String())
				continue
			}
			var callee ir.Callee
			implicit := isImplicit(r.sym)
			switch r.sym.kind {
			case kindOp:
				if !implicit {
					a.checkNS5(r.sym, sc.ns, n.Span)
				}
				callee = ir.OpCallee{Op: r.sym.fqn}
			case kindRead:
				if implicit {
					a.checkDEC27(s, dec, r.sym, ir.TargetRead, "read fn", n)
				} else {
					a.checkNS6(r.sym, sc.ns, n.Span)
				}
				callee = ir.ReadCallee{Read: r.sym.fqn}
			case kindEffect:
				if implicit {
					a.checkDEC27(s, dec, r.sym, ir.TargetEffect, "effect fn", n)
				} else {
					a.checkNS6(r.sym, sc.ns, n.Span)
				}
				callee = ir.EffectCallee{Effect: ir.NamedEffect{Effect: r.sym.fqn}}
			default:
				continue
			}
			if !containsRef(dec.ImplicitCalls, callee) {
				dec.ImplicitCalls = append(dec.ImplicitCalls, callee)
			}
		}
	}
	a.checkDEC26(s, d)
}

// checkDEC27 は DEC_REQ27（implicit read/effect を書けるのは付与先が read/effect のみのデコレータ）を検査する。
func (a *analyzer) checkDEC27(s *symbol, dec *ir.Decorator, callee *symbol, want ir.DecoratorTarget, wantText string, n ast.QualifiedName) {
	only := len(dec.Targets) > 0
	for _, t := range dec.Targets {
		if t != want {
			only = false
		}
	}
	if only {
		return
	}
	a.errorf("DEC_REQ27", n.Span, "デコレータ %s の implicit calls に、implicit %s %s は書けない（書けるのは、付け先が %s だけのデコレータ。%s の付け先: %s）", s.fqn, wantText, callee.fqn, wantText, s.fqn, targetsString(dec)).
		Related = []diag.Related{related(callee.nameSpan, "%s %s の宣言", callee.kind, callee.fqn)}
}

// checkDEC26 は DEC_REQ26（本体あり decorator fn や非関数/非引数ターゲットでの implicit calls 禁止）を検査する。
func (a *analyzer) checkDEC26(s *symbol, d *ast.DecoratorDecl) {
	var first *ast.ImplicitCallsClause
	for _, c := range d.Clauses {
		if ic, ok := c.(*ast.ImplicitCallsClause); ok {
			first = ic
			break
		}
	}
	if first == nil {
		return
	}
	if d.Fn {
		if d.Body != nil {
			a.errorf("DEC_REQ26", first.ImplicitSpan, "本体のあるデコレータ %s に、implicit calls の節は書けない（本体で、相手を呼ぶ）", s.fqn)
		}
		return
	}
	for _, t := range d.For {
		if t == nil {
			continue
		}
		switch t.Kind {
		case ast.TargetOp, ast.TargetRead, ast.TargetEffect, ast.TargetParam:
			continue
		}
		a.errorf("DEC_REQ26", first.ImplicitSpan, "デコレータ %s に、implicit calls の節は書けない（for の形で implicit calls を持てるのは、付け先が、どれも op、read fn、effect fn、param の宣言。%s は関数でも、その引数でもない）", s.fqn, t.Kind)
		return
	}
}
