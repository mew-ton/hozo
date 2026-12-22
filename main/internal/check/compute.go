package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Compute は全 op の Op.Signature（Sig(O, ns(O))）と全呼び出しの Call.Bound を計算する（循環 op は葉扱い: WIRE_REQ7）。
func Compute(p *ir.Program) {
	ix := newIndex(p)
	c := newComputer(ix, &reporter{}, nil)
	c.computeAll()
}

type sigKey struct{ op, viewer string }

// sigState は Sig(O, v) の見る側依存部分（R と pure は見る側非依存のため computer が保持）。
type sigState struct {
	E    []string                                   // 例外の列
	F    []ir.EffectRef                             // 効果の列
	rel  map[string]map[ir.EffectRef]ir.EffectState // rel[X][e]。ないものは unknown
	succ map[ir.EffectRef]ir.EffectState            // succ[e]。ないものは kept
}

func newSigState() *sigState {
	return &sigState{rel: map[string]map[ir.EffectRef]ir.EffectState{}, succ: map[ir.EffectRef]ir.EffectState{}}
}

func (s *sigState) clone() *sigState {
	out := newSigState()
	out.E = append([]string(nil), s.E...)
	out.F = append([]ir.EffectRef(nil), s.F...)
	for x, m := range s.rel {
		out.rel[x] = map[ir.EffectRef]ir.EffectState{}
		for e, st := range m {
			out.rel[x][e] = st
		}
	}
	for e, st := range s.succ {
		out.succ[e] = st
	}
	return out
}

func (s *sigState) hasE(x string) bool       { return contains(s.E, x) }
func (s *sigState) hasF(e ir.EffectRef) bool { return contains(s.F, e) }

func (s *sigState) addE(x string)       { s.E = appendUnique(s.E, x) }
func (s *sigState) addF(e ir.EffectRef) { s.F = appendUnique(s.F, e) }

func (s *sigState) removeE(x string) {
	out := s.E[:0:0]
	for _, y := range s.E {
		if y != x {
			out = append(out, y)
		}
	}
	s.E = out
	delete(s.rel, x)
}

func (s *sigState) relOf(x string, e ir.EffectRef) ir.EffectState {
	if m, ok := s.rel[x]; ok {
		if st, ok := m[e]; ok {
			return st
		}
	}
	return ir.Unknown
}

func (s *sigState) setRel(x string, e ir.EffectRef, st ir.EffectState) {
	m, ok := s.rel[x]
	if !ok {
		m = map[ir.EffectRef]ir.EffectState{}
		s.rel[x] = m
	}
	m[e] = st
}

func (s *sigState) succOf(e ir.EffectRef) ir.EffectState {
	if st, ok := s.succ[e]; ok {
		return st
	}
	return ir.Kept
}

// signature は relations を E×F 順、successEffects を F 順に並べて ir.Signature に変換する。
func (s *sigState) signature() ir.Signature {
	sig := ir.Signature{Exceptions: append([]string{}, s.E...), Effects: append([]ir.EffectRef{}, s.F...)}
	sig.Relations = make([]ir.SignatureRelation, 0, len(s.E)*len(s.F))
	for _, x := range s.E {
		for _, e := range s.F {
			sig.Relations = append(sig.Relations, ir.SignatureRelation{Exception: x, Effect: e, State: s.relOf(x, e)})
		}
	}
	sig.SuccessEffects = make([]ir.SuccessEffect, 0, len(s.F))
	for _, e := range s.F {
		sig.SuccessEffects = append(sig.SuccessEffects, ir.SuccessEffect{Effect: e, State: s.succOf(e)})
	}
	return sig
}

// relationState は ThrowsClause の relations から例外 x 時の効果状態を決める（prevents / keeps 混在は unknown。REL_REQ4 は sema が報告）。
func relationState(clauses []ir.ThrowsClause, x string, subst func(string) []string) ir.EffectState {
	prevents, keeps := false, false
	for _, cl := range clauses {
		found := false
		for _, y := range cl.Exceptions {
			if contains(subst(y), x) {
				found = true
				break
			}
		}
		if !found {
			continue
		}
		for _, r := range cl.Relations {
			switch r.Kind {
			case ir.Prevents:
				prevents = true
			case ir.Keeps:
				keeps = true
			}
		}
	}
	switch {
	case prevents && keeps:
		return ir.Unknown
	case prevents:
		return ir.Prevented
	case keeps:
		return ir.Kept
	}
	return ir.Unknown
}

func identity(s string) []string { return []string{s} }

func declared(o *ir.Op) []string {
	var out []string
	for _, cl := range o.Throws {
		for _, x := range cl.Exceptions {
			out = appendUnique(out, x)
		}
	}
	return out
}

// callRef は配線の呼び出し（アーム本体の throw も例外のみの呼び出しとして扱う）。
type callRef struct {
	row   int     // 行（0 始まり）
	arm   int     // match のアーム（アームでなければ -1）
	call  ir.Call // 呼び出し（写し）
	throw string  // アームの本体の throw の例外。呼び出しなら空
	stmt  ir.Span // 行の位置
	// rethrow は `throw e` の e（例外 match アーム内なら classify / cases で当たる例外に絞る）。
	rethrow  string
	classify string
	cases    []string
}

// row は配線の本体の一行。
type row struct {
	calls     []callRef
	isMatch   bool
	loops     []int
	armBodies []ir.ArmBody
	regions   []region
	caught    string
	classify  string
	span      ir.Span
	match     int
}

