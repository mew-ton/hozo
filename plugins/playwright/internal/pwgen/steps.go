package pwgen

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// step は、フローの呼び出し一つ（PLAYWRIGHT_REQ4）。
type step struct {
	bind   string // val の名前。なければ空
	callee string // 操作の op の FQN
	actor  string // @prd.by のアクターの FQN
	with   *ir.RecordValue
	expect []string
	args   []string
}

// flowSteps は、フローの一歩の並び。
type flowSteps struct {
	flow  *ir.Op
	steps []step
}

// plan は、フローの一歩と、Actors・Usecases に出すもの。
type plan struct {
	flows    []flowSteps
	actors   []string            // @prd.by のアクター（辞書順）
	usecases map[string]*ir.Op   // 呼ぶ操作の op
	allowed  map[string][]string // 操作の op → @prd.usecase.of のアクター
}

// steps は、フローの本体を一歩の並びにし、PLAYWRIGHT_REQ6・11・13・14 と、まだ実装していない形を検査する。
func (g *generator) steps(flows []*ir.Op) *plan {
	pl := &plan{usecases: map[string]*ir.Op{}, allowed: map[string][]string{}}
	for _, f := range flows {
		if f.Body == nil {
			continue
		}
		g.checkCalls(f)
		if len(f.Params) > 0 {
			g.errorf(codeInternal, f.Name, "まだ実装していない: 引数を持つフロー %s", f.Name)
		}
		fs := flowSteps{flow: f}
		for _, st := range f.Body.Statements {
			if s, ok := g.statement(f, st, pl); ok {
				fs.steps = append(fs.steps, s)
			}
		}
		pl.flows = append(pl.flows, fs)
	}
	slices.Sort(pl.actors)
	return pl
}

func (g *generator) statement(f *ir.Op, st ir.Statement, pl *plan) (step, bool) {
	switch s := st.(type) {
	case ir.CallStmt:
		return g.call(f, s.Call, "", pl)
	case ir.ValStmt:
		if c, ok := s.Expr.(ir.CallExpr); ok {
			return g.call(f, c.Call, s.Name, pl)
		}
	case ir.ReturnStmt:
		if a, ok := s.Expr.(ir.AtomExpr); ok {
			if _, ok := a.Atom.(ir.NameAtom); ok {
				return step{}, false
			}
		}
	}
	g.errorf(codeInternal, f.Name, "まだ実装していない: フロー %s の、呼び出しと、呼び出しを入れる val と、名前を返す return のほかの文", f.Name)
	return step{}, false
}

func (g *generator) call(f *ir.Op, c ir.Call, bind string, pl *plan) (step, bool) {
	oc, ok := c.Callee.(ir.OpCallee)
	if !ok {
		return step{}, false
	}
	op, ok := ir.As[ir.Op](g.p.Lookup(oc.Op))
	if !ok || !has(op.Decorators, usecaseOf) {
		return step{}, false
	}
	actors := actorsOf(c.Decorators, prdBy)
	if len(actors) == 0 {
		g.errorf(codeCallActor, f.Name, "フローの op %s が、op %s を、@%s なしで呼ぶ（一歩を行うアクターが決まらない）", f.Name, oc.Op, prdBy)
		return step{}, false
	}
	s := step{bind: bind, callee: oc.Op, actor: actors[0]}
	for _, a := range applications(c.Decorators, e2eWith) {
		if r, ok := argOf(a, "params").(ir.RecordValue); ok && len(r.Fields) > 0 {
			s.with = &r
			if _, err := jsonOf(r); err != nil {
				g.errorf(codeInternal, f.Name, "まだ実装していない: @%s の値の %v", e2eWith, err)
			}
		}
	}
	if s.with != nil && g.examples[s.actor] == nil {
		g.errorf(codeWithExample, f.Name, "フローの op %s が、op %s を、@%s を付けて、@%s のないアクター %s で呼ぶ", f.Name, oc.Op, e2eWith, e2eExample, s.actor)
	}
	for _, a := range applications(c.Decorators, e2eExpect) {
		for _, arg := range a.Args {
			for _, cv := range caseValues(arg.Value) {
				s.expect = append(s.expect, cv.Classify+"."+cv.Case)
			}
		}
	}
	for _, arg := range c.Args {
		name, ok := arg.Value.(ir.NameAtom)
		if !ok || len(name.Path) != 1 {
			g.errorf(codeInternal, f.Name, "まだ実装していない: フロー %s の、op %s の、名前でない引数 %s", f.Name, oc.Op, arg.Param)
			return step{}, false
		}
		s.args = append(s.args, name.Path[0])
	}
	pl.usecases[oc.Op] = op
	pl.allowed[oc.Op] = actorsOf(op.Decorators, usecaseOf)
	for _, a := range actors {
		if !slices.Contains(pl.actors, a) {
			pl.actors = append(pl.actors, a)
		}
	}
	return s, true
}

