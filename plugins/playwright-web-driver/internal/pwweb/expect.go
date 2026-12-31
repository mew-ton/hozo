package pwweb

import (
	"slices"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// checks は、フローが op に付けた @e2e.expect のケースごとの確かめ方（PLAYWRIGHTWEB_REQ7・8）。キーは、ケースの FQN の辞書順。
func (g *generator) checks(op *ir.Op) ([]check, []string) {
	var out []check
	var els []string
	done := map[string]bool{}
	for _, e := range g.expects[op.Name] {
		key := e.c.Classify + "." + e.c.Case
		if done[key] {
			continue
		}
		done[key] = true
		m, ok := g.view(op, e)
		if !ok {
			continue
		}
		c := check{key: key}
		seen := map[string]bool{}
		for _, arm := range m.Arms {
			if !slices.Contains(arm.Cases, e.c.Case) {
				continue
			}
			for _, el := range g.rendered(op, arm, true) {
				c.visible = append(c.visible, el)
				seen[el] = true
			}
		}
		for _, arm := range m.Arms {
			if slices.Contains(arm.Cases, e.c.Case) {
				continue
			}
			for _, el := range g.rendered(op, arm, false) {
				if !seen[el] {
					c.hidden = append(c.hidden, el)
					seen[el] = true
				}
			}
		}
		for _, el := range append(slices.Clone(c.visible), c.hidden...) {
			if g.locator(el, nil) != "" {
				els = append(els, el)
			}
		}
		out = append(out, c)
	}
	slices.SortFunc(out, func(a, b check) int {
		if a.key < b.key {
			return -1
		}
		if a.key > b.key {
			return 1
		}
		return 0
	})
	return out, els
}

// view は、op の @ui.simulate の描画シミュレーションのうち、本体が e の分類で match する return 一つのものの match。
func (g *generator) view(op *ir.Op, e expectAt) (*ir.Match, bool) {
	var found []*ir.Match
	for _, a := range applications(op.Decorators, uiSimulate) {
		v, ok := ir.As[ir.Op](g.p.Lookup(refArg(a, "view")))
		if !ok || v.Body == nil || len(v.Body.Statements) != 1 {
			continue
		}
		ret, ok := v.Body.Statements[0].(ir.ReturnStmt)
		if !ok {
			continue
		}
		mx, ok := ret.Expr.(ir.MatchExpr)
		if !ok {
			continue
		}
		if _, owned := mx.Match.Subject.(ir.ClassifyOwnedSubject); owned && mx.Match.Classify == e.c.Classify {
			found = append(found, &mx.Match)
		}
	}
	switch len(found) {
	case 0:
		g.errorf(codeExpect, e.flow, "フロー %s が op %s の呼び出しに @%s(%s.%s) を付けたが、op の @%s に、%s で match する描画シミュレーションがない",
			e.flow, op.Name, e2eExpect, e.c.Classify, e.c.Case, uiSimulate, e.c.Classify)
		return nil, false
	case 1:
		return found[0], true
	}
	g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の、%s で match する描画シミュレーション二つ以上", op.Name, e.c.Classify)
	return nil, false
}

// rendered は、アームが描く要素。expected は、そのアームのケースを確かめるか（ui.renderWith の値は、まだ確かめられない）。
func (g *generator) rendered(op *ir.Op, arm ir.MatchArm, expected bool) []string {
	switch b := arm.Body.(type) {
	case ir.NoneBody:
		return nil
	case ir.CallExpr:
		oc, ok := b.Call.Callee.(ir.OpCallee)
		if ok && expected && oc.Op == uiRenderWith {
			g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の描画シミュレーションの、確かめるケースのアームの %s（値の確かめ方）", op.Name, uiRenderWith)
			return nil
		}
		if ok && (oc.Op == uiRender || oc.Op == uiRenderWith) {
			for _, arg := range b.Call.Args {
				if amb, ok := arg.Value.(ir.AmbientAtom); ok && arg.Param == "target" && len(amb.Path) == 0 {
					return []string{amb.Ambient}
				}
			}
		}
	}
	g.errorf(codeInternal, op.Name, "まだ実装していない: op %s の描画シミュレーションの、ui.render(要素) と none のほかのアーム", op.Name)
	return nil
}