// catcher はこの行の例外を受ける最内 try の番号（なければ -1）。
func (r row) catcher() int {
	for k := len(r.regions) - 1; k >= 0; k-- {
		if !r.regions[k].isArm() && !r.regions[k].catch {
			return r.regions[k].try
		}
	}
	return -1
}

// tryOf はこの行から見える受けた例外 name の最内 catch の try 番号（なければ -1）。
func (r row) tryOf(name string, tries []tryInfo) int {
	for k := len(r.regions) - 1; k >= 0; k-- {
		if !r.regions[k].isArm() && r.regions[k].catch && tries[r.regions[k].try].name == name {
			return r.regions[k].try
		}
	}
	return -1
}

// rowsOf は配線の文を式を持つ行に分解する（空 val / disjoint / for 自体は行にならない）。
func rowsOf(w *ir.Wiring) []row {
	rows, _ := rowsAndTries(w)
	return rows
}

func throwRef(i, arm int, body ir.ThrowBody, stmt ir.Span) (callRef, bool) {
	cr := callRef{row: i, arm: arm, call: ir.Call{Args: body.Args, Span: body.Span}, stmt: stmt}
	switch {
	case body.Caught != nil:
		cr.rethrow = ir.Val(body.Caught)
	case body.Exception != "":
		cr.throw = body.Exception
	default:
		return cr, false
	}
	return cr, true
}

func rowsAndTries(w *ir.Wiring) ([]row, []tryInfo) {
	if w == nil {
		return nil, nil
	}
	rows := make([]row, 0, len(w.Statements))
	tries := walkAll(w.Statements, func(st ir.Statement, loops []int, regions []region, match int) {
		if ts, isThrow := st.(ir.ThrowStmt); isThrow {
			r := row{loops: loops, regions: regions, match: -1}
			if cr, ok := throwRef(len(rows), -1, ts.Throw, ts.Span); ok {
				r.calls = append(r.calls, cr)
			}
			rows = append(rows, r)
			return
		}
		expr, span, ok := stmtExpr(st)
		if !ok {
			return
		}
		i := len(rows)
		r := row{loops: loops, regions: regions, match: match}
		switch e := expr.(type) {
		case ir.CallExpr:
			r.calls = append(r.calls, callRef{row: i, arm: -1, call: e.Call, stmt: span})
		case ir.MatchExpr:
			r.isMatch = true
			if cs, isCaught := e.Match.Subject.(ir.CaughtSubject); isCaught {
				r.caught, r.classify, r.span = cs.Name, e.Match.Classify, e.Match.Span
			}
			for j, arm := range e.Match.Arms {
				r.armBodies = append(r.armBodies, arm.Body)
				switch body := arm.Body.(type) {
				case ir.CallExpr:
					r.calls = append(r.calls, callRef{row: i, arm: j, call: body.Call, stmt: span})
				case ir.ThrowBody:
					if cr, ok := throwRef(i, j, body, span); ok {
						if cr.rethrow != "" && r.caught == cr.rethrow {
							cr.classify, cr.cases = r.classify, arm.Cases
						}
						r.calls = append(r.calls, cr)
					}
				}
			}
		}
		rows = append(rows, r)
	})
	return rows, tries
}

func mapCalls(w *ir.Wiring, fn func(c *ir.Call)) {
	if w == nil {
		return
	}
	var mapExpr func(e ir.Expr) ir.Expr
	mapStmt := func(st ir.Statement) ir.Statement {
		expr, _, ok := stmtExpr(st)
		if !ok {
			return st
		}
		return withExpr(st, mapExpr(expr))
	}
	mapExpr = func(e ir.Expr) ir.Expr {
		switch x := e.(type) {
		case ir.CallExpr:
			fn(&x.Call)
			return x
		case ir.MatchExpr:
			arms := mapArmBlocks(x.Match.Arms, mapStmt, mapExpr)
			for j := range arms {
				if ce, ok := arms[j].Body.(ir.CallExpr); ok {
					fn(&ce.Call)
					arms[j].Body = ce
				}
			}
			x.Match.Arms = arms
			return x
		}
		return e
	}
	mapStmts(w.Statements, mapStmt)
}

type exSource struct {
	ref callRef
	sig *sigState // Sc
}

// bodyInfo は配線本体の行・Sc・例外と出どころの集計。
type bodyInfo struct {
	rows    []row
	sigs    [][]*sigState         // rows と同じ並びの Sc
	thrown  []string              // ∪ Sc.exceptions（出現順）
	sources map[string][]exSource // 例外 → 出どころ
	tries   []tryInfo
	caught  [][]string
	// unclassified は例外 match でどのケースにも当たらない例外（MATCH_REQ9）。
	unclassified []unclassified
}

type unclassified struct {
	span       ir.Span
	classify   string
	exceptions []string
}

// computer は Sig(O, v) をメモしながら計算する（診断は v = ns(O) のみで報告）。
type computer struct {
	ix     *index
	r      *reporter
	memo   map[sigKey]*sigState
	cyclic map[string]bool // 循環に含まれる op（本体を無視する）
	bodies map[string]*bodyInfo
	binds  *bindTable
	reads  map[string][]string
	pure   map[string]bool
	// before は、op ごとの、デコレータを当てる前の型（op の名前空間から見たもの）。
	before map[*ir.Op]before
	// proceed はデコレータ本体計算中の、包んだ op のそこまでの Sig。
	proceed *sigState
	outer   map[string]ir.Signature
}

