package sema

import (
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、デコレータの implicit calls（main/spec/grammar.hozo「decorator の宣言」、main/spec/check.hozo「デコレータが運ぶ `implicit calls`」。
// 決定 LANG_ADR430、LANG_ADR76）: 宣言の側の相手の解決と、付けた先に運ぶ呼び出し（carried.calls）。

// callCarrier は、デコレータの implicit calls が運ぶ呼び出しを集める宣言一つ（op、read、effect）。
type callCarrier struct {
	kind siteKind
	sym  *symbol
	// decl は、宣言に付けたデコレータの適用の場所（付いていなければ nil）。params は、引数ごとの適用の場所（引数の順）。
	decl   *appSite
	params []paramSite
	out    *[]ir.CarriedCall
	// read と effect は、付けた先が read か effect のとき、その宣言（implicit read fn / implicit effect fn の相手に、宛先を当てはめる）。
	read   *ir.Read
	effect *ir.Effect
}

// lowerCarriedCalls は、各宣言の carried.calls を作る（main/spec/check.hozo「デコレータが運ぶ `implicit calls`」の「運ばれる呼び出し」）:
// 宣言に付いたデコレータ（書いた順）、各引数に付いたデコレータ（引数の順、書いた順）の implicit calls の要素を、書いた順に並べる。
// 重複は、寄せない。相手が implicit read fn なら付けた先の Read.state を、implicit effect fn なら付けた先の Effect.target と
// Effect.writes を当てはめる。相手の作用で断るもの（DEC_REQ28）と、効果の throws に加わる例外は、計算の後（main/internal/check）。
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

// carryCalls は、適用一つ（その宣言 dec）の implicit calls の要素を、c.out に足す。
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

// implicitFQN は、FQN が fqn の宣言が、implicit の付いた関数か。
func (a *analyzer) implicitFQN(fqn string) bool {
	sym := a.syms[fqn]
	return sym != nil && isImplicit(sym)
}

// lowerImplicitCalls は、デコレータの宣言の implicit calls の節（plugins/language/spec/ir-spec.hozo「decorator」の implicitCalls。書いた順、
// 重複は最初の出現に寄せる）。相手は、デコレータを宣言した名前空間で解決する（main/spec/resolve.hozo「位置ごとに受け付ける種類」）。
//   - implicit fn / implicit read fn / implicit effect fn は、名前空間をまたいで書ける（export は要らない）。
//   - 通常の op: 別の名前空間の、export のない op なら NS_REQ4。通常の read と effect: 別の名前空間なら NS_REQ5。
//   - 直に書いた「状態.操作」は、受け付けない（RES_REQ4）。
//   - DEC_REQ27: implicit read fn を書けるのは、付け先が read fn だけのデコレータ。implicit effect fn は、effect fn だけ。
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

// checkDEC27 は DEC_REQ27（main/spec/check.hozo「デコレータが運ぶ `implicit calls`」）: implicit read fn（implicit effect fn）の相手 callee を
// implicit calls に書いたデコレータ dec の付け先が、read fn（effect fn）だけでない。位置は、その要素の名前。Related に、相手の宣言。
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

// checkDEC26 は DEC_REQ26（main/spec/grammar.hozo「decorator の宣言」）: implicit calls の節を、本体のある decorator fn か、付け先に
// 関数（op、read fn、effect fn）とその引数（param）でないものを並べた for の形に、書いた。位置は、最初の implicit calls の節の頭の implicit。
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