// checkCalls は、フローの配線の呼び出しの先（PLAYWRIGHT_REQ11）と、@prd.by のアクター（PLAYWRIGHT_REQ13）を検査する。
func (g *generator) checkCalls(f *ir.Op) {
	check := func(call ir.Call) {
		switch c := call.Callee.(type) {
		case ir.OpCallee:
			if callee, ok := ir.As[ir.Op](g.p.Lookup(c.Op)); ok && has(callee.Decorators, usecaseOf) {
				allowed := actorsOf(callee.Decorators, usecaseOf)
				for _, a := range actorsOf(call.Decorators, prdBy) {
					if !slices.Contains(allowed, a) {
						g.errorf(codeFlowBy, f.Name, "フローの op %s が、op %s を、アクター %s で呼ぶが、%s の @%s に、%s がない", f.Name, c.Op, a, c.Op, usecaseOf, a)
					}
				}
				return
			}
			g.errorf(codeFlowCalls, f.Name, "フローの op %s が、op %s を呼ぶが、@%s が付いていない（フローが呼べるのは、操作の op だけ）", f.Name, c.Op, usecaseOf)
		case ir.ReadCallee:
			g.errorf(codeFlowCalls, f.Name, "フローの op %s が、read %s を呼ぶ（フローが呼べるのは、操作の op だけ）", f.Name, c.Read)
		case ir.EffectCallee:
			g.errorf(codeFlowCalls, f.Name, "フローの op %s が、効果 %s を呼ぶ（フローが呼べるのは、操作の op だけ）", f.Name, c.String())
		}
	}
	ir.WalkStatements(f.Body.Statements, func(st ir.Statement) {
		expr, ok := ir.StatementExpr(st)
		if !ok {
			return
		}
		switch e := expr.(type) {
		case ir.CallExpr:
			check(e.Call)
		case ir.MatchExpr:
			for _, arm := range e.Match.Arms {
				if body, ok := arm.Body.(ir.CallExpr); ok {
					check(body.Call)
				}
			}
		}
	})
}

// chains は、@e2e.after でつないだフローの鎖を、頭のフローの宣言の順に返し、PLAYWRIGHT_REQ8 を検査する。
func (g *generator) chains(flows []*ir.Op) [][]*ir.Op {
	byName := map[string]*ir.Op{}
	for _, f := range flows {
		byName[f.Name] = f
	}
	next := map[string]*ir.Op{}
	rejected := map[string]bool{}
	var heads []*ir.Op
	for _, f := range flows {
		afters := applications(f.Decorators, e2eAfter)
		if len(afters) == 0 {
			heads = append(heads, f)
			continue
		}
		ref, _ := argOf(afters[0], "flow").(ir.RefValue)
		prev := byName[ref.Target]
		switch {
		case prev == nil:
			rejected[f.Name] = true
			g.errorf(codeAfter, f.Name, "フロー %s の @%s の先 %s は、名前空間 %s のフローでない", f.Name, e2eAfter, ref.Target, g.view.Viewer)
		case next[prev.Name] != nil:
			rejected[f.Name] = true
			g.errorf(codeAfter, f.Name, "フロー %s と %s が、どちらも、%s の後に続く（鎖は一本）", next[prev.Name].Name, f.Name, prev.Name)
		default:
			next[prev.Name] = f
		}
	}
	var chains [][]*ir.Op
	reached := map[string]bool{}
	for _, h := range heads {
		var chain []*ir.Op
		for f := h; f != nil; f = next[f.Name] {
			chain = append(chain, f)
			reached[f.Name] = true
		}
		chains = append(chains, chain)
	}
	for _, f := range flows {
		if !reached[f.Name] && !rejected[f.Name] && len(applications(f.Decorators, e2eAfter)) > 0 {
			g.errorf(codeAfter, f.Name, "フロー %s の @%s が、輪になる", f.Name, e2eAfter)
		}
	}
	return chains
}

func joinNames(chain []*ir.Op) string {
	names := make([]string, len(chain))
	for i, f := range chain {
		names[i] = f.Name
	}
	return strings.Join(names, " -> ")
}