func newComputer(ix *index, r *reporter, outer map[string]ir.Signature) *computer {
	c := &computer{
		ix: ix, r: r, outer: outer, memo: map[sigKey]*sigState{}, cyclic: map[string]bool{}, bodies: map[string]*bodyInfo{},
		reads: map[string][]string{}, pure: map[string]bool{}, before: map[*ir.Op]before{},
	}
	c.binds = newBindTable(ix)
	return c
}

// computeAll は WIRE_REQ7 検出・Call.Bound・Signature を順に計算する（R が bind 状態を含むため Call.Bound を先に埋める）。
func (c *computer) computeAll() {
	c.detectCycles()
	c.fillBound()
	c.carryToDecls()
	for i, o := range c.ix.ops {
		o.Signature = c.signature(o, c.ix.opsNS[i])
		c.fillBefore(o)
		c.ix.store(i)
	}
}

func (c *computer) signature(o *ir.Op, viewer string) ir.Signature {
	if o.Project != nil {
		return c.carried(o, viewer)
	}
	sig := c.sig(o, viewer).signature()
	sig.Reads = append([]string{}, c.readsOf(o)...)
	sig.Pure = c.pureOf(o)
	return sig
}

// detectCycles は呼び出しグラフの強連結成分から循環を検出して WIRE_REQ7 を出し、循環 op を葉扱いとする。
func (c *computer) detectCycles() {
	ix := c.ix
	index := map[string]int{}
	low := map[string]int{}
	onStack := map[string]bool{}
	var stack []string
	counter := 0
	edges := func(fqn string) []string {
		var out []string
		o := ix.op(fqn)
		if o == nil {
			return nil
		}
		bodies := []*ir.Wiring{o.Body}
		for _, d := range ix.bodiedDecorators(o) {
			bodies = append(bodies, d.Body)
		}
		for _, body := range bodies {
			for _, r := range rowsOf(body) {
				for _, cr := range r.calls {
					if name := cr.call.CalledOp(); ix.op(name) != nil {
						out = appendUnique(out, name)
					}
				}
			}
		}
		for _, callee := range o.Calls {
			if oc, ok := callee.(ir.OpCallee); ok && ix.op(oc.Op) != nil {
				out = appendUnique(out, oc.Op)
			}
		}
		return out
	}
	var visit func(fqn string)
	visit = func(fqn string) {
		index[fqn] = counter
		low[fqn] = counter
		counter++
		stack = append(stack, fqn)
		onStack[fqn] = true
		for _, to := range edges(fqn) {
			if _, seen := index[to]; !seen {
				visit(to)
				if low[to] < low[fqn] {
					low[fqn] = low[to]
				}
			} else if onStack[to] && index[to] < low[fqn] {
				low[fqn] = index[to]
			}
		}
		if low[fqn] != index[fqn] {
			return
		}
		var scc []string
		for {
			top := stack[len(stack)-1]
			stack = stack[:len(stack)-1]
			onStack[top] = false
			scc = append(scc, top)
			if top == fqn {
				break
			}
		}
		if len(scc) > 1 || contains(edges(fqn), fqn) {
			c.reportCycle(scc)
		}
	}
	for _, o := range ix.ops {
		if _, seen := index[o.Name]; !seen {
			visit(o.Name)
		}
	}
}

func (c *computer) reportCycle(scc []string) {
	var members []*ir.Op
	for _, o := range c.ix.ops {
		if contains(scc, o.Name) {
			members = append(members, o)
			c.cyclic[o.Name] = true
		}
	}
	checkWire7(members, c.r)
}

func (c *computer) sig(o *ir.Op, viewer string) *sigState {
	key := sigKey{o.Name, viewer}
	if s, ok := c.memo[key]; ok {
		return s
	}
	if o.Project != nil {
		s := carriedSig(c.carried(o, viewer))
		c.memo[key] = s
		return s
	}
	ns := c.ix.namespaceOf(o.Name)
	emit := viewer == ns
	s := newSigState()
	c.memo[key] = s // 循環の保険。detectCycles が循環を葉にしているので、ここには戻らない
	switch {
	case c.cyclic[o.Name] || o.Body == nil && len(o.Calls) == 0:
		c.leafStep0(o, s)
	case o.Body == nil:
		c.callsStep0(o, ns, s, emit)
	default:
		c.wiringStep0(o, ns, s, emit)
	}
	c.decoratorSteps(o, ns, viewer, s, emit)
	return s
}

// carried は別プロジェクト op の署名（内向きは Op.Signature、外向きは Checker.Outer）。
func (c *computer) carried(o *ir.Op, viewer string) ir.Signature {
	if viewer != c.ix.namespaceOf(o.Name) {
		if sig, ok := c.outer[o.Name]; ok {
			return sig
		}
	}
	return o.Signature
}

// carriedSig は別プロジェクト op の計算済み Signature をそのまま sigState に復元する（再計算しない）。
func carriedSig(sig ir.Signature) *sigState {
	s := newSigState()
	for _, x := range sig.Exceptions {
		s.addE(x)
	}
	for _, e := range sig.Effects {
		s.addF(e)
	}
	for _, r := range sig.Relations {
		s.setRel(r.Exception, r.Effect, r.State)
	}
	for _, e := range sig.SuccessEffects {
		s.succ[e.Effect] = e.State
	}
	return s
}

