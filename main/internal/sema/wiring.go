package sema

import (
	"fmt"
	"slices"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// wiringJob は全宣言の下ろし完了後に下ろす配線本体。
type wiringJob struct {
	sym  *symbol
	decl *ast.OpDecl
	op   *ir.Op
	// exc は例外本体のときのみ非 nil。op は本体下ろし用の一時 op で Program には入れない（禁止文は WIRE_REQ17）。
	exc *ir.Exception
	// deco / decoDecl はデコレータ本体のときのみ非 nil（decl / op は nil）。
	deco     *ir.Decorator
	decoDecl *ast.DecoratorDecl
}

// binding は配線スコープの名前（op 引数・val・for 変数）。
type binding struct {
	name    string
	typ     exprType
	span    source.Span
	stmt    source.Span // 名前を宣言した所: val の文、for の文、catch の節（WIRE_REQ4 / WIRE_REQ8 / WIRE_REQ12 の位置）
	isParam bool
	used    bool
	target  Target

	isLoopVar bool
	empty     bool
	declType  ir.Type
	// typed は宣言に型を書いたか（解決失敗でも true。型を書いた val に TYPE_REQ23 を重ねないため）。
	typed      bool
	unassigned bool
	filled     bool
	collected  bool
	// firstFill は型未指定 val に入った最初の型確定式（後続と不一致なら TYPE_REQ16）。
	firstFill *filledType
	// mixed は型不一致（TYPE_REQ16）を既に報告したか（型未定として先を読む）。
	mixed  bool
	loops  int
	irSpan ir.Span
	// caught は catch の例外変数か（値ではなく match (e by 分類) と throw e のみに書ける: WIRE_REQ16）。
	caught bool
	// partial は一部の分岐だけで代入された val か（合流後は読み書き不可）。
	partial bool
	// wrapped は包んだ関数の引数か（呼び出しとしてのみ書ける: DEC_REQ15）。
	wrapped bool
	// unusable はデコレータ本体で未対応の引数の型表記（DEC_REQ19）。
	unusable string
}

type filledType struct {
	typ  exprType
	span source.Span
}

func (b *binding) markUsed() { b.used = true }

// loopFrame は現在内側にいる for。completes はこの for を抜けると集め終わる val。
type loopFrame struct {
	completes []*binding
}

// wiringScope は配線のスコープ。
type wiringScope struct {
	op     string
	params map[string]*binding
	frames []map[string]*binding
	order  []*binding
	// narrow は現在のアーム内で絞り込まれた型（キーは narrowKey）。
	narrow         map[string]exprType
	unassignedRead func(b *binding, at source.Span)
	// caughtArms は受けた例外の match アーム内で、その変数がありうる例外の集合。
	caughtArms map[string][]string
}

func (w *wiringScope) lookup(name string) (*binding, bool) {
	for i := len(w.frames) - 1; i >= 0; i-- {
		if b, ok := w.frames[i][name]; ok {
			return b, true
		}
	}
	b, ok := w.params[name]
	return b, ok
}

func (a *analyzer) lowerWirings() {
	for _, j := range a.wirings {
		a.lowerWiring(j)
		if j.exc != nil {
			j.exc.Body = j.op.Body
		}
	}
}

// wiring は配線一つを下ろす間の状態。
type wiring struct {
	job *wiringJob
	// sc は宣言参照（op・分類・例外）用のスコープ。
	sc *scope
	// vsc は値位置用のスコープ（自名前空間の状態も見える）。
	vsc       *scope
	scope     *wiringScope
	loops     []*loopFrame
	depth     int
	arms      []*disjointFrame
	tries     []*tryFrame
	armBlocks []*armBlockFrame
	// sinks は分岐ごとの代入済み val の収集先。最内層だけに積み、分岐脱出時に全経路の積集合を外へ伝播する。
	sinks []*[]*binding
	// vals は IR の val 文の span → 束縛（型確定後に書き戻す）。
	vals map[ir.Span]*binding
}

// armBlockFrame は match アームのブロックの状態。
type armBlockFrame struct {
	depth     int
	value     bool
	ret       *returnContext
	never     bool
	returned  bool
	sawReturn bool
	typ       exprType
	expr      ir.Expr
}

func (w *wiring) pushSink(sink *[]*binding) { w.sinks = append(w.sinks, sink) }

func (w *wiring) popSink() { w.sinks = w.sinks[:len(w.sinks)-1] }

// tryFrame は try/catch 文の状態。
type tryFrame struct {
	inCatch    bool
	catchDepth int
	never      bool
	// first は try の先頭呼び出し（包んだ関数の呼び出しを書ける唯一の位置: DEC_REQ15）。
	first    *ast.Call
	assigned []*binding
}

// disjointFrame は disjoint 文の状態。
type disjointFrame struct {
	arm      int
	assigned []*binding
	// by は val に代入したアーム番号（他アームとの衝突は WIRE_REQ11 / WIRE_REQ14）。
	by map[*binding]int
	// collectedBy は val に collect したアーム番号（別アームからの代入は WIRE_REQ11、collect 同士は許容）。
	collectedBy map[*binding]map[int]bool
}

// lowerWiring は配線の本体を下ろす（WIRE_REQ2〜4 / WIRE_REQ8〜14）。
func (a *analyzer) lowerWiring(j *wiringJob) {
	if j.deco != nil {
		a.lowerDecoratorBody(j)
		return
	}
	ws := &wiringScope{op: j.sym.fqn, params: map[string]*binding{}}
	ws.unassignedRead = func(b *binding, at source.Span) {
		a.errorf("WIRE_REQ10", at, "val %s は、まだ、代入が済んでいないので、読めない", b.name).Related = []diag.Related{related(b.span, "宣言")}
	}
	for _, p := range j.op.Params {
		var span source.Span
		if ap := findAstParam(j.decl, p.Name); ap != nil {
			span = ap.Name.Span
		}
		typ := unknownType()
		if p.Type != nil {
			typ = valueType(p.Type)
		}
		ws.params[p.Name] = &binding{name: p.Name, typ: typ, span: span, isParam: true, target: Target{Kind: TargetOpParam, Decl: j.sym.fqn, Name: p.Name, Span: span}}
	}
	w := &wiring{job: j, scope: ws, sc: &scope{ns: j.sym.ns, wiring: ws}, vsc: &scope{ns: j.sym.ns, wiring: ws, values: true}, vals: map[ir.Span]*binding{}}
	body := &ir.Wiring{}
	stmts := j.decl.Body.Stmts
	body.Statements = a.lowerBlock(w, stmts)
	a.checkWIRE3Last(j, stmts)
	a.checkWIRE8(ws)
	a.fillVals(w, body.Statements)
	a.fixLists(body.Statements)
	j.op.Body = body
}

// lowerDecoratorBody はデコレータ本体を下ろす（DEC_REQ15〜17 / DEC_REQ19）。名前はデコレータ宣言の名前空間で解決する。
func (a *analyzer) lowerDecoratorBody(j *wiringJob) {
	ws := &wiringScope{op: j.sym.fqn, params: map[string]*binding{}}
	ws.unassignedRead = func(b *binding, at source.Span) {
		a.errorf("WIRE_REQ10", at, "val %s は、まだ、代入が済んでいないので、読めない", b.name).Related = []diag.Related{related(b.span, "宣言")}
	}
	for i, p := range j.deco.Params {
		var span source.Span
		for _, ap := range j.decoDecl.Params {
			if ap != nil && ap.Name.Name == p.Name {
				span = ap.Name.Span
			}
		}
		b := &binding{name: p.Name, typ: unknownType(), span: span, isParam: true, used: true, target: Target{Kind: TargetDecoratorParam, Decl: j.sym.fqn, Name: p.Name, Span: span}}
		switch pt := p.Type.(type) {
		case ir.TypeParam:
			switch {
			case p.Rest:
				b.unusable = "残りの引数"
			case len(pt.Types) != 1:
				b.unusable = "型を二つ以上書いた引数"
			default:
				t := pt.Types[0]
				if p.Optional {
					if _, already := t.(ir.OptionalType); !already {
						t = ir.OptionalType{Of: t}
					}
				}
				b.typ = valueType(t)
			}
		default:
			b.unusable = "any <種類> の引数"
		}
		_ = i
		ws.params[p.Name] = b
	}
	if wp := j.decoDecl.Wrapped; wp != nil {
		// 包んだ関数の引数は同名の op を隠す。他引数と同名（DEC_REQ24）でも本体内ではこちらを優先する
		ws.params[wp.Name.Name] = &binding{name: wp.Name.Name, typ: unknownType(), span: wp.Name.Span, isParam: true, used: true, wrapped: true,
			target: Target{Kind: TargetDecoratorParam, Decl: j.sym.fqn, Name: wp.Name.Name, Span: wp.Name.Span}}
	}
	w := &wiring{job: j, scope: ws, sc: &scope{ns: j.sym.ns, wiring: ws}, vsc: &scope{ns: j.sym.ns, wiring: ws, values: true}, vals: map[ir.Span]*binding{}}
	body := &ir.Wiring{}
	body.Statements = a.lowerBlock(w, j.decoDecl.Body.Stmts)
	a.checkWIRE8(ws)
	a.fillVals(w, body.Statements)
	a.fixLists(body.Statements)
	j.deco.Body = body
	if j.decoDecl.Wrapped != nil {
		// 包んだ関数の引数がなければ宣言側で DEC_REQ24 を報告済み
		a.checkDEC20(j, body.Statements)
	}
}

// proceedCounts は各経路の包んだ関数の呼び出し回数集合（0 / 1 / 2 以上は 2）と必ず返らないかを返す。throw 経路は除外する。
func proceedCounts(stmts []ir.Statement) (counts map[int]bool, done bool) {
	counts = map[int]bool{0: true}
	add := func(next map[int]bool) {
		out := map[int]bool{}
		for a := range counts {
			for b := range next {
				n := a + b
				if n > 2 {
					n = 2
				}
				out[n] = true
			}
		}
		counts = out
	}
	for _, st := range stmts {
		if try, isTry := st.(ir.TryStmt); isTry {
			// catch には包んだ関数の呼び出しを書けない（DEC_REQ15）ため try 本体だけ数える
			sub, _ := proceedCounts(try.Body)
			add(sub)
			continue
		}
		expr, ok := ir.StatementExpr(st)
		if !ok {
			continue
		}
		switch e := expr.(type) {
		case ir.CallExpr:
			if e.Call.IsProceed() {
				add(map[int]bool{1: true})
			}
		case ir.MatchExpr:
			next := map[int]bool{}
			for _, arm := range e.Match.Arms {
				switch body := arm.Body.(type) {
				case ir.ThrowBody:
				case ir.CallExpr:
					if body.Call.IsProceed() {
						next[1] = true
					} else {
						next[0] = true
					}
				case ir.BlockBody:
					sub, done := proceedCounts(body.Statements)
					if body.Never || done {
						continue
					}
					for n := range sub {
						next[n] = true
					}
				default:
					next[0] = true
				}
			}
			if len(next) == 0 {
				return counts, true
			}
			add(next)
		}
	}
	return counts, false
}

// checkDEC20 は DEC_REQ16（包んだ関数をちょうど一度呼ばずに終わる経路）。never op はここでは除外せず throw アームのみを投げて終わる経路とする。
func (a *analyzer) checkDEC20(j *wiringJob, stmts []ir.Statement) {
	counts, done := proceedCounts(stmts)
	if done {
		return
	}
	name := j.decoDecl.Wrapped.Name.Name
	switch {
	case counts[0] && len(counts) == 1:
		a.errorf("DEC_REQ16", j.sym.nameSpan, "デコレータ %s の本体は、包んだ関数 %s() を呼ばない。どの道も、%s() を、ちょうど一度呼ぶか、例外を投げる", j.sym.fqn, name, name)
	case counts[0]:
		a.errorf("DEC_REQ16", j.sym.nameSpan, "デコレータ %s の本体に、包んだ関数 %s() を呼ばずに終わる道がある。どの道も、%s() を、ちょうど一度呼ぶか、例外を投げる", j.sym.fqn, name, name)
	case counts[2]:
		a.errorf("DEC_REQ16", j.sym.nameSpan, "デコレータ %s の本体に、包んだ関数 %s() を二度以上呼ぶ道がある。どの道も、%s() を、ちょうど一度呼ぶか、例外を投げる", j.sym.fqn, name, name)
	}
}

func (a *analyzer) lowerBlock(w *wiring, stmts []ast.Stmt) []ir.Statement {
	frame := map[string]*binding{}
	w.scope.frames = append(w.scope.frames, frame)
	var out []ir.Statement
	for i, s := range stmts {
		if st, ok := a.lowerStmt(w, s, i == len(stmts)-1); ok {
			out = append(out, st)
		}
	}
	w.scope.frames = w.scope.frames[:len(w.scope.frames)-1]
	for _, b := range frame {
		if b.empty && !b.filled {
			a.errorf("WIRE_REQ12", b.stmt, "空で宣言した val %s に、値を入れる文も、集める文も、ない", b.name)
		}
		a.finishCollect(b)
	}
	return out
}

func (a *analyzer) fillVals(w *wiring, stmts []ir.Statement) {
	for i, st := range stmts {
		switch s := st.(type) {
		case ir.ValStmt:
			if b, ok := w.vals[s.Span]; ok {
				s.Type, s.Collected = b.typ.typ, b.collected
				stmts[i] = s
			}
			a.fillArmBlockVals(w, s)
		case ir.DisjointStmt:
			for _, arm := range s.Arms {
				a.fillVals(w, arm.Statements)
			}
		case ir.ForStmt:
			a.fillVals(w, s.Body)
		case ir.TryStmt:
			a.fillVals(w, s.Body)
			a.fillVals(w, s.Catch.Body)
		default:
			a.fillArmBlockVals(w, st)
		}
	}
}

func (a *analyzer) fillArmBlockVals(w *wiring, st ir.Statement) {
	for _, b := range ir.StatementArmBlocks(st) {
		a.fillVals(w, b.Body.Statements)
		if v, ok := b.ValueStmt(); ok {
			a.fillArmBlockVals(w, v)
		}
	}
}

func findAstParam(d *ast.OpDecl, name string) *ast.OpParam {
	for _, p := range d.Params {
		if p != nil && p.Name.Name == name {
			return p
		}
	}
	return nil
}

// checkWIRE3Last は WIRE_REQ3（値を返す op の末尾が return でない）。
func (a *analyzer) checkWIRE3Last(j *wiringJob, stmts []ast.Stmt) {
	if j.op.Returns == nil {
		return
	}
	if len(stmts) == 0 {
		a.errorf("WIRE_REQ3", j.sym.nameSpan, "op %s は値を返すが、本体に return がない", j.sym.fqn)
		return
	}
	if _, ok := stmts[len(stmts)-1].(*ast.ReturnStmt); !ok && !hasReturn(stmts) {
		a.errorf("WIRE_REQ3", j.sym.nameSpan, "op %s は値を返すので、本体の最後の文は return でなければならない", j.sym.fqn)
	}
}

func hasReturn(stmts []ast.Stmt) bool {
	for _, s := range stmts {
		if _, ok := s.(*ast.ReturnStmt); ok {
			return true
		}
	}
	return false
}

// checkWIRE8 は WIRE_REQ8（代入済み val の未使用 warning）。
func (a *analyzer) checkWIRE8(ws *wiringScope) {
	for _, b := range ws.order {
		if !b.used && (!b.empty || b.filled) {
			a.warnf("WIRE_REQ8", b.stmt, "val %s は使われていない", b.name)
		}
	}
}

func (a *analyzer) lowerStmt(w *wiring, s ast.Stmt, last bool) (ir.Statement, bool) {
	if w.job.exc != nil {
		switch s.(type) {
		case *ast.CollectStmt, *ast.DisjointStmt, *ast.ForStmt, *ast.TryStmt, *ast.ThrowStmt:
			a.errorf("WIRE_REQ17", s.NodeSpan(), "例外 %s の本体に、この文は書けない（書けるのは、val と return。本体は、引数から、形の値を作るだけ）", w.job.sym.fqn)
			return nil, false
		}
	}
	switch s := s.(type) {
	case *ast.ValStmt:
		return a.lowerVal(w, s)
	case *ast.AssignStmt:
		return a.lowerAssign(w, s)
	case *ast.CollectStmt:
		return a.lowerCollect(w, s)
	case *ast.ReturnStmt:
		if ab := w.directArmBlock(); ab != nil {
			a.lowerArmReturn(w, ab, s, last)
			return nil, false
		}
		if w.depth > 0 {
			a.errorf("WIRE_REQ13", s.Span, "for のブロック、disjoint のアーム、try と catch のブロックの中に、return は書けない（書けるのは、本体のいちばん外と、値を返す match のアームのブロックのいちばん外）")
			a.evalExpr(w, s.Value, nil)
			return nil, false
		}
		return a.lowerReturn(w, s, last)
	case *ast.CallStmt:
		if s.Call == nil {
			return nil, false
		}
		t, call, ok := a.evalCall(w, s.Call, nil)
		a.checkWIRE9(w, t, s.Span, last)
		if !ok {
			return nil, false
		}
		return ir.CallStmt{Call: call, Span: a.irSpan(s.Span)}, true
	case *ast.MatchStmt:
		if s.Match == nil {
			return nil, false
		}
		t, m := a.evalMatch(w, s.Match, nil, false)
		a.checkWIRE9(w, t, s.Span, last)
		return ir.MatchStmt{Match: m, Span: a.irSpan(s.Span)}, true
	case *ast.DisjointStmt:
		return a.lowerDisjoint(w, s), true
	case *ast.ForStmt:
		return a.lowerFor(w, s)
	case *ast.TryStmt:
		return a.lowerTry(w, s), true
	case *ast.ThrowStmt:
		if s.Throw == nil {
			return nil, false
		}
		body, _ := a.lowerThrow(w, s.Throw, nil).(ir.ThrowBody)
		if ab := w.directArmBlock(); ab != nil {
			ab.never = true
		} else if n := len(w.tries); n > 0 {
			w.tries[n-1].never = true
		}
		return ir.ThrowStmt{Throw: body, Span: a.irSpan(s.Span)}, true
	}
	return nil, false
}

// lowerTry は try / catch を下ろす。catch は try 前の代入状態から始め、合流時は両方（catch が返らないなら try）の代入を引き継ぐ。
func (a *analyzer) lowerTry(w *wiring, s *ast.TryStmt) ir.Statement {
	f := &tryFrame{}
	w.tries = append(w.tries, f)
	w.pushSink(&f.assigned)
	w.depth++
	out := ir.TryStmt{Span: a.irSpan(s.Span)}
	if s.Body != nil {
		if len(s.Body.Stmts) > 0 {
			if cs, ok := s.Body.Stmts[0].(*ast.CallStmt); ok {
				f.first = cs.Call
			}
		}
		out.Body = a.lowerBlock(w, s.Body.Stmts)
	}
	tried := f.assigned
	f.assigned = nil
	for _, b := range tried {
		b.unassigned = true
	}
	f.inCatch, f.catchDepth = true, w.depth
	// 受けた例外名は catch ブロック内だけで見えるよう外側に一時枠を積む
	w.scope.frames = append(w.scope.frames, map[string]*binding{})
	e := &binding{name: s.Name.Name, typ: unknownType(), span: s.Name.Span, stmt: s.CatchSpan, caught: true, used: true, target: Target{Kind: TargetBinding, Decl: w.job.sym.fqn, Name: s.Name.Name, Span: s.Name.Span}}
	a.declareVal(w, e, "catch が受けた例外の名前")
	out.Catch = ir.Catch{Name: s.Name.Name, Span: a.irSpan(s.CatchSpan)}
	switch {
	case s.By != nil:
		m := &ast.Match{Span: s.CatchSpan, Subject: &ast.NameAtom{Span: s.Name.Span, Name: ast.QualifiedName{Span: s.Name.Span, Segments: []ast.Ident{s.Name}}}, Classifier: *s.By, Arms: s.Arms, Dropped: s.Dropped}
		// catch (e by C) は catch (e) { match (e by C) { … } } 相当として値を捨てる
		t, im := a.evalCaughtMatch(w, m, e, false, nil, false)
		f.never = t.kind == etNever
		out.Catch.Body = []ir.Statement{ir.MatchStmt{Match: im, Span: a.irSpan(s.CatchSpan)}}
	case s.Catch != nil:
		out.Catch.Body = a.lowerBlock(w, s.Catch.Stmts)
	}
	out.Catch.Never = f.never
	w.scope.frames = w.scope.frames[:len(w.scope.frames)-1]
	w.depth--
	w.popSink()
	w.tries = w.tries[:len(w.tries)-1]
	caught := f.assigned
	inTry, inCatch := map[*binding]bool{}, map[*binding]bool{}
	for _, b := range tried {
		inTry[b] = true
	}
	for _, b := range caught {
		inCatch[b] = true
	}
	seen := map[*binding]bool{}
	for _, b := range append(append([]*binding(nil), tried...), caught...) {
		if seen[b] {
			continue
		}
		seen[b] = true
		if inTry[b] && (f.never || inCatch[b]) {
			w.markAssigned(b)
		} else {
			b.unassigned, b.partial = true, true
		}
	}
	return out
}

func (a *analyzer) caughtOf(w *wiring, atom ast.Atom) *binding {
	n, ok := atom.(*ast.NameAtom)
	if !ok || len(n.Name.Segments) == 0 {
		return nil
	}
	if b, found := w.scope.lookup(n.Name.Segments[0].Name); found && b.caught {
		return b
	}
	return nil
}

// evalCaughtMatch は受けた例外の match（MATCH_REQ2 / MATCH_REQ7 / MATCH_REQ8。漏れ MATCH_REQ9 は後段）。
func (a *analyzer) evalCaughtMatch(w *wiring, m *ast.Match, e *binding, stmt bool, ret *returnContext, value bool) (exprType, ir.Match) {
	out := ir.Match{Span: a.irSpan(m.Span), Subject: ir.CaughtSubject{Name: e.name}}
	if n, ok := m.Subject.(*ast.NameAtom); ok {
		if len(n.Name.Segments) > 1 {
			a.errorf("WIRE_REQ16", n.Span, "受けた例外 %s は、値ではないので、フィールドは読めない", e.name)
		}
		if stmt {
			a.refs = append(a.refs, Ref{Span: n.Name.Segments[0].Span, Target: e.target})
		}
	}
	var class *matchClass
	if m.Builtin {
		a.errorf("MATCH_REQ7", m.Classifier.Span, "受けた例外 %s の match に書ける分類は、例外の分類（classify … of any exception）だけ。標準の分類 %s は書けない", e.name, m.Classifier.String())
	} else if c := a.resolveClassifier(w, m); c != nil {
		if c.IsExceptionClass() {
			class = classOf(c)
			out.Classify = c.Name
		} else {
			a.errorf("MATCH_REQ7", m.Classifier.Span, "受けた例外 %s の match に書ける分類は、例外の分類（classify … of any exception）だけ。classify %s は%s", e.name, c.Name, classifyKindName(c))
		}
	}
	var rest []string
	if class != nil {
		rest = a.checkArmCases(class, m)
	}
	each := func(arm *ast.MatchArm) func() {
		prev, had := w.scope.caughtArms[e.name]
		if class != nil {
			cases := rest
			if !arm.Else {
				cases = nil
				for _, cs := range arm.Cases {
					cases = append(cases, cs.Name)
				}
			}
			if cands, ok := caughtCandidates(class.classify, cases); ok {
				if w.scope.caughtArms == nil {
					w.scope.caughtArms = map[string][]string{}
				}
				w.scope.caughtArms[e.name] = cands
			} else {
				delete(w.scope.caughtArms, e.name)
			}
		}
		return func() {
			if had {
				w.scope.caughtArms[e.name] = prev
			} else {
				delete(w.scope.caughtArms, e.name)
			}
		}
	}
	arms, irArms := a.evalArms(w, m, class, nil, rest, value, ret, each)
	out.Arms = irArms
	return a.matchType(arms, m, ret, out.Arms), out
}

func hasValue(t exprType) bool {
	return t.kind != etNoValue && t.kind != etNever && t.kind != etUnknown
}

// checkWIRE9 は WIRE_REQ9（返らない式の文がブロック末尾以外にある）。
func (a *analyzer) checkWIRE9(w *wiring, t exprType, span source.Span, last bool) {
	if t.kind != etNever {
		return
	}
	if ab := w.directArmBlock(); ab != nil {
		if last {
			ab.never = true
		} else {
			a.errorf("WIRE_REQ9", span, "この文は決して返らないので、アームのブロックでは、最後にだけ書ける（下の行が評価されない）")
		}
		return
	}
	if n := len(w.tries); n > 0 && w.tries[n-1].inCatch && w.depth == w.tries[n-1].catchDepth {
		if last {
			w.tries[n-1].never = true
		} else {
			a.errorf("WIRE_REQ9", span, "この文は決して返らないので、catch のブロックでは、最後にだけ書ける（下の行が評価されない）")
		}
		return
	}
	if w.depth > 0 {
		a.errorf("WIRE_REQ9", span, "この文は決して返らないので、for のブロック、disjoint のアーム、try のブロックの中には書けない")
	} else if !last {
		a.errorf("WIRE_REQ9", span, "この文は決して返らないので、本体の最後にだけ書ける（下の行が評価されない）")
	}
}

// declareVal は val / for 変数を現在のブロックに登録する（重複は WIRE_REQ4）。
func (a *analyzer) declareVal(w *wiring, b *binding, what string) bool {
	if prev, dup := w.scope.lookup(b.name); dup {
		kind := "val"
		switch {
		case prev.isParam:
			kind = "引数"
		case prev.isLoopVar:
			kind = "for の変数"
		case prev.caught:
			kind = "受けた例外"
		}
		a.errorf("WIRE_REQ4", b.stmt, "%s は既に%sの名前（見えている名前と同じ名前は、%sに使えない）", b.name, kind, what).Related = []diag.Related{related(prev.span, "最初の定義")}
		return false
	}
	// 大文字・小文字と _ のみの違い（RES_REQ12）。最も先に宣言された相手を選ぶ
	var near *binding
	visible := append([]map[string]*binding{w.scope.params}, w.scope.frames...)
	for _, frame := range visible {
		for name, prev := range frame {
			if foldName(name) == foldName(b.name) && (near == nil || prev.span.Start < near.span.Start) {
				near = prev
			}
		}
	}
	if near != nil {
		a.reportMemberName("配線の中の名前", memberName{b.name, b.span}, memberName{near.name, near.span}, false)
	}
	b.loops = len(w.loops)
	w.scope.frames[len(w.scope.frames)-1][b.name] = b
	if !b.isLoopVar && !b.caught {
		w.scope.order = append(w.scope.order, b)
	}
	return true
}

func (w *wiring) markAssigned(b *binding) {
	b.unassigned, b.partial = false, false
	if n := len(w.sinks); n > 0 {
		*w.sinks[n-1] = append(*w.sinks[n-1], b)
	}
}

// valueOf は val に入れる式を評価し、型照合または型推論を行う（TYPE_REQ16 / TYPE_REQ23）。
func (a *analyzer) valueOf(w *wiring, b *binding, name string, value ast.Expr) (ir.Expr, *ir.ArmRef, bool) {
	var ctx *returnContext
	if b.declType != nil {
		ctx = &returnContext{returns: b.declType, code: "TYPE_REQ16"}
	} else if b.typed {
		ctx = &returnContext{unresolved: true}
	}
	t, expr, ok := a.evalExpr(w, value, ctx)
	switch t.kind {
	case etNoValue:
		a.errorf("WIRE_REQ2", value.NodeSpan(), "val %s に入れる式は値を持たない", name)
		t = unknownType()
	case etNever:
		a.errorf("WIRE_REQ2", value.NodeSpan(), "val %s に入れる式は決して返らない（val に受けられない）", name)
		t = unknownType()
	case etRecord:
		// 書いた型が解決できなかった val（RES_REQ1）には TYPE_REQ7 を重ねない
		if b.declType == nil {
			if !b.typed {
				a.errorf("TYPE_REQ7", value.NodeSpan(), "レコードリテラルの当てはめる先が決まらない（val %s）。val に型を書くか、引数か return の位置に書く", name)
			}
			t = unknownType()
		}
	case etList:
		if b.declType == nil && b.typed {
			t = unknownType()
		} else if b.declType == nil {
			t = a.settle(t, value.NodeSpan(), "val "+name)
		}
	case etNone:
		if !b.typed {
			a.errorf("TYPE_REQ23", value.NodeSpan(), "val %s の型が決まらない（none からは、型を導けない）。val に型を書く（val %s: T?）", name, name)
			t = unknownType()
		}
	}
	var into *ir.ArmRef
	if b.declType != nil {
		if t.kind != etUnknown {
			fail, arm := a.assignInto(t, b.declType, value.NodeSpan(), false)
			if fail != assignOK && fail != failAmbiguous {
				a.errorf("TYPE_REQ16", value.NodeSpan(), "式の型 %s は、val %s の型 %s に渡せない", exprName(t), name, typeName(b.declType))
			}
			into = arm
		}
		b.typ = valueType(b.declType)
	} else if b.typed {
		// 解決できなかった型の val は入れた式の型で先を読む
		b.typ = t
	} else {
		a.fillUntyped(b, name, t, value.NodeSpan())
	}
	return expr, into, ok
}

// fillUntyped は型未指定 val に別経路から入る式の型が一致することを確かめる（TYPE_REQ16）。
func (a *analyzer) fillUntyped(b *binding, name string, t exprType, span source.Span) {
	first, differs := b.fill(t, span)
	if first == nil {
		if t.kind != etUnknown {
			b.typ = t
		}
		return
	}
	if differs {
		b.typ = unknownType()
		a.errorf("TYPE_REQ16", span, "val %s に、分かれ道ごとに、型の違う式を入れている（%s と %s）。val の型は、道ごとの式の型から導かない。val に型を書く（val %s: T）",
			name, typeName(settledType(first.typ)), typeName(settledType(t)), name).Related = []diag.Related{related(first.span, "別の道が入れる式")}
	}
}

// collectUntyped は型未指定 val に集める式の要素型が一致することを確かめる（TYPE_REQ16）。
func (a *analyzer) collectUntyped(b *binding, name string, t exprType, span source.Span) {
	if t.kind == etLiteral {
		t = valueType(t.typ)
	}
	if first, differs := b.fill(t, span); differs {
		a.errorf("TYPE_REQ16", span, "val %s に、型の違う式を集めている（%s と %s）。val の型は、集める式の型から導かない。val に型を書く（val %s: T[]）",
			name, typeName(settledType(first.typ)), typeName(settledType(t)), name).Related = []diag.Related{related(first.span, "先に集める式")}
	}
}

// fill は型未指定 val に入った最初の型確定式を記録し、2 つ目以降との不一致を返す（型未定の式は無視する）。
func (b *binding) fill(t exprType, span source.Span) (first *filledType, differs bool) {
	if t.kind == etUnknown {
		return b.firstFill, false
	}
	if b.firstFill == nil {
		b.firstFill = &filledType{typ: t, span: span}
		return nil, false
	}
	if !sameExprType(b.firstFill.typ, t) {
		b.mixed = true
		return b.firstFill, true
	}
	return b.firstFill, false
}

func sameExprType(x, y exprType) bool {
	return ir.TypeEqual(settledType(x), settledType(y))
}

func settledType(e exprType) ir.Type {
	if e.kind == etLiteral && e.lit != nil {
		return ir.LiteralType{Literal: e.lit}
	}
	return e.typ
}

// lowerVal は val 宣言（WIRE_REQ2 / WIRE_REQ4 / TYPE_REQ7 / TYPE_REQ16 / TYPE_REQ23）。
func (a *analyzer) lowerVal(w *wiring, s *ast.ValStmt) (ir.Statement, bool) {
	name := s.Name.Name
	b := &binding{name: name, typ: unknownType(), span: s.Name.Span, stmt: s.Whole, target: Target{Kind: TargetBinding, Decl: w.job.sym.fqn, Name: name, Span: s.Name.Span}}
	if s.Type != nil {
		b.typed = true
		if t, ok := a.lowerType(s.Type, w.sc); ok {
			b.declType = t
			b.typ = valueType(t)
		}
	}
	span := a.irSpan(s.Span)
	b.irSpan = span
	if s.Value == nil {
		b.empty, b.unassigned = true, true
		if a.declareVal(w, b, "val の宣言") {
			w.vals[span] = b
		}
		return ir.ValStmt{Name: name, Span: span}, true
	}
	// 式の中から宣言中の名前が見えないよう、式を先に評価する
	expr, into, ok := a.valueOf(w, b, name, s.Value)
	if a.declareVal(w, b, "val の宣言") {
		w.vals[span] = b
	}
	if !ok {
		return nil, false
	}
	return ir.ValStmt{Name: name, Expr: expr, Arm: into, Span: span}, true
}

// lowerAssign は代入文（WIRE_REQ2 / WIRE_REQ11 / TYPE_REQ16 / TYPE_REQ23）。
func (a *analyzer) lowerAssign(w *wiring, s *ast.AssignStmt) (ir.Statement, bool) {
	name := s.Name.Name
	b, found := w.scope.lookup(name)
	if !found {
		a.errorf("RES_REQ1", s.Name.Span, "名前 %s が見つからない（値を入れられるのは、空で宣言した val）", name)
		a.evalExpr(w, s.Value, nil)
		return nil, false
	}
	a.refs = append(a.refs, Ref{Span: s.Name.Span, Target: b.target})
	bad := ""
	switch {
	case b.isParam:
		bad = "引数には、値を入れられない"
	case b.isLoopVar:
		bad = "for の変数には、値を入れられない"
	case b.caught:
		bad = "受けた例外には、値を入れられない"
	case b.partial:
		bad = "分かれ道（try と catch、match のアーム）の、一部の道だけが値を入れた val には、もう、値を入れられない"
	case !b.empty:
		bad = "値と一緒に宣言した val には、もう、値を入れられない"
	case !b.unassigned:
		bad = "もう、代入が済んでいる（値が入るのは、一度だけ）"
	case len(w.loops) != b.loops:
		bad = "for の中から、その for の外の val には、値を入れられない（回ごとに入るため。外に出すには、collect で集める）"
	}
	if bad == "" {
		for _, f := range w.arms {
			if arm, ok := f.by[b]; ok && arm != f.arm {
				bad = "同じ disjoint の、別のアームが、もう、値を入れている"
				break
			}
			if otherArm(f.collectedBy[b], f.arm) {
				bad = "同じ disjoint の、別のアームが、集めている"
				break
			}
		}
	}
	if bad != "" {
		a.errorf("WIRE_REQ11", s.Name.Span, "%s に値を入れられない: %s", name, bad).Related = []diag.Related{related(b.span, "宣言")}
		a.evalExpr(w, s.Value, nil)
		return nil, false
	}
	expr, into, ok := a.valueOf(w, b, name, s.Value)
	b.filled = true
	for _, f := range w.arms {
		f.by[b] = f.arm
	}
	w.markAssigned(b)
	if !ok {
		return nil, false
	}
	return ir.AssignStmt{Name: name, Expr: expr, Arm: into, Span: a.irSpan(s.Span)}, true
}

// lowerCollect は collect 文（WIRE_REQ2 / WIRE_REQ14 / TYPE_REQ7 / TYPE_REQ16 / TYPE_REQ23）。
func (a *analyzer) lowerCollect(w *wiring, s *ast.CollectStmt) (ir.Statement, bool) {
	name := s.Name.Name
	b, found := w.scope.lookup(name)
	if !found {
		a.errorf("RES_REQ1", s.Name.Span, "名前 %s が見つからない（集められるのは、for の外で、空で宣言した val）", name)
		a.evalExpr(w, s.Value, nil)
		return nil, false
	}
	a.refs = append(a.refs, Ref{Span: s.Name.Span, Target: b.target})
	bad := ""
	switch {
	case len(w.loops) == 0:
		bad = "集める文は、for の中にだけ書ける"
	case b.isParam, b.isLoopVar, !b.empty:
		bad = "集められるのは、空で宣言した val だけ"
	case b.partial:
		bad = "分かれ道（try と catch、match のアーム）の、一部の道だけが値を入れた val には、集められない"
	case !b.unassigned:
		bad = "もう、代入が済んでいる（一つの val に集められるのは、一つの for の中からだけ）"
	case len(w.loops) <= b.loops:
		bad = "集める先の val は、for の外で宣言する"
	}
	if bad == "" {
		for _, f := range w.arms {
			if arm, ok := f.by[b]; ok && arm != f.arm {
				bad = "同じ disjoint の、別のアームが、値を入れている"
				break
			}
		}
	}
	if bad != "" {
		a.errorf("WIRE_REQ14", s.Name.Span, "%s に集められない: %s", name, bad).Related = []diag.Related{related(b.span, "宣言")}
		a.evalExpr(w, s.Value, nil)
		return nil, false
	}
	var elem ir.Type
	if b.declType != nil {
		arr, isArray := b.declType.(ir.ArrayType)
		if !isArray {
			a.errorf("TYPE_REQ16", s.Name.Span, "集める先の val %s の型 %s は、並び（T[]）でない", name, typeName(b.declType))
		} else {
			elem = arr.Of
		}
	}
	var ctx *returnContext
	if elem != nil {
		ctx = &returnContext{returns: elem, code: "TYPE_REQ16"}
	} else if b.typed {
		ctx = &returnContext{unresolved: true}
	}
	t, expr, ok := a.evalExpr(w, s.Value, ctx)
	switch t.kind {
	case etNoValue:
		a.errorf("WIRE_REQ2", s.Value.NodeSpan(), "%s に集める式は値を持たない", name)
		t = unknownType()
	case etNever:
		a.errorf("WIRE_REQ2", s.Value.NodeSpan(), "%s に集める式は決して返らない", name)
		t = unknownType()
	case etRecord:
		// 解決失敗または非配列の明示型には TYPE_REQ7 を重ねない
		if elem == nil {
			if !b.typed {
				a.errorf("TYPE_REQ7", s.Value.NodeSpan(), "レコードリテラルの当てはめる先が決まらない（%s に集める式）。集める先の val に型を書く", name)
			}
			t = unknownType()
		}
	case etList:
		if elem == nil && b.typed {
			t = unknownType()
		} else if elem == nil {
			t = a.settle(t, s.Value.NodeSpan(), name+" に集める式")
		}
	case etNone:
		if !b.typed {
			a.errorf("TYPE_REQ23", s.Value.NodeSpan(), "val %s の型が決まらない（none からは、型を導けない）。val に型を書く（val %s: T?[]）", name, name)
			t = unknownType()
		}
	}
	var into *ir.ArmRef
	if elem != nil {
		if t.kind != etUnknown {
			fail, arm := a.assignInto(t, elem, s.Value.NodeSpan(), false)
			if fail != assignOK && fail != failAmbiguous {
				a.errorf("TYPE_REQ16", s.Value.NodeSpan(), "式の型 %s は、%s の要素の型 %s に渡せない", exprName(t), name, typeName(elem))
			}
			into = arm
		}
	} else if !b.typed {
		a.collectUntyped(b, name, t, s.Value.NodeSpan())
	}
	for _, f := range w.arms {
		if f.collectedBy[b] == nil {
			f.collectedBy[b] = map[int]bool{}
		}
		f.collectedBy[b][f.arm] = true
	}
	b.collected, b.filled = true, true
	if loop := w.loops[b.loops]; !slices.Contains(loop.completes, b) {
		loop.completes = append(loop.completes, b)
	}
	if !ok {
		return nil, false
	}
	return ir.CollectStmt{Name: name, Expr: expr, Arm: into, Span: a.irSpan(s.Span)}, true
}

func otherArm(arms map[int]bool, arm int) bool {
	for x := range arms {
		if x != arm {
			return true
		}
	}
	return false
}

// finishCollect は型未指定の collect 先 val の型を集めた要素型の配列として確定する。
func (a *analyzer) finishCollect(b *binding) {
	if !b.collected || b.typed || b.firstFill == nil || b.mixed {
		return
	}
	b.typ = valueType(ir.ArrayType{Of: b.firstFill.typ.typ})
}

// lowerDisjoint は disjoint 文を下ろす（アーム間の検査 DISJ_REQ1〜3 は後段）。
func (a *analyzer) lowerDisjoint(w *wiring, s *ast.DisjointStmt) ir.Statement {
	f := &disjointFrame{by: map[*binding]int{}, collectedBy: map[*binding]map[int]bool{}}
	w.arms = append(w.arms, f)
	w.pushSink(&f.assigned)
	w.depth++
	out := ir.DisjointStmt{Span: a.irSpan(s.Span)}
	var all []*binding
	for i, arm := range s.Arms {
		f.arm, f.assigned = i, nil
		stmts := a.lowerBlock(w, arm.Stmts)
		out.Arms = append(out.Arms, ir.Arm{Block: arm.Block, Statements: stmts, Span: a.irSpan(arm.Span)})
		// 次のアームからは、このアームが入れた val は未代入に戻す
		for _, b := range f.assigned {
			b.unassigned = true
		}
		all = append(all, f.assigned...)
	}
	w.depth--
	w.popSink()
	w.arms = w.arms[:len(w.arms)-1]
	// 脱出後は全アームの代入が済んでいる
	for _, b := range all {
		w.markAssigned(b)
	}
	return out
}

// lowerFor は for 文（WIRE_REQ4 / TYPE_REQ16）。
func (a *analyzer) lowerFor(w *wiring, s *ast.ForStmt) (ir.Statement, bool) {
	t, seq := a.evalAtom(w, s.Seq)
	t = a.settle(t, s.Seq.NodeSpan(), "for の並び")
	elem := unknownType()
	var elemType ir.Type
	switch {
	case t.kind == etUnknown:
	case t.kind == etValue && t.typ != nil:
		if arr, ok := t.typ.(ir.ArrayType); ok {
			elem, elemType = valueType(arr.Of), arr.Of
		} else {
			a.errorf("TYPE_REQ16", s.Seq.NodeSpan(), "for の並びの型 %s は、並び（T[]）でない", typeName(t.typ))
		}
	default:
		a.errorf("TYPE_REQ16", s.Seq.NodeSpan(), "for の並びは、型が並び（T[]）の値でなければならない")
	}
	loop := &loopFrame{}
	w.loops = append(w.loops, loop)
	w.depth++
	// ループ変数はブロック内だけで見えるよう外側に一時枠を積む
	w.scope.frames = append(w.scope.frames, map[string]*binding{})
	v := &binding{name: s.Var.Name, typ: elem, span: s.Var.Span, stmt: s.Span, isLoopVar: true, used: true, target: Target{Kind: TargetBinding, Decl: w.job.sym.fqn, Name: s.Var.Name, Span: s.Var.Span}}
	a.declareVal(w, v, "for の変数")
	v.used = false
	var body []ir.Statement
	if s.Body != nil {
		body = a.lowerBlock(w, s.Body.Stmts)
	}
	w.scope.frames = w.scope.frames[:len(w.scope.frames)-1]
	w.depth--
	w.loops = w.loops[:len(w.loops)-1]
	for _, b := range loop.completes {
		a.finishCollect(b)
		w.markAssigned(b)
	}
	if seq == nil {
		return nil, false
	}
	return ir.ForStmt{Var: s.Var.Name, VarType: elemType, Of: seq, Body: body, Disjoint: s.Disjoint, Span: a.irSpan(s.Span)}, true
}

// lowerReturn は return 文（WIRE_REQ2 / WIRE_REQ3 / TYPE_REQ3）。返らない式はどの型の return にも書ける。
func (a *analyzer) lowerReturn(w *wiring, s *ast.ReturnStmt, last bool) (ir.Statement, bool) {
	if w.job.deco != nil {
		a.errorf("DEC_REQ17", s.Span, "デコレータの本体に return は書けない。包んだ op の結果が、そのまま、呼び元に返る")
		return nil, false
	}
	op := w.job.op
	if op.Returns == nil {
		a.errorf("WIRE_REQ3", s.Span, "op %s は値を返さないので return を書けない", op.Name)
	} else if !last {
		a.errorf("WIRE_REQ3", s.Span, "return は本体の最後の文にだけ書ける（下の行が評価されないため）")
	}
	t, expr, ok := a.evalExpr(w, s.Value, &returnContext{returns: op.Returns, code: "TYPE_REQ3"})
	if !ok {
		return nil, false
	}
	var into *ir.ArmRef
	if t.kind == etNoValue {
		a.errorf("WIRE_REQ2", s.Value.NodeSpan(), "return の式は値を持たない")
	} else if op.Returns != nil {
		fail, arm := a.assignInto(t, op.Returns, s.Value.NodeSpan(), false)
		if fail != assignOK && fail != failAmbiguous {
			a.errorf("TYPE_REQ3", s.Value.NodeSpan(), "return の値の型 %s は op %s の戻り値の型 %s に渡せない", exprName(t), op.Name, typeName(op.Returns))
		}
		into = arm
	}
	return ir.ReturnStmt{Expr: expr, Arm: into, Span: a.irSpan(s.Span)}, true
}

// returnContext は当てはめ先の型文脈（return 式や型付き val）。
type returnContext struct {
	returns ir.Type
	// unresolved は明示型が解決失敗または非配列で当てはめ先に使えないか（TYPE_REQ7 の重複報告を抑止する）。
	unresolved bool
	code       string
}

func (a *analyzer) evalExpr(w *wiring, e ast.Expr, ret *returnContext) (exprType, ir.Expr, bool) {
	switch e := e.(type) {
	case nil:
		return unknownType(), nil, false
	case *ast.Call:
		t, call, ok := a.evalCall(w, e, nil)
		return t, ir.CallExpr{Call: call}, ok
	case *ast.Match:
		t, m := a.evalMatch(w, e, ret, true)
		return t, ir.MatchExpr{Match: m}, true
	case ast.Atom:
		t, atom := a.evalAtom(w, e)
		return t, ir.AtomExpr{Atom: atom}, atom != nil
	}
	return unknownType(), nil, false
}

// armContext は値 match アームの文脈（対象 Atom をそのまま渡して型不一致なら TYPE_REQ4 でなく MATCH_REQ4）。
type armContext struct {
	subject string
	cases   string
}

type callTarget struct {
	what   string
	params []ir.OpParam
}

// wrappedCall はデコレータ本体の包んだ関数の呼び出しか判定する。
func (a *analyzer) wrappedCall(w *wiring, c *ast.Call) (string, bool) {
	if w.job.deco == nil || len(c.Callee.Segments) != 1 {
		return "", false
	}
	head := c.Callee.Segments[0]
	if b, ok := w.scope.lookup(head.Name); ok && b.wrapped {
		a.refs = append(a.refs, Ref{Span: head.Span, Target: b.target})
		return head.Name, true
	}
	return "", false
}

// evalCall は呼び出し（op / read / effect / 状態.操作）を下ろす（TYPE_REQ4 / MATCH_REQ4 / NS_REQ4 / NS_REQ5）。
func (a *analyzer) evalCall(w *wiring, c *ast.Call, arm *armContext) (exprType, ir.Call, bool) {
	call := ir.Call{Span: a.irSpan(c.Span)}
	if w.job.exc != nil {
		a.errorf("WIRE_REQ17", c.Span, "例外 %s の本体に、呼び出しは書けない（本体は、引数から、形の値を作るだけ）", w.job.sym.fqn)
		return unknownType(), call, false
	}
	if name, ok := a.wrappedCall(w, c); ok {
		call.Callee = ir.ProceedCallee{}
		if len(c.Args) > 0 {
			a.errorf("DEC_REQ15", c.Args[0].NodeSpan(), "包んだ関数の呼び出し %s() に、引数は書かない。包んだ op は、呼ばれたときの引数のまま、動く", name)
		}
		switch {
		case len(w.loops) > 0 || len(w.arms) > 0:
			a.errorf("DEC_REQ15", c.Span, "包んだ関数の呼び出し %s() は、for と disjoint の中には書けない。書けるのは、本体のいちばん外の文と、その match のアームの本体", name)
		default:
			for _, f := range w.tries {
				if f.inCatch {
					a.errorf("DEC_REQ15", c.Span, "包んだ関数の呼び出し %s() は、catch のブロックには書けない（受ける道が、包んだ op を、もう一度呼ぶことになる）", name)
					break
				}
				if f.first != c {
					a.errorf("DEC_REQ15", c.Span, "包んだ関数の呼び出し %s() を、try のブロックに書くなら、最初の文（try { %s(); … } catch (e) { … }）", name, name)
					break
				}
			}
		}
		return noValue(), call, true
	}
	args := a.evalArgs(w, c.Args)
	r, ok := a.resolve(c.Callee, w.sc, acCallPos)
	if !ok {
		return unknownType(), call, false
	}
	var target callTarget
	var result exprType
	if r.kind != rStateOp && a.rejectImplicitCall(r.sym, c.Callee.Span, "配線") {
		return unknownType(), call, false
	}
	switch {
	case r.kind == rStateOp:
		direct, ok := a.directEffect(w.sc.ns, r, c.Callee)
		if !ok {
			return unknownType(), call, false
		}
		call.Callee = ir.EffectCallee{Effect: direct.effect}
		if !direct.valid {
			// 呼べない操作（STATE_REQ1 / STATE_REQ6）には引数の誤りを重ねない
			return noValue(), call, true
		}
		target, result = direct.target, noValue()
	case r.sym.kind == kindOp:
		op, ok := a.lower(r.sym).(*ir.Op)
		if !ok {
			return unknownType(), call, false
		}
		a.checkNS5(r.sym, w.sc.ns, c.Callee.Span)
		if w.job.decl != nil && w.job.exc == nil {
			a.checkWIRE20(w.job.sym, w.job.decl, r.sym, c.Callee.Span)
		}
		call.Callee = ir.OpCallee{Op: op.Name}
		target, result = callTarget{what: "op " + op.Name, params: op.Params}, callType(op.Returns)
	case r.sym.kind == kindRead:
		rd, ok := a.lower(r.sym).(*ir.Read)
		if !ok {
			return unknownType(), call, false
		}
		a.checkNS6(r.sym, w.sc.ns, c.Callee.Span)
		call.Callee = ir.ReadCallee{Read: rd.Name}
		target, result = callTarget{what: "read " + rd.Name, params: rd.Params}, unknownType()
		if rd.Returns != nil {
			result = valueType(rd.Returns)
		}
	case r.sym.kind == kindEffect:
		e, ok := a.lower(r.sym).(*ir.Effect)
		if !ok {
			return unknownType(), call, false
		}
		a.checkNS6(r.sym, w.sc.ns, c.Callee.Span)
		call.Callee = ir.EffectCallee{Effect: ir.NamedEffect{Effect: e.Name}}
		target, result = callTarget{what: "効果 " + e.Name, params: e.Params}, noValue()
	default:
		return unknownType(), call, false
	}
	call.Args = a.bindArgs(target, args, arm)
	return result, call, true
}

// bindArgs は位置引数を仮引数に対応付けて型照合する（超過は TYPE_REQ4。不足と必須フィールドは後段の BIND_REQ4）。
func (a *analyzer) bindArgs(target callTarget, args []evaluatedArg, arm *armContext) []ir.CallArg {
	var out []ir.CallArg
	for i, arg := range args {
		if i >= len(target.params) {
			a.errorf("TYPE_REQ4", arg.span, "%s の引数は %d 個で、渡した引数が多い", target.what, len(target.params))
			break
		}
		p := target.params[i]
		out = append(out, ir.CallArg{Param: p.Name, Value: arg.atom, Arm: a.checkArg(target.what, p, arg, arm)})
	}
	return out
}

type directCall struct {
	effect ir.DirectEffect
	target callTarget
	valid  bool
}

// directEffect は直接呼び出す組み込み効果「状態.操作」（別名前空間は RES_REQ5、操作不整合は STATE_REQ1、list の put/delete は STATE_REQ6）。
func (a *analyzer) directEffect(ns *namespace, r resolved, callee ast.QualifiedName) (directCall, bool) {
	if r.sym.ns != ns {
		a.errorf("RES_REQ5", callee.Span, "状態 %s は別の名前空間のもので、その操作は直には呼べない（状態を書けるのは持ち主の名前空間 %s の配線だけ。その名前空間の op を通す）", r.sym.fqn, nsName(r.sym.ns))
		return directCall{}, false
	}
	st, ok := a.lower(r.sym).(*ir.State)
	if !ok {
		return directCall{}, false
	}
	opSpan := callee.Last().Span
	out := directCall{
		effect: ir.DirectEffect{State: st.Name, Operation: r.op},
		target: callTarget{what: fmt.Sprintf("状態 %s の %s", st.Name, r.op)},
	}
	if !a.checkSTATE1(r.sym, r.op, opSpan) {
		return out, true
	}
	if st.Shape == ir.StateList && r.op != ir.OpPost {
		a.errorf("STATE_REQ6", opSpan, "list の状態 %s の %s は、直には呼べない（どの列かを、引数から決める規則がない。名前を付けた effect を宣言して呼ぶ: effect fn 名前(…): effects %s.%s;。plugins/language/spec/check.hozo「直に呼ぶ組み込みの効果」）", st.Name, r.op, lastSegment(st.Name), r.op)
		return out, true
	}
	if r.op != ir.OpDelete && st.Element != nil {
		out.target.params = []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
	}
	out.valid = true
	return out, true
}

func lastSegment(fqn string) string {
	if i := strings.LastIndex(fqn, "."); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

// checkNS5 は NS_REQ4（別名前空間の非 export op 呼び出し）。
func (a *analyzer) checkNS5(op *symbol, from *namespace, span source.Span) {
	d, ok := op.node.(*ast.OpDecl)
	if !ok || d.Export || op.ns == from {
		return
	}
	a.errorf("NS_REQ4", span, "op %s は名前空間 %s の内部の op で、別の名前空間 %s からは呼べない（呼べるようにするには export を付ける）", op.fqn, nsName(op.ns), nsName(from)).
		Related = []diag.Related{related(op.nameSpan, "op %s の宣言", op.fqn)}
}

// checkNS6 は NS_REQ5（別名前空間の read / effect 呼び出し）。
func (a *analyzer) checkNS6(decl *symbol, from *namespace, span source.Span) {
	if decl.ns == from {
		return
	}
	a.errorf("NS_REQ5", span, "%s %s は名前空間 %s のもので、別の名前空間 %s の配線からは呼べない（read と効果を呼べるのは、宣言した名前空間の配線だけ。その名前空間の op を通す）", decl.kind, decl.fqn, nsName(decl.ns), nsName(from)).
		Related = []diag.Related{related(decl.nameSpan, "%s %s の宣言", decl.kind, decl.fqn)}
}

type evaluatedArg struct {
	typ  exprType
	atom ir.Atom
	span source.Span
	key  string
	text string
}

func (a *analyzer) evalArgs(w *wiring, atoms []ast.Atom) []evaluatedArg {
	out := make([]evaluatedArg, 0, len(atoms))
	for _, at := range atoms {
		if at == nil {
			continue
		}
		t, atom, key := a.evalAtomKey(w, at)
		out = append(out, evaluatedArg{typ: t, atom: atom, span: at.NodeSpan(), key: key, text: a.text(at.NodeSpan())})
	}
	return out
}

// checkArg は引数の型照合（TYPE_REQ1 / TYPE_REQ4。絞り込んだ対象 Atom の不一致は MATCH_REQ4）。
func (a *analyzer) checkArg(what string, p ir.OpParam, arg evaluatedArg, arm *armContext) *ir.ArmRef {
	if p.Type == nil {
		return nil
	}
	a.callArgs++
	fail, into := a.assignInto(arg.typ, p.Type, arg.span, false)
	a.callArgs--
	if fail == assignOK || fail == failAmbiguous {
		return into
	}
	if arm != nil && arm.subject != "" && arg.key == arm.subject {
		a.errorf("MATCH_REQ4", arg.span, "アーム %s の中で %s の型は %s で、%s の引数 %s の型 %s に渡せない", arm.cases, arg.text, exprName(arg.typ), what, p.Name, typeName(p.Type))
		return nil
	}
	a.errorf(string(fail), arg.span, "%s", failMessage(fail, fmt.Sprintf("%s の引数 %s", what, p.Name), arg.typ, p.Type))
	return nil
}

func (a *analyzer) evalAtom(w *wiring, at ast.Atom) (exprType, ir.Atom) {
	t, atom, _ := a.evalAtomKey(w, at)
	return t, atom
}

// evalAtomKey は Atom の型・IR と同一性キー（narrowKey）を返す（別名前空間の状態は RES_REQ5）。
func (a *analyzer) evalAtomKey(w *wiring, at ast.Atom) (exprType, ir.Atom, string) {
	switch at := at.(type) {
	case *ast.ListLit:
		t, atom := a.evalList(w, at)
		return t, atom, ""
	case *ast.Coalesce:
		t, atom := a.evalCoalesce(w, at)
		return t, atom, ""
	case *ast.NameAtom:
		span := a.irSpan(at.Span)
		if e := a.caughtOf(w, at); e != nil && len(at.Name.Segments) > 1 {
			return a.caughtField(w, at, e)
		}
		if e := a.caughtOf(w, at); e != nil {
			a.errorf("WIRE_REQ16", at.Span, "受けた例外 %s は、値ではない。書けるのは、match (%s by 分類) の対象と、throw %s だけ", e.name, e.name, e.name)
			a.refs = append(a.refs, Ref{Span: at.Name.Segments[0].Span, Target: e.target})
			return unknownType(), ir.NameAtom{Path: segmentsOf(at.Name), Span: span}, ""
		}
		r, ok := a.resolve(at.Name, w.vsc, acValue|acState|acAmbient|acVariant)
		if !ok {
			return unknownType(), ir.NameAtom{Path: segmentsOf(at.Name), Span: span}, ""
		}
		if r.kind == rVariant {
			t, atom := a.enumValue(r, at.Span)
			if atom == nil {
				atom = ir.NameAtom{Path: segmentsOf(at.Name), Span: span}
			}
			return t, atom, ""
		}
		if r.kind == rDecl && r.sym.kind == kindAmbient {
			av, err := a.ambientValue(r.sym, w.vsc, at.Name.Span)
			if err != nil {
				a.reportResolve(err)
				return unknownType(), ir.NameAtom{Path: segmentsOf(at.Name), Span: span}, ""
			}
			r = resolved{kind: rValue, value: av}
		}
		v := r.value
		if v != nil && v.ambient != nil {
			return v.typ, ir.AmbientAtom{Ambient: v.ambient.fqn, Path: orEmpty(v.fields), Span: span}, narrowKey(v.root, v.fields)
		}
		if r.kind == rDecl {
			sv, err := a.stateValue(r.sym, w.vsc, at.Name.Span)
			if err != nil {
				a.reportResolve(err)
				return unknownType(), ir.NameAtom{Path: segmentsOf(at.Name), Span: span}, ""
			}
			v = sv
		}
		key := narrowKey(v.root, v.fields)
		if v.state != nil {
			return v.typ, ir.StateAtom{State: v.state.fqn, Path: v.fields, Span: span}, key
		}
		return v.typ, ir.NameAtom{Path: segmentsOf(at.Name), Span: span}, key
	case *ast.Literal:
		value := a.lowerLiteral(at)
		return literalType(at.Kind, value), ir.LiteralAtom{Literal: value, Span: a.irSpan(at.Span)}, ""
	case *ast.NoneAtom:
		return noneType(), ir.NoneAtom{Span: a.irSpan(at.Span)}, ""
	case *ast.RecordLit:
		t, atom := a.evalRecord(w, at)
		return t, atom, ""
	}
	return unknownType(), nil, ""
}

// evalRecord はレコードリテラルを下ろす（省略記法 `{ item }` を展開。型は当てはめ先が決まるまで etRecord）。
func (a *analyzer) evalRecord(w *wiring, r *ast.RecordLit) (exprType, ir.Atom) {
	rv := &recordVal{span: r.Span}
	atom := ir.RecordAtom{Span: a.irSpan(r.Span)}
	for _, f := range r.Fields {
		if f == nil {
			continue
		}
		value := f.Value
		if value == nil {
			value = &ast.NameAtom{Span: f.Name.Span, Name: ast.QualifiedName{Span: f.Name.Span, Segments: []ast.Ident{f.Name}}}
		}
		t, va := a.evalAtom(w, value)
		rv.fields = append(rv.fields, recordFieldVal{name: f.Name.Name, span: f.Name.Span, valueSpan: value.NodeSpan(), typ: t})
		atom.Fields = append(atom.Fields, ir.RecordField{Name: f.Name.Name, Value: va})
	}
	for i := range rv.fields {
		rv.fields[i].out = &atom.Fields[i] // 当てはめが、入ったアームを書く先
	}
	return exprType{kind: etRecord, rec: rv}, atom
}

func segmentsOf(qn ast.QualifiedName) []string {
	out := make([]string, len(qn.Segments))
	for i, s := range qn.Segments {
		out[i] = s.Name
	}
	return out
}

// matchClass は match が使う分類（classify 宣言または標準の分類 list / nullable）。
type matchClass struct {
	name     string
	classify *ir.Classify
	cases    []string
}

func (c *matchClass) label() string {
	if c.classify == nil {
		return "標準の分類 " + c.name + " "
	}
	return "classify " + c.name + " "
}

func classOf(c *ir.Classify) *matchClass {
	mc := &matchClass{name: c.Name, classify: c}
	for _, cs := range c.Cases {
		mc.cases = append(mc.cases, cs.Name)
	}
	return mc
}

func standardClass(name string) *matchClass {
	return &matchClass{name: name, cases: ir.StandardCases(name)}
}

// evalMatch は match を下ろす（MATCH_REQ2 / MATCH_REQ4 / MATCH_REQ6〜8 / WIRE_REQ21）。
func (a *analyzer) evalMatch(w *wiring, m *ast.Match, ret *returnContext, value bool) (exprType, ir.Match) {
	if m.Subject != nil {
		if e := a.caughtOf(w, m.Subject); e != nil {
			return a.evalCaughtMatch(w, m, e, true, ret, value)
		}
	}
	out := ir.Match{Span: a.irSpan(m.Span)}
	var class *matchClass
	var subject *matchValue
	if m.Builtin {
		class = standardClass(m.Classifier.String())
		out.Classify = class.name
		out.Subject, subject = a.standardSubject(w, m)
	} else {
		c := a.resolveClassifier(w, m)
		if c != nil {
			class = classOf(c)
			out.Classify = c.Name
			if w.job.exc != nil && c.DecidedBy == ir.DecidedPredicate {
				a.errorf("WIRE_REQ21", m.Span, "例外 %s の本体の match に、述語で決まる分類は使えない（判定は、人が書く関数の呼び出し。型で決まる分類を使うか、投げる側で分ける）", w.job.sym.fqn)
			}
		}
		out.Subject, subject = a.matchSubject(w, m, c)
	}
	var rest []string
	if class != nil {
		rest = a.checkArmCases(class, m)
	}
	arms, irArms := a.evalArms(w, m, class, subject, rest, value, ret, nil)
	out.Arms = irArms
	return a.matchType(arms, m, ret, out.Arms), out
}

// evalArms は全アームを評価する。返らないアームを除いた全アームが代入した val だけを引き継ぎ、一部のみの val は合流後の読み書きを禁じる。
func (a *analyzer) evalArms(w *wiring, m *ast.Match, class *matchClass, subject *matchValue, rest []string, value bool, ret *returnContext, each func(arm *ast.MatchArm) func()) ([]armResult, []ir.MatchArm) {
	var arms []armResult
	var out []ir.MatchArm
	var sink []*binding
	w.pushSink(&sink)
	var assigned [][]*binding
	for _, arm := range m.Arms {
		if arm == nil {
			continue
		}
		sink = nil
		var after func()
		if each != nil {
			after = each(arm)
		}
		t, ia := a.evalArm(w, arm, class, subject, rest, value, ret)
		if after != nil {
			after()
		}
		arms = append(arms, armResult{typ: t, span: arm.Span})
		out = append(out, ia)
		if t.kind != etNever {
			assigned = append(assigned, sink)
		}
		// 次のアームからは、このアームが入れた val は未代入に戻す
		for _, b := range sink {
			b.unassigned = true
		}
	}
	w.popSink()
	count := map[*binding]int{}
	var order []*binding
	for _, list := range assigned {
		seen := map[*binding]bool{}
		for _, b := range list {
			if seen[b] {
				continue
			}
			seen[b] = true
			if count[b] == 0 {
				order = append(order, b)
			}
			count[b]++
		}
	}
	for _, b := range order {
		if count[b] == len(assigned) {
			w.markAssigned(b)
		} else {
			b.unassigned, b.partial = true, true
		}
	}
	return arms, out
}

type matchValue struct {
	// key は対象が名前 Atom のときの narrowKey（リテラルや none なら空で絞り込みなし）。
	key string
	typ exprType
}

// matchSubject は `match ([x] by C)` の対象を検証する（MATCH_REQ6 / MATCH_REQ7）。
func (a *analyzer) matchSubject(w *wiring, m *ast.Match, c *ir.Classify) (ir.MatchSubject, *matchValue) {
	if c != nil && c.IsSubjectless() {
		a.errorf("MATCH_REQ7", m.Classifier.Span, "classify %s は、対象のない分類（of never）なので、match の by には書けない（当たる値がない）", c.Name)
		if m.Subject != nil {
			a.evalAtom(w, m.Subject)
		}
		return nil, nil
	}
	if c != nil && c.IsExceptionClass() {
		a.errorf("MATCH_REQ7", m.Classifier.Span, "classify %s は、例外の分類（of any exception）なので、受けた例外（catch (e) の e）の match にだけ書ける", c.Name)
		if m.Subject != nil {
			a.evalAtom(w, m.Subject)
		}
		return nil, nil
	}
	if c != nil {
		if _, isStates := c.SubjectStates(); isStates {
			if m.Subject != nil {
				if n, ok := m.Subject.(*ast.NameAtom); ok {
					a.peek(n.Name, w.vsc) // 束縛を書いていれば使ったことにする（WIRE_REQ8 を重ねない）
				}
				a.errorf("MATCH_REQ7", m.Subject.NodeSpan(), "classify %s は状態の分類なので、match に対象は書けない（対象は分類の宣言が持つ。match (by %s) と書く）", c.Name, m.Classifier.String())
			}
			return ir.ClassifyOwnedSubject{}, nil
		}
	}
	if m.Subject == nil {
		if c != nil && c.SubjectType() != nil {
			a.errorf("MATCH_REQ7", m.Classifier.Span, "classify %s は%sなので、match に対象が要る（match (値 by %s) と書く）", c.Name, classifyKindName(c), m.Classifier.String())
		}
		return nil, nil
	}
	typ, atom, key := a.evalAtomKey(w, m.Subject)
	typ = a.settle(typ, m.Subject.NodeSpan(), "match の対象")
	value := &matchValue{typ: typ, key: key}
	if c != nil {
		a.checkMATCH6(typ, c, m)
	}
	if atom == nil {
		return nil, value
	}
	return ir.ValueSubject{Atom: atom}, value
}

// standardSubject は `by list` / `by nullable` の対象を検証する（MATCH_REQ7）。
func (a *analyzer) standardSubject(w *wiring, m *ast.Match) (ir.MatchSubject, *matchValue) {
	name := m.Classifier.String()
	if m.Subject == nil {
		a.errorf("MATCH_REQ7", m.Classifier.Span, "match の by %s には対象の値が要る（match (値 by %s) と書く）", name, name)
		return nil, nil
	}
	typ, atom, key := a.evalAtomKey(w, m.Subject)
	typ = a.settle(typ, m.Subject.NodeSpan(), "match の対象")
	value := &matchValue{typ: typ, key: key}
	if typ.kind != etUnknown {
		ok := false
		if typ.kind == etValue {
			switch uncase(typ.typ).(type) {
			case ir.ArrayType:
				ok = name == ir.ClassifyList
			case ir.OptionalType:
				ok = name == ir.ClassifyNullable
			}
		}
		if !ok {
			want := "list<T>（T[]）"
			if name == ir.ClassifyNullable {
				want = "nullable<T>（T?）"
			}
			a.errorf("MATCH_REQ7", m.Subject.NodeSpan(), "match (… by %s) の対象の型は %s でなければならないが、%s", name, want, exprName(typ))
			value.typ = unknownType()
		}
	}
	if atom == nil {
		return nil, value
	}
	return ir.ValueSubject{Atom: atom}, value
}

// resolveClassifier は match の分類を解決する（別名前空間の状態の分類は状態読み出しのため RES_REQ5）。
func (a *analyzer) resolveClassifier(w *wiring, m *ast.Match) *ir.Classify {
	r, ok := a.resolve(m.Classifier, &scope{ns: w.sc.ns}, acClassify)
	if !ok {
		return nil
	}
	c, _ := a.lower(r.sym).(*ir.Classify)
	if c == nil {
		return nil
	}
	if _, isStates := c.SubjectStates(); isStates && r.sym.ns != w.sc.ns {
		a.errorf("RES_REQ5", m.Classifier.Span, "classify %s は別の名前空間の状態の分類で、match (by …) では読めない（状態を読めるのは持ち主の名前空間 %s の配線だけ。その名前空間の op を通して読む）", c.Name, nsName(r.sym.ns))
		return nil
	}
	return c
}

// checkMATCH6 は MATCH_REQ6（対象型が分類の対象型に渡せない）。
func (a *analyzer) checkMATCH6(subject exprType, c *ir.Classify, m *ast.Match) {
	want := c.SubjectType()
	if want == nil || subject.kind == etUnknown {
		return
	}
	if a.assign(subject, want) != assignOK {
		a.errorf("MATCH_REQ6", m.Subject.NodeSpan(), "match の対象の型 %s は classify %s の対象の型 %s に渡せない", exprName(subject), c.Name, typeName(want))
	}
}

// checkArmCases はアームのケースを検証し（MATCH_REQ2 / MATCH_REQ8）、else アームが受けるケース列を宣言順で返す。
func (a *analyzer) checkArmCases(c *matchClass, m *ast.Match) []string {
	seen := map[string]bool{}
	var extra []string
	var elseArm *ast.MatchArm
	for _, arm := range m.Arms {
		if arm == nil {
			continue
		}
		if arm.Else {
			if elseArm == nil {
				elseArm = arm
			}
			continue
		}
		for _, cs := range arm.Cases {
			switch {
			case !contains(c.cases, cs.Name):
				extra = append(extra, cs.Name)
			case seen[cs.Name]:
				extra = append(extra, cs.Name)
			default:
				seen[cs.Name] = true
			}
		}
	}
	var unnamed []string
	for _, name := range c.cases {
		if !seen[name] {
			unnamed = append(unnamed, name)
		}
	}
	var missing, rest []string
	switch {
	case elseArm != nil:
		rest = unnamed
	case !m.Dropped:
		// 読めなかったアームが受けるケースは不明なため、足りないケースは報告しない
		missing = unnamed
	}
	var problems []string
	if len(missing) > 0 {
		problems = append(problems, "足りないケース: "+join(missing))
	}
	if len(extra) > 0 {
		problems = append(problems, "知らないか重複したケース: "+join(extra))
	}
	if len(problems) > 0 {
		d := a.errorf("MATCH_REQ2", m.Classifier.Span, "match のアームが %sのケース（%s）と合わない（%s）", c.label(), strings.Join(c.cases, " / "), strings.Join(problems, "。"))
		d.Data = map[string]any{"missing": orEmpty(missing), "extra": orEmpty(extra)}
	}
	if elseArm != nil && len(rest) == 0 {
		a.errorf("MATCH_REQ8", elseArm.Span, "else のアームが受けるケースがない（ほかのアームが、%sのすべてのケース（%s）を並べている。else のアームは要らない）", c.label(), strings.Join(c.cases, " / "))
	}
	return rest
}

func orEmpty(s []string) []string {
	if s == nil {
		return []string{}
	}
	return s
}

type armResult struct {
	typ  exprType
	span source.Span
}

// evalArm はアーム一つを絞り込み（narrowArm）のもとで評価する。
func (a *analyzer) evalArm(w *wiring, arm *ast.MatchArm, class *matchClass, value *matchValue, rest []string, isValue bool, ret *returnContext) (exprType, ir.MatchArm) {
	out := ir.MatchArm{Span: a.irSpan(arm.Span), Else: arm.Else}
	var cases []string
	label := ""
	if arm.Else {
		// else アームの cases には受けるケースを宣言順で展開する
		cases = append(cases, rest...)
		label = "else（" + strings.Join(cases, ", ") + "）"
	} else {
		cases = make([]string, 0, len(arm.Cases))
		for _, cs := range arm.Cases {
			cases = append(cases, cs.Name)
			if class != nil && class.classify != nil && contains(class.cases, cs.Name) {
				a.addRef(cs.Span, Target{Kind: TargetCase, Decl: class.name, Name: cs.Name, Span: a.caseSpan(class.classify, cs.Name)})
			}
		}
		label = strings.Join(cases, ", ")
	}
	out.Cases = cases
	var ctx *armContext
	if value != nil {
		ctx = &armContext{subject: value.key, cases: label}
	}
	narrow, narrowed := a.narrowArm(arm.Else, cases, class, value)
	out.Narrowed = narrowed
	outer := w.scope.narrow
	if len(narrow) > 0 {
		merged := map[string]exprType{}
		for k, v := range outer {
			merged[k] = v
		}
		for k, v := range narrow {
			merged[k] = v
		}
		w.scope.narrow = merged
	}
	defer func() { w.scope.narrow = outer }()

	switch body := arm.Body.(type) {
	case *ast.ArmBlock:
		t, block := a.lowerArmBlock(w, body, isValue, ret)
		out.Body = block
		return t, out
	case *ast.Call:
		t, call, _ := a.evalCall(w, body, ctx)
		out.Body = ir.CallExpr{Call: call}
		return t, out
	case *ast.Throw:
		out.Body = a.lowerThrow(w, body, ctx)
		return neverType(), out
	case *ast.NoneAtom:
		// アーム本体の none は atom でなく body の none にする
		out.Body = ir.NoneBody{}
		return noneType(), out
	case ast.Atom:
		t, atom := a.evalAtom(w, body)
		if atom != nil {
			out.Body = ir.AtomExpr{Atom: atom}
		}
		return t, out
	}
	return unknownType(), out
}

func (w *wiring) directArmBlock() *armBlockFrame {
	if n := len(w.armBlocks); n > 0 && w.armBlocks[n-1].depth == w.depth {
		return w.armBlocks[n-1]
	}
	return nil
}

// lowerArmBlock はアームのブロックを下ろす（値 match の末尾が return / throw / 返らない式でなければ WIRE_REQ3）。
func (a *analyzer) lowerArmBlock(w *wiring, b *ast.ArmBlock, value bool, ret *returnContext) (exprType, ir.BlockBody) {
	w.depth++
	f := &armBlockFrame{depth: w.depth, value: value, ret: ret}
	w.armBlocks = append(w.armBlocks, f)
	var stmts []ir.Statement
	if b.Block != nil {
		stmts = a.lowerBlock(w, b.Block.Stmts)
	}
	w.armBlocks = w.armBlocks[:len(w.armBlocks)-1]
	w.depth--
	out := ir.BlockBody{Statements: orEmptyStmts(stmts), Never: f.never}
	switch {
	case f.never:
		// `return <返らない式>;` で終わるブロックもその式を value に持つ
		if value && f.returned {
			out.Value = f.expr
		}
		return neverType(), out
	case !value:
		return noValue(), out
	case f.returned:
		out.Value = f.expr
		return f.typ, out
	case f.sawReturn:
		return unknownType(), out
	}
	a.errorf("WIRE_REQ3", b.Span, "値を返す match のアームのブロックは、最後の文に、return（アームの値）か、throw か、返らない式の文を書く")
	return unknownType(), out
}

func orEmptyStmts(s []ir.Statement) []ir.Statement {
	if s == nil {
		return []ir.Statement{}
	}
	return s
}

// lowerArmReturn はアームブロック直下の return（文 match なら WIRE_REQ13、末尾以外は WIRE_REQ3、値なしは WIRE_REQ2）。
func (a *analyzer) lowerArmReturn(w *wiring, f *armBlockFrame, s *ast.ReturnStmt, last bool) {
	if !f.value {
		a.errorf("WIRE_REQ13", s.Span, "文としての match のアームのブロックに、return は書けない（値は、外で空で宣言した val に入れて渡す）")
		a.evalExpr(w, s.Value, nil)
		return
	}
	f.sawReturn = true
	if !last {
		a.errorf("WIRE_REQ3", s.Span, "return は、アームのブロックの最後の文にだけ書ける（下の行が評価されないため）")
	}
	t, expr, ok := a.evalExpr(w, s.Value, f.ret)
	if t.kind == etNoValue {
		a.errorf("WIRE_REQ2", s.Value.NodeSpan(), "return の式は値を持たない")
		t = unknownType()
	}
	if !ok || !last {
		return
	}
	f.returned, f.typ, f.expr = true, t, expr
	if t.kind == etNever {
		f.never = true
	}
}

// lowerThrow は throw を下ろす（例外ユニオンやデコレータ引数は RES_REQ4）。
func (a *analyzer) lowerThrow(w *wiring, t *ast.Throw, arm *armContext) ir.ArmBody {
	body := ir.ThrowBody{Span: a.irSpan(t.Span)}
	if w.job.exc != nil {
		a.errorf("WIRE_REQ17", t.Span, "例外 %s の本体に、throw は書けない（本体は、引数から、形の値を作るだけ）", w.job.sym.fqn)
		return body
	}
	if len(t.Exception.Segments) == 1 {
		// `throw e` ではスコープ内の受けた例外名を例外宣言より優先する
		if e, found := w.scope.lookup(t.Exception.Segments[0].Name); found && e.caught {
			a.refs = append(a.refs, Ref{Span: t.Exception.Segments[0].Span, Target: e.target})
			if len(t.Args) > 0 {
				a.errorf("WIRE_REQ16", t.Exception.Span, "throw %s に、引数は書けない（受けた例外を、そのまま投げ直す）", e.name)
				a.evalArgs(w, t.Args)
			}
			body.Caught = ir.Opt(e.name)
			return body
		}
	}
	args := a.evalArgs(w, t.Args)
	r, ok := a.resolve(t.Exception, &scope{ns: w.sc.ns}, acException)
	if !ok {
		return body
	}
	body.Exception = r.sym.fqn
	if e, ok := a.lower(r.sym).(*ir.Exception); ok {
		body.Args = a.bindArgs(callTarget{what: "例外 " + e.Name, params: e.Params}, args, arm)
	}
	return body
}

// narrowArm はアーム内で外と型が変わる対象だけの絞り込み表と IR の Narrowing 列を返す。
func (a *analyzer) narrowArm(isElse bool, cases []string, class *matchClass, value *matchValue) (map[string]exprType, []ir.Narrowing) {
	if class == nil {
		return nil, nil
	}
	if len(cases) == 0 {
		return nil, nil // 受けるケースがない else のアーム（MATCH_REQ8）
	}
	if value != nil {
		if value.typ.kind != etValue || value.key == "" {
			return nil, nil // 対象が名前でない Atom なら、絞り込みは何にも掛からない
		}
		x := value.typ.typ
		n := a.narrowValue(x, isElse, cases, class)
		if n == nil || ir.TypeEqual(n, x) {
			return nil, nil
		}
		return map[string]exprType{value.key: valueType(n)}, []ir.Narrowing{{Type: n}}
	}
	if class.classify == nil || (isElse && len(cases) != 1) {
		// 状態の分類の else アームは受けるケースが 1 つだけのときのみ絞り込む
		return nil, nil
	}
	states, isStates := class.classify.SubjectStates()
	if !isStates {
		return nil, nil
	}
	var narrow map[string]exprType
	var narrowed []ir.Narrowing
	for _, state := range states {
		sym := a.syms[state]
		if sym == nil {
			continue
		}
		st, ok := a.lower(sym).(*ir.State)
		if !ok || st.Type == nil {
			continue
		}
		n := a.writtenType(class.classify, cases, state)
		if n == nil || a.assignType(st.Type, n) {
			continue
		}
		if narrow == nil {
			narrow = map[string]exprType{}
		}
		narrow[narrowKey("s:"+state, nil)] = valueType(n)
		narrowed = append(narrowed, ir.Narrowing{State: ir.Opt(state), Type: n})
	}
	return narrow, narrowed
}

// narrowValue は値 match のアーム内での対象の型を返す。
func (a *analyzer) narrowValue(x ir.Type, isElse bool, cases []string, class *matchClass) ir.Type {
	if class.classify == nil {
		if class.name == ir.ClassifyNullable && len(cases) == 1 && cases[0] == ir.CaseSome {
			if o, ok := uncase(x).(ir.OptionalType); ok {
				return o.Of
			}
		}
		return x
	}
	if _, isStates := class.classify.SubjectStates(); isStates {
		return x
	}
	// else で複数ケースを受けるときは絞り込みを捨て、全ケースが同じ as 型を持てば（x が渡せる場合を除き）その型にする
	base := uncase(x)
	if !isElse || len(cases) == 1 {
		if n := a.writtenType(class.classify, cases, ""); n != nil && !a.assignType(base, n) {
			if _, narrowed := n.(ir.CaseType); narrowed {
				// 書いた型が既に絞り込んだ型ならその型のまま（二つの分類の絞り込みを同時に持つ型はない）
				return n
			}
			base = n
		}
	}
	return ir.Case(class.classify.Name, cases, base)
}

// writtenType は cases の全ケースが同じ as 型を持てばその型、そうでなければ nil。
func (a *analyzer) writtenType(c *ir.Classify, cases []string, state string) ir.Type {
	var t ir.Type
	for _, name := range cases {
		cs := c.Case(name)
		if cs == nil {
			return nil
		}
		var as *ir.CaseTyping
		for i := range cs.As {
			if ir.Val(cs.As[i].State) == state {
				as = &cs.As[i]
			}
		}
		if as == nil || as.Type == nil {
			return nil
		}
		if t != nil && !ir.TypeEqual(t, as.Type) {
			return nil
		}
		t = as.Type
	}
	return t
}

// dropNarrowing は U on C.K から絞り込みを捨てる（配列は要素も再帰的に捨てるが、optional 内の絞り込みは捨てない）。
func dropNarrowing(t ir.Type) ir.Type {
	switch x := t.(type) {
	case ir.CaseType:
		return x.Of
	case ir.ArrayType:
		return ir.Array(dropNarrowing(x.Of))
	}
	return t
}

func (a *analyzer) caseSpan(c *ir.Classify, name string) source.Span {
	if s := a.syms[c.Name]; s != nil {
		if span, ok := classifyCaseSpan(s, name); ok {
			return span
		}
	}
	return source.Span{}
}

// matchType は match 式の型をそろえる（TYPE_REQ7 / TYPE_REQ8）。
func (a *analyzer) matchType(arms []armResult, m *ast.Match, ret *returnContext, outArms []ir.MatchArm) exprType {
	var typed, literals, records []armResult
	hasNone, hasNoValue, unknown, returning := false, false, false, false
	for _, arm := range arms {
		switch arm.typ.kind {
		case etNever:
			continue
		case etUnknown:
			unknown = true
		case etNone:
			hasNone = true
		case etNoValue:
			hasNoValue = true
		case etValue:
			typed = append(typed, arm)
		case etLiteral:
			literals = append(literals, arm)
		case etRecord:
			records = append(records, arm)
		case etList:
			if arm.typ.typ != nil {
				typed = append(typed, armResult{typ: valueType(arm.typ.typ), span: arm.span})
			} else {
				records = append(records, arm) // 当てはめる先で決まる（レコードリテラルと同じ）
			}
		}
		returning = true
	}
	if !returning {
		return neverType()
	}
	if len(typed)+len(literals)+len(records) == 0 {
		if unknown {
			return unknownType()
		}
		return noValue()
	}
	if hasNoValue {
		a.errorf("TYPE_REQ8", m.Span, "match に値のある本体と値のない呼び出しが混ざっている")
		return unknownType()
	}
	if t, ok := a.matchIntoUnion(arms, ret, outArms); ok {
		return t
	}
	var t ir.Type
	fromTyped := len(typed) > 0
	switch {
	case fromTyped:
		for _, cand := range typed {
			all := true
			for _, other := range typed {
				if !a.assignType(other.typ.typ, cand.typ.typ) {
					all = false
					break
				}
			}
			if all {
				t = cand.typ.typ
				break
			}
		}
		if t == nil {
			// 絞り込みを捨てた型（配列は要素も）で再試行する（T on C.A と T on C.B は T にそろう）
			for _, cand := range typed {
				wide := dropNarrowing(cand.typ.typ)
				all := true
				for _, other := range typed {
					if !a.assignType(other.typ.typ, wide) {
						all = false
						break
					}
				}
				if all {
					t = wide
					break
				}
			}
		}
		if t == nil {
			a.errorf("TYPE_REQ8", m.Span, "match のアームの型がそろわない（ほかのすべてのアームの型が渡せる型がない）: %s", armTypeNames(typed))
			return unknownType()
		}
	case len(literals) > 0:
		t = literals[0].typ.typ
		for _, l := range literals[1:] {
			if !ir.TypeEqual(l.typ.typ, t) {
				a.errorf("TYPE_REQ8", m.Span, "match のアームのリテラルの種類がそろわない: %s", armTypeNames(literals))
				return unknownType()
			}
		}
	default:
		if ret != nil && ret.unresolved {
			return unknownType() // 受ける側に書いた型を、当てはめる先に使えない（returnContext.unresolved）。TYPE_REQ7 を重ねない
		}
		if ret == nil || ret.returns == nil || ir.IsNever(ret.returns) {
			a.errorf("TYPE_REQ7", m.Span, "match のアームのレコードリテラルの当てはめる先が決まらない（return の式に書くか、型の決まったアームを書く）")
			return unknownType()
		}
		t = stripOptional(ret.returns)
	}
	// 型の決まった本体から決めた絞り込み型にリテラルやレコードリテラルが渡せない場合は、絞り込みを捨てて再照合する
	// （配列なら要素の絞り込みも捨てる）。受ける側の型から決めた T は替えない
	untyped := append(append([]armResult{}, literals...), records...)
	if wide := dropNarrowing(t); fromTyped && !ir.TypeEqual(wide, t) {
		for _, arm := range untyped {
			if a.direct(arm.typ, t, true) != assignOK {
				t = wide
				break
			}
		}
	}
	for _, arm := range untyped {
		switch a.assign(arm.typ, t) {
		case assignOK:
		case failScalar:
			a.errorf("TYPE_REQ1", arm.span, "アームの値 %s を scalar %s の位置に渡せない（検証を通していない）", exprName(arm.typ), typeName(t))
		default:
			a.errorf("TYPE_REQ8", arm.span, "アームの値 %s は、match の型 %s に渡せない", exprName(arm.typ), typeName(t))
		}
	}
	// none のアームがあれば optional(T)。U? on C.K は絞り込みを捨てた U? にする（none 経路がケース K にあるとは言えない）
	if hasNone {
		if _, optional := uncase(t).(ir.OptionalType); optional {
			return valueType(uncase(t))
		}
		return valueType(ir.Optional(t))
	}
	return valueType(t)
}

func armTypeNames(arms []armResult) string {
	var names []string
	for _, arm := range arms {
		if n := exprName(arm.typ); !contains(names, n) {
			names = append(names, n)
		}
	}
	return strings.Join(names, " と ")
}