// leafStep0 は葉 op（および循環 op: WIRE_REQ7）の初期 Sig を計算する（STATE_REQ5 の葉は Op.effects も含める）。
func (c *computer) leafStep0(o *ir.Op, s *sigState) {
	for _, x := range declared(o) {
		s.addE(x)
	}
	fill := func(effects []ir.EffectRef) {
		for _, e := range effects {
			s.addF(e)
		}
		for _, x := range s.E {
			for _, e := range s.F {
				s.setRel(x, e, relationState(o.Throws, x, identity))
			}
		}
		for _, e := range s.F {
			s.succ[e] = ir.Kept
		}
	}
	fill(o.Effects)
	c.keepBefore(o, nil, s)
	fill(o.Carried.Effects)
	c.addCarriedThrows(o, s)
	c.addCarriedCalls(o, s)
}

// inCases は例外 x が例外分類 classify の cases に当たるか。
func (c *computer) inCases(classify string, cases []string, x string) bool {
	cl, ok := ir.As[ir.Classify](c.ix.decls[classify])
	if !ok {
		return false
	}
	name, hit := cl.CaseOfException(x)
	return hit && contains(cases, name)
}

// reportUnclassified は MATCH_REQ9（例外 match で分類のどのケースにも当たらない例外）。
func (c *computer) reportUnclassified(info *bodyInfo, o *ir.Op, app *ir.Application) {
	for _, u := range info.unclassified {
		data := map[string]any{"unclassified": u.exceptions}
		if app != nil {
			c.r.report(diag.Error, "MATCH_REQ9", app.Span, sprintf("@%s の本体の、受けた例外の match で、op %s が投げうる例外 %s が、classify %s のどのケースにも当たらない", shortName(app.Decorator), o.Name, joinNames(u.exceptions), u.classify),
				[]related{{span: u.span, msg: "受けた例外の match"}}, data)
			continue
		}
		c.r.report(diag.Error, "MATCH_REQ9", u.span, sprintf("try のブロックが投げうる例外 %s が、classify %s のどのケースにも当たらない（ケースに足すか、残りのケース any exception as else を足す）", joinNames(u.exceptions), u.classify), nil, data)
	}
}

func (c *computer) wiringStep0(o *ir.Op, ns string, s *sigState, emit bool) {
	info := c.blockStep(o.Body, ns, s, declared(o), o.Throws)
	if emit {
		c.reportUnclassified(info, o, nil)
	}
	inferred := append([]ir.EffectRef{}, s.F...)
	c.addWritten(o, s)
	if emit {
		c.keepBefore(o, inferred, s)
	}
	c.addCarried(o, s)
	c.bodies[o.Name] = info
	if emit {
		checkRel4(o, s, c.r)
	}
}

// blockStep は配線本体またはデコレータ本体の文列から E / F / rel / succ を計算する。
func (c *computer) blockStep(body *ir.Wiring, ns string, s *sigState, written []string, throws []ir.ThrowsClause) *bodyInfo {
	info := &bodyInfo{sources: map[string][]exSource{}}
	info.rows, info.tries = rowsAndTries(body)
	info.caught = make([][]string, len(info.tries))
	info.sigs = make([][]*sigState, len(info.rows))
	// try の行が catch の行より先に来るため、throw e を見る時点で受ける例外集合は確定している
	for i, r := range info.rows {
		for _, cr := range r.calls {
			var sc *sigState
			if cr.rethrow != "" {
				sc = newSigState()
				if t := r.tryOf(cr.rethrow, info.tries); t >= 0 {
					for _, x := range info.caught[t] {
						if cr.classify == "" || c.inCases(cr.classify, cr.cases, x) {
							sc.addE(x)
						}
					}
				}
			} else {
				sc = c.callSig(cr, ns)
			}
			info.sigs[i] = append(info.sigs[i], sc)
			if t := r.catcher(); t >= 0 && sc != nil {
				for _, x := range sc.E {
					info.caught[t] = appendUnique(info.caught[t], x)
				}
			}
		}
		if r.caught != "" {
			if cl, ok := ir.As[ir.Classify](c.ix.decls[r.classify]); ok && cl.IsExceptionClass() {
				if t := r.tryOf(r.caught, info.tries); t >= 0 {
					var missing []string
					for _, x := range info.caught[t] {
						if _, hit := cl.CaseOfException(x); !hit {
							missing = append(missing, x)
						}
					}
					if len(missing) > 0 {
						info.unclassified = append(info.unclassified, unclassified{span: r.span, classify: r.classify, exceptions: missing})
					}
				}
			}
		}
	}
	for i := range info.rows {
		for _, sc := range info.sigs[i] {
			if sc == nil {
				continue
			}
			for _, e := range sc.F {
				s.addF(e)
			}
		}
	}
	for i, r := range info.rows {
		if r.catcher() >= 0 {
			continue // try のブロックの中: 出どころにならない
		}
		for j, sc := range info.sigs[i] {
			if sc == nil {
				continue
			}
			for _, x := range sc.E {
				info.thrown = appendUnique(info.thrown, x)
				s.addE(x)
				info.sources[x] = append(info.sources[x], exSource{ref: r.calls[j], sig: sc})
			}
		}
	}
	for _, x := range written {
		s.addE(x)
	}
	rowHas := func(e ir.EffectRef, j int) bool {
		for _, sc := range info.sigs[j] {
			if sc != nil && sc.hasF(e) {
				return true
			}
		}
		return false
	}
	// tryRel は文 j の呼び出しを文 i から見た実行確実性（ranSurely / ranMaybe / ranNever）を返す。
	// 文 j < i でも囲む for が文 i を囲まない場合や共通の for を持つ場合は ranMaybe（unknown）になる。
	const (
		ranSurely = iota
		ranMaybe
		ranNever
	)
	tryRel := func(j, i int) int {
		res := ranSurely
		for _, rg := range info.rows[j].regions {
			if rg.isArm() {
				// 同じ match の別アームは通らない
				for _, ri := range info.rows[i].regions {
					if ri.isArm() && ri.match == rg.match && ri.arm != rg.arm {
						return ranNever
					}
				}
				continue
			}
			same, sameTry := false, false
			for _, ri := range info.rows[i].regions {
				if ri == rg {
					same = true
				}
				if !ri.isArm() && ri.try == rg.try {
					sameTry = true
				}
			}
			switch {
			case same:
			case sameTry:
				res = ranMaybe // try のブロックと、catch のブロック
			case info.tries[rg.try].never && rg.catch:
				return ranNever // catch が動けば、文 i には、来ない
			case info.tries[rg.try].never:
			default:
				res = ranMaybe
			}
		}
		return res
	}
	before := func(e ir.EffectRef, i int) bool {
		for j := 0; j < i; j++ {
			if rowHas(e, j) && subset(info.rows[j].loops, info.rows[i].loops) && tryRel(j, i) == ranSurely {
				return true
			}
		}
		return false
	}
	maybe := func(e ir.EffectRef, i int) bool {
		for j := range info.rows {
			if !rowHas(e, j) {
				continue
			}
			tr := tryRel(j, i)
			if tr == ranNever {
				continue
			}
			if j < i && (tr == ranMaybe || !subset(info.rows[j].loops, info.rows[i].loops)) {
				return true
			}
			if shares(info.rows[j].loops, info.rows[i].loops) {
				return true
			}
		}
		return false
	}
	for _, x := range s.E {
		srcs := info.sources[x]
		for _, e := range s.F {
			if len(srcs) == 0 {
				s.setRel(x, e, relationState(throws, x, identity))
				continue
			}
			var state ir.EffectState
			for k, src := range srcs {
				var st ir.EffectState
				switch {
				case before(e, src.ref.row):
					st = ir.Kept
				case src.sig.hasF(e) && src.sig.relOf(x, e) == ir.Kept:
					st = ir.Kept
				case maybe(e, src.ref.row):
					st = ir.Unknown
				case src.sig.hasF(e):
					st = src.sig.relOf(x, e)
				default:
					st = ir.Prevented
				}
				if k == 0 {
					state = st
				} else if st != state {
					state = ir.Unknown
				}
			}
			s.setRel(x, e, state)
		}
	}
	// 返らないアーム（throw / never op）は成功しないため succ から除外する
	matchRows := map[int]int{}
	for i, r := range info.rows {
		if r.match >= 0 {
			matchRows[r.match] = i
		}
	}
	for _, e := range s.F {
		kept, prevented, other := 0, 0, 0
		partial := false
		armsWith := map[int]map[int]bool{}
		markArm := func(i, arm int) {
			if armsWith[i] == nil {
				armsWith[i] = map[int]bool{}
			}
			armsWith[i][arm] = true
		}
		for i, r := range info.rows {
			// 返らない catch 内なら成功時に動かないため prevented、通常 catch の try/catch 内は unknown
			inFailing, inUnsure := false, false
			for _, rg := range r.regions {
				if rg.isArm() {
					continue
				}
				switch {
				case rg.catch && info.tries[rg.try].never:
					inFailing = true
				case !info.tries[rg.try].never:
					inUnsure = true
				}
			}
			for j, sc := range info.sigs[i] {
				if sc == nil || !sc.hasF(e) || c.neverReturns(r.calls[j]) {
					continue
				}
				if r.isMatch && r.calls[j].arm >= 0 {
					markArm(i, r.calls[j].arm)
				}
				for _, rg := range r.regions {
					if rg.isArm() {
						markArm(matchRows[rg.match], rg.arm)
					}
				}
				if inFailing {
					prevented++
					continue
				}
				if inUnsure {
					other++
					continue
				}
				if len(r.loops) > 0 {
					other++
					continue
				}
				switch sc.succOf(e) {
				case ir.Kept:
					kept++
				case ir.Prevented:
					prevented++
				default:
					other++
				}
			}
		}
		for i, arms := range armsWith {
			if len(arms) < c.returningArms(info.rows[i]) {
				partial = true
			}
		}
		switch {
		case partial || other > 0:
			s.succ[e] = ir.Unknown
		case prevented == 0:
			s.succ[e] = ir.Kept
		case kept == 0:
			s.succ[e] = ir.Prevented
		default:
			s.succ[e] = ir.Unknown
		}
	}
	return info
}

// effectsWithoutClause は effects 節を除いて計算した F を返す（EFF_REQ2。メモは変えない）。
func (c *computer) effectsWithoutClause(o *ir.Op, ns string) []ir.EffectRef {
	bare := *o
	bare.Effects = nil
	saved, had := c.bodies[o.Name]
	s := newSigState()
	if o.Body == nil {
		c.callsStep0(&bare, ns, s, false)
		c.decoratorSteps(&bare, ns, ns, s, false)
		return s.F
	}
	c.wiringStep0(&bare, ns, s, false)
	if had {
		c.bodies[o.Name] = saved
	} else {
		delete(c.bodies, o.Name)
	}
	c.decoratorSteps(&bare, ns, ns, s, false)
	return s.F
}

// addWritten は本体が行き着かない Op.effects の効果を末尾に足す（本体に既にある効果は変えない）。
func (c *computer) addWritten(o *ir.Op, s *sigState) {
	for _, e := range o.Effects {
		if s.hasF(e) {
			continue
		}
		s.addF(e)
		for _, x := range s.E {
			s.setRel(x, e, relationState(o.Throws, x, identity))
		}
		s.succ[e] = ir.Kept
	}
}

// addCarried は Op.carried.effects を足す（デコレータの発火位置は未規定のため、本体と状態が違えば unknown）。
func (c *computer) addCarried(o *ir.Op, s *sigState) {
	for _, e := range o.Carried.Effects {
		inBody := s.hasF(e)
		s.addF(e)
		for _, x := range s.E {
			st := relationState(o.Throws, x, identity)
			if inBody && s.relOf(x, e) != st {
				st = ir.Unknown
			}
			s.setRel(x, e, st)
		}
		if inBody && s.succOf(e) != ir.Kept {
			s.succ[e] = ir.Unknown
		} else {
			s.succ[e] = ir.Kept
		}
	}
	c.addCarriedThrows(o, s)
	c.addCarriedCalls(o, s)
}

func (c *computer) effectThrows(e ir.EffectRef) []string {
	named, ok := e.(ir.NamedEffect)
	if !ok {
		return nil
	}
	if decl := c.ix.effect(named.Effect); decl != nil {
		return decl.Throws
	}
	return nil
}

// addThrown は効果 thrower が投げる例外 x を E に足す（own なら thrower は prevented、他効果は発火順未規定のため unknown）。
func (s *sigState) addThrown(x string, thrower ir.EffectRef, own bool) {
	existed := s.hasE(x)
	s.addE(x)
	for _, e := range s.F {
		st := ir.Unknown
		if own && e == thrower {
			st = ir.Prevented
		}
		if existed && s.relOf(x, e) != st {
			st = ir.Unknown
		}
		s.setRel(x, e, st)
	}
}

// addCarriedThrows は運ばれた効果が投げる例外を E と rel に足す（op の throws 記載は不要）。
func (c *computer) addCarriedThrows(o *ir.Op, s *sigState) {
	for _, e := range o.Carried.Effects {
		for _, x := range c.effectThrows(e) {
			s.addThrown(x, e, true)
		}
	}
}

// callSig は呼び出し一つの例外・効果・rel・succ を返す（read は空、throw は例外のみ）。
func (c *computer) callSig(cr callRef, ns string) *sigState {
	if cr.throw != "" {
		sc := newSigState()
		sc.addE(cr.throw)
		return sc
	}
	switch callee := cr.call.Callee.(type) {
	case ir.OpCallee:
		if o := c.ix.op(callee.Op); o != nil {
			return c.sig(o, ns)
		}
	case ir.EffectCallee:
		if callee.Effect != nil {
			sc := newSigState()
			sc.addF(callee.Effect)
			sc.succ[callee.Effect] = ir.Kept
			for _, x := range c.effectThrows(callee.Effect) {
				sc.addE(x)
				sc.setRel(x, callee.Effect, ir.Prevented)
			}
			return sc
		}
	case ir.ReadCallee:
		return newSigState()
	case ir.ProceedCallee:
		return c.proceed
	}
	return nil
}

// decoratorSteps は Op.decorators を末尾から順に適用する（catches → throws）。
func (c *computer) decoratorSteps(o *ir.Op, ns, viewer string, s *sigState, emit bool) {
	for i := len(o.Decorators) - 1; i >= 0; i-- {
		app := &o.Decorators[i]
		d, args := c.ix.decorator(app.Decorator)
		if d == nil {
			continue
		}
		if len(app.Args) > 0 || args == nil {
			args = app.Args
		}
		subst := substituter(args)
		applyThrows := func(clauses []ir.ThrowsClause) {
			for _, cl := range clauses {
				for _, raw := range cl.Exceptions {
					for _, y := range subst(raw) {
						existed := s.hasE(y)
						s.addE(y)
						for _, e := range s.F {
							st := relationState([]ir.ThrowsClause{cl}, y, subst)
							if existed && s.relOf(y, e) != st {
								st = ir.Unknown
							}
							s.setRel(y, e, st)
						}
					}
				}
			}
		}
		if d.Body != nil {
			// 本体のあるデコレータは適用箇所で展開した扱いとし、包んだ関数の呼び出しにここまでの Sig を渡す
			inner, outer := s.clone(), c.proceed
			*s = *newSigState()
			c.proceed = inner
			var written []string
			for _, cl := range d.Throws {
				for _, raw := range cl.Exceptions {
					written = append(written, subst(raw)...)
				}
			}
			info := c.blockStep(d.Body, ns, s, written, d.Throws)
			c.proceed = outer
			if emit {
				c.reportUnclassified(info, o, app)
			}
			if viewer != ns {
				applyThrows(d.OuterThrows) // DEC_REQ10
			}
			continue
		}
		for _, cl := range d.Catches {
			for _, raw := range cl.Exceptions {
				for _, x := range subst(raw) {
					if !s.hasE(x) {
						if emit {
							checkDec16(o, app, x, c.r)
						}
						continue
					}
					switch cl.Mode {
					case ir.Recovers, ir.Ignores:
						var lost []string
						for _, e := range s.F {
							if s.relOf(x, e) != ir.Kept {
								s.succ[e] = ir.Unknown
								lost = append(lost, ir.Text(e))
							}
						}
						if emit && cl.Mode == ir.Recovers && len(lost) > 0 {
							checkDec5(o, app, x, lost, c.r)
						}
						s.removeE(x)
					case ir.Halts:
						s.removeE(x)
						for _, name := range subst(ir.Val(cl.Halts)) {
							var h ir.EffectRef = ir.NamedEffect{Effect: name} // halts の効果は、いつも宣言
							added := !s.hasF(h)
							if added {
								s.addF(h)
								for _, y := range s.E {
									s.setRel(y, h, ir.Prevented)
								}
								s.succ[h] = ir.Prevented
							}
							for _, z := range c.effectThrows(h) {
								s.addThrown(z, h, added)
							}
						}
					}
				}
			}
		}
		// DEC_REQ10: outer throws は名前空間の外から見たときだけ適用する
		applyThrows(d.Throws)
		if viewer != ns {
			applyThrows(d.OuterThrows)
		}
	}
}

// substituter は `$param:名前` をデコレータ適用の引数で展開する関数を返す。
func substituter(args []ir.Arg) func(string) []string {
	return func(name string) []string {
		if !strings.HasPrefix(name, "$param:") {
			return []string{name}
		}
		param := strings.TrimPrefix(name, "$param:")
		for _, a := range args {
			if a.Param == param {
				return refTargets(a.Value)
			}
		}
		return nil
	}
}

func refTargets(v ir.ArgValue) []string {
	switch x := v.(type) {
	case ir.RefValue:
		if strings.HasPrefix(x.Target, "$param:") {
			return nil
		}
		return []string{x.Target}
	case ir.RefsValue:
		var out []string
		for _, t := range x.Targets {
			if !strings.HasPrefix(t, "$param:") {
				out = appendUnique(out, t)
			}
		}
		return out
	case ir.ListValue:
		var out []string
		for _, item := range x.Items {
			for _, t := range refTargets(item) {
				out = appendUnique(out, t)
			}
		}
		return out
	}
	return nil
}

// decoratorSets は op に付いたデコレータの catches / throws / outer throws の例外集合を返す（DOC_REQ1 用）。
func (c *computer) decoratorSets(o *ir.Op) (catches, throws, outerThrows []string) {
	for _, app := range o.Decorators {
		d, args := c.ix.decorator(app.Decorator)
		if d == nil {
			continue
		}
		if len(app.Args) > 0 || args == nil {
			args = app.Args
		}
		subst := substituter(args)
		for _, cl := range d.Catches {
			for _, raw := range cl.Exceptions {
				for _, x := range subst(raw) {
					catches = appendUnique(catches, x)
				}
			}
		}
		for _, cl := range d.Throws {
			for _, raw := range cl.Exceptions {
				for _, x := range subst(raw) {
					throws = appendUnique(throws, x)
				}
			}
		}
		for _, cl := range d.OuterThrows {
			for _, raw := range cl.Exceptions {
				for _, x := range subst(raw) {
					outerThrows = appendUnique(outerThrows, x)
				}
			}
		}
	}
	return catches, throws, outerThrows
}

func (c *computer) fillBound() {
	for i, o := range c.ix.ops {
		if o.Body == nil {
			continue
		}
		ns := c.ix.opsNS[i]
		mapCalls(o.Body, func(call *ir.Call) {
			call.Bound = c.binds.boundOf(ns, call)
		})
	}
}

func (c *computer) neverReturns(cr callRef) bool {
	if cr.throw != "" || cr.rethrow != "" {
		return true
	}
	callee := c.ix.op(cr.call.CalledOp())
	return callee != nil && ir.IsNever(callee.Returns)
}

func (c *computer) returningArms(r row) int {
	n := 0
	for _, body := range r.armBodies {
		switch b := body.(type) {
		case ir.ThrowBody:
			continue
		case ir.BlockBody:
			if b.Never {
				continue
			}
		case ir.CallExpr:
			if callee := c.ix.op(b.Call.CalledOp()); callee != nil && ir.IsNever(callee.Returns) {
				continue
			}
		}
		n++
	}
	return n
}

// readsOf は op が読む状態 R を返す（デコレータからは reads 節のみ反映。循環 op は葉扱い）。
func (c *computer) readsOf(o *ir.Op) []string {
	if r, ok := c.reads[o.Name]; ok {
		return r
	}
	if o.Project != nil {
		c.reads[o.Name] = o.Signature.Reads
		return o.Signature.Reads
	}
	c.reads[o.Name] = nil // 循環の保険。detectCycles が循環を葉にしているので、ここには戻らない
	var out []string
	add := func(states ...string) {
		for _, s := range states {
			if s != "" {
				out = appendUnique(out, s)
			}
		}
	}
	switch {
	case c.cyclic[o.Name] || o.Body == nil && len(o.Calls) == 0:
		add(c.ix.readStates(o.DirectReads())...)
		add(c.carriedCallReads(o)...)
		c.reads[o.Name] = out
		return out
	case o.Body == nil:
		for _, callee := range o.Calls {
			add(c.calleeReads(callee, nil)...)
		}
		add(c.ix.readStates(o.Reads)...)
		add(c.ix.readStates(o.Carried.Reads)...)
		add(c.carriedCallReads(o)...)
		c.reads[o.Name] = out
		return out
	}
	add(c.stmtReads(o.Body.Statements)...)
	for _, d := range c.ix.bodiedDecorators(o) {
		add(c.stmtReads(d.Body.Statements)...) // 本体のあるデコレータが読む状態
	}
	add(c.ix.readStates(o.Reads)...) // 節に書いた状態は、計算した分に足す
	add(c.ix.readStates(o.Carried.Reads)...)
	add(c.carriedCallReads(o)...)
	c.reads[o.Name] = out
	return out
}

// readsWithoutClause は reads 節を除いて計算した R を返す（READS_REQ2）。
func (c *computer) readsWithoutClause(o *ir.Op) []string {
	var out []string
	add := func(states ...string) {
		for _, s := range states {
			if s != "" {
				out = appendUnique(out, s)
			}
		}
	}
	if o.Body == nil {
		for _, callee := range o.Calls {
			add(c.calleeReads(callee, nil)...)
		}
	} else {
		add(c.stmtReads(o.Body.Statements)...)
		for _, d := range c.ix.bodiedDecorators(o) {
			add(c.stmtReads(d.Body.Statements)...)
		}
	}
	add(c.ix.readStates(o.Carried.Reads)...)
	add(c.carriedCallReads(o)...)
	return out
}

// stmtReads は文列が読む状態を出現順・重複なしで返す。
func (c *computer) stmtReads(stmts []ir.Statement) []string {
	var out []string
	add := func(states ...string) {
		for _, s := range states {
			if s != "" {
				out = appendUnique(out, s)
			}
		}
	}
	call := func(call ir.Call) {
		for _, a := range call.Args {
			add(atomStates(a.Value)...)
		}
		for _, b := range call.Bound {
			add(b.State)
		}
		switch callee := call.Callee.(type) {
		case ir.OpCallee:
			if o := c.ix.op(callee.Op); o != nil {
				add(c.readsOf(o)...)
			}
		case ir.ReadCallee:
			if rd, ok := ir.As[ir.Read](c.ix.decls[callee.Read]); ok {
				add(ir.Val(rd.State))
			}
		}
	}
	expr := func(e ir.Expr) {
		switch x := e.(type) {
		case ir.CallExpr:
			call(x.Call)
		case ir.AtomExpr:
			add(atomStates(x.Atom)...)
		case ir.MatchExpr:
			m := x.Match
			if atom := m.SubjectAtom(); atom != nil {
				add(atomStates(atom)...)
			} else if cl, ok := ir.As[ir.Classify](c.ix.decls[m.Classify]); ok {
				states, _ := cl.SubjectStates()
				add(states...)
			}
			for _, arm := range m.Arms {
				switch body := arm.Body.(type) {
				case ir.CallExpr:
					call(body.Call)
				case ir.AtomExpr:
					add(atomStates(body.Atom)...)
				case ir.ThrowBody:
					for _, a := range body.Args {
						add(atomStates(a.Value)...)
					}
				}
			}
		}
	}
	walkStmts(stmts, func(st ir.Statement, _ []int) {
		if f, ok := st.(ir.ForStmt); ok {
			add(atomStates(f.Of)...)
			return
		}
		if t, ok := st.(ir.ThrowStmt); ok {
			for _, a := range t.Throw.Args {
				add(atomStates(a.Value)...)
			}
			return
		}
		if e, _, ok := stmtExpr(st); ok {
			expr(e)
		}
	})
	return out
}

func atomStates(a ir.Atom) []string {
	switch x := a.(type) {
	case ir.StateAtom:
		return []string{x.State}
	case ir.RecordAtom:
		var out []string
		for _, f := range x.Fields {
			out = append(out, atomStates(f.Value)...)
		}
		return out
	}
	return nil
}

// pureOf はデコレータなし・R 空・F 空・全呼び出し先が純粋かを返す（循環 op は前の三条件のみ）。
func (c *computer) pureOf(o *ir.Op) bool {
	if p, ok := c.pure[o.Name]; ok {
		return p
	}
	if o.Project != nil {
		c.pure[o.Name] = o.Signature.Pure
		return o.Signature.Pure
	}
	c.pure[o.Name] = false // 循環の保険
	pure := len(o.Decorators) == 0 && len(c.readsOf(o)) == 0 && len(c.sig(o, c.ix.namespaceOf(o.Name)).F) == 0
	pure = pure && c.calleesPure(o)
	c.pure[o.Name] = pure
	return pure
}

// calleesPure は、本体か calls の節で呼ぶ op が、どれも純粋かを返す（循環の op は、呼ぶ先を見ない）。
func (c *computer) calleesPure(o *ir.Op) bool {
	if c.cyclic[o.Name] {
		return true
	}
	if o.Body != nil {
		for _, r := range rowsOf(o.Body) {
			for _, cr := range r.calls {
				if callee := c.ix.op(cr.call.CalledOp()); callee != nil && !c.pureOf(callee) {
					return false
				}
			}
		}
	}
	for _, callee := range o.Calls {
		if oc, ok := callee.(ir.OpCallee); ok {
			if op := c.ix.op(oc.Op); op != nil && !c.pureOf(op) {
				return false
			}
		}
	}
	return true
}
