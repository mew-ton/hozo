package sema

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// wiringJob は配線の本体を下ろす仕事。すべての宣言が下りてから（lowerWirings）行う。
type wiringJob struct {
	sym  *symbol
	decl *ast.OpDecl
	op   *ir.Op
	// exc は、例外の本体を下ろす仕事のとき、その例外（main/spec/check.hozo「例外の形と本体」）。op は、本体を下ろすための、
	// 引数を受け取り、形を返す op で、Program には入らない。本体に書けない文は WIRE_REQ17。
	exc *ir.Exception
	// deco と decoDecl は、デコレータの本体を下ろす仕事のとき（main/spec/grammar.hozo「デコレータの本体」）。そのとき decl と op は nil。
	deco     *ir.Decorator
	decoDecl *ast.DecoratorDecl
}

// binding は配線のスコープの名前: op の引数、val、for の変数。
type binding struct {
	name    string
	typ     exprType
	span    source.Span
	isParam bool
	used    bool
	target  Target

	// isLoopVar は for の変数か。
	isLoopVar bool
	// empty は、空で宣言した val か（値を入れる文か、集める文で、値が入る）。
	empty bool
	// declType は、宣言に書いた型。書いていなければ nil。書いた型が解決できなかったときも nil。
	declType ir.Type
	// typed は、宣言に型を書いたか（解決できなかった型でも true。型を書いた val に「型を書く」と言わないため: TYPE_REQ23）。
	typed bool
	// unassigned は、代入が、まだ済んでいないか（main/spec/check.hozo「値の入れ物」の「代入が済んでいるか」）。
	unassigned bool
	// filled は、値を入れる文か、集める文が、一つでもあったか（なければ WIRE_REQ12）。
	filled bool
	// collected は、集める文で値が入る val か。
	collected bool
	// firstFill は、型を書かない val に入る式（値を入れる文の式、集める文の式）のうち、型の分かった、最初の式の型と位置。後ろの式の型が、
	// これと等しくなければ TYPE_REQ16（main/spec/types.hozo「val の型」の 2）。
	firstFill *filledType
	// mixed は、firstFill と型の等しくない式が、入ったか（TYPE_REQ16 を出した）。val の型は、分からないものとして、先を読む。
	mixed bool
	// loops は、宣言した所を囲んでいる for の数。
	loops int
	// irSpan は、IR の val の文の span（後から、型を入れるための鍵）。
	irSpan ir.Span
	// caught は、catch が受けた例外の名前（catch (e) の e）か。値ではない: 書けるのは、match (e by 分類) の対象と throw e だけ（WIRE_REQ16）。
	caught bool
	// partial は、分かれ道（try と catch、match のアーム）の、一部の道だけが、値を入れた val か（抜けた後、読めず、入れられない。
	// main/spec/check.hozo「値の入れ物」の「代入が済んでいるか」）。
	partial bool
	// wrapped は、包んだ関数の引数か（main/spec/grammar.hozo「デコレータの本体」）。書けるのは、呼び出しとしてだけ（DEC_REQ15）。
	wrapped bool
	// unusable は、デコレータの本体で、まだ使えない引数（any <種類>、型が二つ以上、残りの引数）なら、その引数の型の言い方（DEC_REQ19）。
	unusable string
}

// filledType は、型を書かない val に入る式一つの、型と位置。
type filledType struct {
	typ  exprType
	span source.Span
}

func (b *binding) markUsed() { b.used = true }

// loopFrame は、今、中にいる for 一つ。completes は、この for を抜けたときに、集め終わる val。
type loopFrame struct {
	completes []*binding
}

// wiringScope は配線のスコープ（main/spec/resolve.hozo「スコープ」）。val は、宣言したブロックの、宣言より下で見える。
type wiringScope struct {
	op     string
	params map[string]*binding
	// frames は、ブロックごとの名前（外から内へ）。
	frames []map[string]*binding
	// order は、宣言した val のすべて（宣言の順。for の変数は入れない）。
	order []*binding
	// narrow は、今見ているアームの中で絞り込まれた型（main/spec/types.hozo「アームの中の対象の型」）。キーは narrowKey。
	// アームの本体を評価する間だけ持つ。
	narrow map[string]exprType
	// unassignedRead は、代入の済んでいない val を読んだときに呼ぶ（WIRE_REQ10）。
	unassignedRead func(b *binding, at source.Span)
	// caughtArms は、受けた例外の match の、残りのケースを含まないアームの中で、受けた例外の名前 → そこで、それでありうる例外
	// （main/spec/check.hozo「例外を受ける」）。アームの本体を評価する間だけ持つ。
	caughtArms map[string][]string
}

// lookup は、そこで見えている val、for の変数、引数。
func (w *wiringScope) lookup(name string) (*binding, bool) {
	for i := len(w.frames) - 1; i >= 0; i-- {
		if b, ok := w.frames[i][name]; ok {
			return b, true
		}
	}
	b, ok := w.params[name]
	return b, ok
}

// lowerWirings はすべての配線の本体を下ろす。
func (a *analyzer) lowerWirings() {
	for _, j := range a.wirings {
		a.lowerWiring(j)
		if j.exc != nil {
			j.exc.Body = j.op.Body
		}
	}
}

// wiring は一つの配線の下ろしの状態。
type wiring struct {
	job *wiringJob
	// sc は宣言の名前（呼び出す op、分類、例外）を解決するスコープ。
	sc *scope
	// vsc は値の位置（Atom の Path）のスコープ。今の名前空間の状態を名前で読める。
	vsc   *scope
	scope *wiringScope
	// loops は、今、中にいる for（外から内へ）。
	loops []*loopFrame
	// depth は、中のブロック（for のブロック、disjoint のアーム）の深さ。0 は、op の本体のいちばん外。
	depth int
	// arms は、今、中にいる disjoint（外から内へ）。アームごとに、代入の済んだ val を、数え直すため。
	arms []*disjointFrame
	// tries は、今、中にいる try の文（外から内へ）。
	tries []*tryFrame
	// armBlocks は、今、中にいる match のアームのブロック（外から内へ。main/spec/check.hozo「値を返すアーム」）。
	armBlocks []*armBlockFrame
	// sinks は、今、中にいる分かれ道（disjoint のアーム、try と catch のブロック、match のアーム）の、代入の済んだ val の入れ物
	// （外から内へ）。代入が済んだ val は、いちばん内側にだけ足し、分かれ道を抜けるときに、すべての道が入れた val を、外へ足す。
	sinks []*[]*binding
	// vals は、IR の val の文の span から、その束縛（後から、型を入れる）。
	vals map[ir.Span]*binding
}

// armBlockFrame は、今、中にいる match のアームのブロック一つ（main/spec/grammar.hozo「配線」の ArmBlock）。
type armBlockFrame struct {
	// depth は、ブロックの、直の文の深さ（wiring.depth）。
	depth int
	// value は、値を返す match のアームか（偽なら、文としての match か、catch (e by 分類) のアーム）。ret は、その match の、
	// 当てはめる先（main/spec/types.hozo「match の型」の 5.3）。
	value bool
	ret   *returnContext
	// never は、ブロックが「返らない」か（最後の文が throw か、「返らない」式の文）。
	never bool
	// returned は、最後の文が return か。typ と expr は、その式の型と IR。sawReturn は、最後でない所を含めて、return があったか。
	returned  bool
	sawReturn bool
	typ      exprType
	expr     ir.Expr
}

// pushSink は、分かれ道の、代入の済んだ val の入れ物を、いちばん内側に足す。
func (w *wiring) pushSink(sink *[]*binding) { w.sinks = append(w.sinks, sink) }

// popSink は、いちばん内側の入れ物を外す。
func (w *wiring) popSink() { w.sinks = w.sinks[:len(w.sinks)-1] }

// tryFrame は、今、中にいる try の文一つ（main/spec/check.hozo「例外を受ける」）。
type tryFrame struct {
	// inCatch は、catch のブロックを見ているか（偽なら、try のブロック）。
	inCatch bool
	// catchDepth は、catch のブロックの、直の文の深さ（wiring.depth）。
	catchDepth int
	// never は、catch のブロックが「返らない」か（最後の文が throw か、「返らない」式の文）。
	never bool
	// first は、try のブロックの、最初の文の呼び出し（呼び出しの文でなければ nil）。包んだ関数の呼び出し を書けるのは、ここだけ（DEC_REQ15）。
	first *ast.Call
	// assigned は、今のブロック（try か catch）で、代入が済んだ val。
	assigned []*binding
}

// disjointFrame は、今、中にいる disjoint 一つ。
type disjointFrame struct {
	// arm は、今のアームの番号。
	arm int
	// assigned は、このアームで、代入が済んだ val。
	assigned []*binding
	// by は、val ごとの、値を入れたアームの番号（別のアームが入れる val に、入れたら WIRE_REQ11、集めたら WIRE_REQ14）。
	by map[*binding]int
	// collectedBy は、val ごとの、集める文を書いたアームの番号の集まり（別のアームが集める val に、入れたら WIRE_REQ11）。
	// 別のアームが集める val に、集めるのは、よい（main/spec/check.hozo「繰り返し」の「集める」）。
	collectedBy map[*binding]map[int]bool
}

// lowerWiring は配線の本体（plugins/language/spec/ir-spec.hozo「配線」）。WIRE_REQ2 / WIRE_REQ3 / WIRE_REQ4 / WIRE_REQ8〜WIRE_REQ14 と式の型。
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

// lowerDecoratorBody は、デコレータの本体（main/spec/grammar.hozo「デコレータの本体」、main/spec/check.hozo「デコレータの本体」）。
// 配線と同じに下ろす。違うのは: 名前は、デコレータを宣言した名前空間で解決する。値の型の引数は、値として読める
// （any <種類> と、型が二つ以上の引数と、残りの引数は、まだ読めない。DEC_REQ19）。return は書けない（DEC_REQ17）。
// 包んだ関数の呼び出し は、文か、match のアームの本体にだけ書ける（DEC_REQ15）。どの道も、包んだ関数の呼び出し をちょうど一度呼ぶか、例外を投げる（DEC_REQ16）。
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
		// 包んだ関数の引数: 本体の中で、同じ名前の op を隠す。ほかの引数と同じ名前（DEC_REQ24）なら、本体の中では、こちらを指す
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
		// 包んだ関数の引数がなければ、DEC_REQ24 が、宣言で言っている
		a.checkDEC20(j, body.Statements)
	}
}

// proceedCount は、文の並びを通る道ごとの、包んだ関数の呼び出しの回数の集まり（0、1、2 以上は 2）。例外を投げて終わる道
// （throw のアーム、すべてのアームが返らない match）は、数えない。done は、その並びが、必ず、返らずに終わるか。
// try の文は、try のブロックの中の回数で数える（main/spec/check.hozo「デコレータの本体」）。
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
			// try の文は、try のブロックの中の回数で数える（包んだ関数の呼び出し は、try のブロックの最初の文で、catch のブロックには、ない: DEC_REQ15）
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
					// 投げて終わる道
				case ir.CallExpr:
					if body.Call.IsProceed() {
						next[1] = true
					} else {
						next[0] = true
					}
				case ir.BlockBody:
					// アームのブロック: 中の文を、同じに数える。「返らない」ブロックは、投げて終わる道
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

// checkDEC20 は DEC_REQ16（main/spec/check.hozo「デコレータ」）: デコレータの本体に、包んだ関数の呼び出し を、ちょうど一度呼ばずに終わる道がある。
// never を返す op の呼び出しで終わる道は、ここでは見分けない（投げて終わる道として数えるのは、throw のアームだけ）。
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

// lowerBlock は、ブロック一つの文の並び。名前の枠を一つ足し、抜けるときに WIRE_REQ12 を見る。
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
			a.errorf("WIRE_REQ12", b.span, "空で宣言した val %s に、値を入れる文も、集める文も、ない", b.name)
		}
		a.finishCollect(b)
	}
	return out
}

// fillVals は、IR の val の文に、解決した型と、collected を入れる（plugins/language/spec/ir-spec.hozo「配線」）。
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

// fillArmBlockVals は、文の式の match の、アームのブロックの中の val の文に、fillVals を当てる（値の式の中の match も）。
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

// checkWIRE3Last は WIRE_REQ3（main/spec/check.hozo「配線」）の「returns が null でないのに、本体の最後の文が return でない」。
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

// hasReturn は return の文があるか（最後以外にあれば lowerReturn が WIRE_REQ3 を出している）。
func hasReturn(stmts []ast.Stmt) bool {
	for _, s := range stmts {
		if _, ok := s.(*ast.ReturnStmt); ok {
			return true
		}
	}
	return false
}

// checkWIRE8 は WIRE_REQ8（main/spec/check.hozo「配線」。warning）: 代入の済んだ val が、どこからも読まれていない。
func (a *analyzer) checkWIRE8(ws *wiringScope) {
	for _, b := range ws.order {
		if !b.used && (!b.empty || b.filled) {
			a.warnf("WIRE_REQ8", b.span, "val %s は使われていない", b.name)
		}
	}
}

// lowerStmt は一つの文。last は、今のブロックの最後の文か。
func (a *analyzer) lowerStmt(w *wiring, s ast.Stmt, last bool) (ir.Statement, bool) {
	if w.job.exc != nil {
		// 例外の本体に書けるのは、val と return（main/spec/check.hozo「例外の形と本体」）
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
		// 値を返す呼び出しも、文として書ける。値は、捨てる（決定 LANG_ADR224）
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
		// 値を持つ match も、文として書ける。値は、捨てる（決定 LANG_ADR224）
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
		// catch のブロックの、最後の文（文法で閉じる）
		if s.Throw == nil {
			return nil, false
		}
		body, _ := a.lowerThrow(w, s.Throw, nil).(ir.ThrowBody)
		// 最後の文の throw（文法で閉じる）: 直に囲んでいるブロック（アームのブロックか、catch のブロック）が「返らない」
		if ab := w.directArmBlock(); ab != nil {
			ab.never = true
		} else if n := len(w.tries); n > 0 {
			w.tries[n-1].never = true
		}
		return ir.ThrowStmt{Throw: body, Span: a.irSpan(s.Span)}, true
	}
	return nil, false
}

// lowerTry は例外を受ける文 `try { … } catch (e) { … }`、`try { … } catch (e by 分類) { アーム … }`
// （main/spec/check.hozo「例外を受ける」）。代入の済んだ val は、同「値の入れ物」の表のとおりに数える:
// catch のブロックは、try の前の集まりから始め、抜けたとき、両方が入れた val（catch が「返らない」なら、try が入れた val）を足す。
// `catch (e by C) { アーム … }` は、`match (e by C) { アーム … }` の文一つにする（plugins/language/spec/ir-spec.hozo「配線」の Catch）。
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
	// 受けた例外の名前は、catch のブロックの中だけで見える: 名前だけの枠を、ブロックの枠の外に、一つ足す
	w.scope.frames = append(w.scope.frames, map[string]*binding{})
	e := &binding{name: s.Name.Name, typ: unknownType(), span: s.Name.Span, caught: true, used: true, target: Target{Kind: TargetBinding, Decl: w.job.sym.fqn, Name: s.Name.Name, Span: s.Name.Span}}
	a.declareVal(w, e, "catch が受けた例外の名前")
	out.Catch = ir.Catch{Name: s.Name.Name, Span: a.irSpan(s.CatchSpan)}
	switch {
	case s.By != nil:
		m := &ast.Match{Span: s.CatchSpan, Subject: &ast.NameAtom{Span: s.Name.Span, Name: ast.QualifiedName{Span: s.Name.Span, Segments: []ast.Ident{s.Name}}}, Classifier: *s.By, Arms: s.Arms, Dropped: s.Dropped}
		// アームの値は、match の文と同じに、捨てる（決定 LANG_ADR224。catch (e by C) は catch (e) { match (e by C) { … } } の短い書き方）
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

// caughtOf は、atom が、見えている、受けた例外の名前（catch (e) の e）なら、その束縛。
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

// evalCaughtMatch は、受けた例外の match（`match (e by C)`、`catch (e by C)`。main/spec/check.hozo「分類」の「例外の分類」）。
// MATCH_REQ7: C が、例外の分類でない。MATCH_REQ2 / MATCH_REQ8 は、ほかの match と同じ。漏れ（MATCH_REQ9）は、計算が確かめる。
// stmt は、match の文として書いたか（偽なら、catch (e by C) の短い書き方）。value は、値を返す match か。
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
	// アームの中で、受けた例外の値を読めるように、アームが受けるケースの例外を、スコープに置く（決定 LANG_ADR280）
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

// hasValue は式に値があるか（「値がない」「返らない」と、解決できなかった式を除く）。
func hasValue(t exprType) bool {
	return t.kind != etNoValue && t.kind != etNever && t.kind != etUnknown
}

// checkWIRE9 は WIRE_REQ9（main/spec/check.hozo「配線」）: 「返らない」式の文が、本体の最後以外にある（下の行が評価されない）。
// for のブロックと、disjoint のアームの中では、どこにあっても。
func (a *analyzer) checkWIRE9(w *wiring, t exprType, span source.Span, last bool) {
	if t.kind != etNever {
		return
	}
	if ab := w.directArmBlock(); ab != nil {
		// アームのブロックの、直の文: 最後の文なら、書ける（ブロックが「返らない」。main/spec/check.hozo「値を返すアーム」）
		if last {
			ab.never = true
		} else {
			a.errorf("WIRE_REQ9", span, "この文は決して返らないので、アームのブロックでは、最後にだけ書ける（下の行が評価されない）")
		}
		return
	}
	if n := len(w.tries); n > 0 && w.tries[n-1].inCatch && w.depth == w.tries[n-1].catchDepth {
		// catch のブロックの、直の文: 最後の文なら、書ける（ブロックが「返らない」。main/spec/check.hozo「例外を受ける」）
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

// declareVal は、val か、for の変数を、今のブロックに足す。見えている名前と同じなら WIRE_REQ4。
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
		a.errorf("WIRE_REQ4", b.span, "%s は既に%sの名前（見えている名前と同じ名前は、%sに使えない）", b.name, kind, what).Related = []diag.Related{related(prev.span, "最初の定義")}
		return false
	}
	// 見えている名前と、大文字・小文字と _ だけが違う（Rule.RES_REQ12）。相手は、いちばん先に書いたもの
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

// markAssigned は、val の代入が済んだことにする。分かれ道（disjoint のアーム、try と catch のブロック、match のアーム）の中なら、
// いちばん内側の分かれ道の、今の道の分として覚える（外の分かれ道へは、その分かれ道を抜けるときに足す）。
func (w *wiring) markAssigned(b *binding) {
	b.unassigned, b.partial = false, false
	if n := len(w.sinks); n > 0 {
		*w.sinks[n-1] = append(*w.sinks[n-1], b)
	}
}

// valueOf は、val に入れる式（値と一緒の宣言、値を入れる文）を評価する。b の型を書いていれば、そこへ渡せること（TYPE_REQ16）。
// 書いていなければ、式の型を、b の型にする（main/spec/types.hozo「val の型」）。none からは、型を導かない（TYPE_REQ23）。
// 分かれ道の別々の道が入れる式の型は、等しいこと（fillUntyped）。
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
		// 書いた型が解決できなかった val（RES_REQ1）には、TYPE_REQ7 を重ねない（下の、並びのリテラルも）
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
		// 書いた型が解決できなかった val（RES_REQ1）は、入れた式の型で、先を読む
		b.typ = t
	} else {
		a.fillUntyped(b, name, t, value.NodeSpan())
	}
	return expr, into, ok
}

// fillUntyped は、型を書かない val に入れる式の型 t を、val の型にする。分かれ道（match のアーム、try と catch）の別の道が、もう、
// 値を入れていれば（一つの道が入れるのは、一度だけ: WIRE_REQ11）、その式の型と等しいこと（main/spec/types.hozo「等しい」）。
// 等しくなければ TYPE_REQ16: val の型を、道ごとの式の型から、導かない（決定 LANG_ADR478）。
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

// collectUntyped は、型を書かない val に集める式の、要素としての型（リテラルの式は、対応する核の型。式ごとに決まり、書く順に
// よらない）を、その val に集める、型の分かった最初の式のものと比べる。等しくなければ TYPE_REQ16: val の型を、集める式の型から、
// 導かない（決定 LANG_ADR478）。val の型は、finishCollect が入れる。
func (a *analyzer) collectUntyped(b *binding, name string, t exprType, span source.Span) {
	if t.kind == etLiteral {
		t = valueType(t.typ)
	}
	if first, differs := b.fill(t, span); differs {
		a.errorf("TYPE_REQ16", span, "val %s に、型の違う式を集めている（%s と %s）。val の型は、集める式の型から導かない。val に型を書く（val %s: T[]）",
			name, typeName(settledType(first.typ)), typeName(settledType(t)), name).Related = []diag.Related{related(first.span, "先に集める式")}
	}
}

// fill は、型を書かない val に入る式の型 t を、覚える。型の分かった最初の式なら、それを firstFill にして、nil を返す。二つ目からは、
// 最初の式と、その型が t と等しくないか（main/spec/types.hozo「等しい」）を返す。型の分からない式（ほかの診断を出した式）は、
// 覚えず、比べない。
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

// sameExprType は、型の決まった二つの式の型が、等しいか（main/spec/types.hozo「等しい」）。リテラルの式の型は、そのリテラルの型。
func sameExprType(x, y exprType) bool {
	return ir.TypeEqual(settledType(x), settledType(y))
}

// settledType は、型の決まった式（値、リテラル）の型。リテラルの式は、リテラルの型（main/spec/types.hozo「リテラルの型」）。
func settledType(e exprType) ir.Type {
	if e.kind == etLiteral && e.lit != nil {
		return ir.LiteralType{Literal: e.lit}
	}
	return e.typ
}

// lowerVal は val の宣言一つ（main/spec/check.hozo「値の入れ物」）。WIRE_REQ4、WIRE_REQ2、TYPE_REQ7、TYPE_REQ16、TYPE_REQ23。
func (a *analyzer) lowerVal(w *wiring, s *ast.ValStmt) (ir.Statement, bool) {
	name := s.Name.Name
	b := &binding{name: name, typ: unknownType(), span: s.Name.Span, target: Target{Kind: TargetBinding, Decl: w.job.sym.fqn, Name: name, Span: s.Name.Span}}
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
	// 式を先に読む: 式の中から、宣言している名前は、見えない
	expr, into, ok := a.valueOf(w, b, name, s.Value)
	if a.declareVal(w, b, "val の宣言") {
		w.vals[span] = b
	}
	if !ok {
		return nil, false
	}
	return ir.ValStmt{Name: name, Expr: expr, Arm: into, Span: span}, true
}

// lowerAssign は値を入れる文 `x = 式;`（main/spec/check.hozo「値の入れ物」の「値を入れる文」）。WIRE_REQ11、WIRE_REQ2、TYPE_REQ16、TYPE_REQ23。
// 型を書かない val に、分かれ道の別々の道が入れる式の型が、等しくなければ TYPE_REQ16（fillUntyped）。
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

// lowerCollect は集める文 `xs collect 式;`（main/spec/check.hozo「繰り返し」の「集める」）。WIRE_REQ14、WIRE_REQ2、TYPE_REQ7、TYPE_REQ16、TYPE_REQ23。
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
		// 型を書いた val（書いた型が解決できないか、並びでない。RES_REQ1 か TYPE_REQ16 を出してある）には、TYPE_REQ7 を重ねない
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
	if !b.collected {
		b.collected, b.filled = true, true
		loop := w.loops[b.loops]
		loop.completes = append(loop.completes, b)
	}
	if !ok {
		return nil, false
	}
	return ir.CollectStmt{Name: name, Expr: expr, Arm: into, Span: a.irSpan(s.Span)}, true
}

// otherArm は、arms に、arm でないアームがあるか。
func otherArm(arms map[int]bool, arm int) bool {
	for x := range arms {
		if x != arm {
			return true
		}
	}
	return false
}

// finishCollect は、型を書かない、集める先の val の型を、集めた式の型から入れる（main/spec/types.hozo「val の型」の 2）: 集める式の型
// （どれも等しい: collectUntyped）の、並び。型の分かった式がないか、等しくない式があれば、型は、分からないまま（診断が出ている）。
func (a *analyzer) finishCollect(b *binding) {
	if !b.collected || b.typed || b.firstFill == nil || b.mixed {
		return
	}
	b.typ = valueType(ir.ArrayType{Of: b.firstFill.typ.typ})
}

// lowerDisjoint は `disjoint { アーム … }`（main/spec/check.hozo「disjoint」）。どのアームも、disjoint の前の、代入の済んだ集まりから始める。
// アームどうしの検査（DISJ_REQ1〜DISJ_REQ3）は、Signature が要るので、main/internal/check が行う。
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
		// 次のアームからは、このアームが入れた val は、済んでいない
		for _, b := range f.assigned {
			b.unassigned = true
		}
		all = append(all, f.assigned...)
	}
	w.depth--
	w.popSink()
	w.arms = w.arms[:len(w.arms)-1]
	// 抜けたら、どのアームが入れた val も、済んでいる（外の分かれ道の、今の道の分としても、覚える）
	for _, b := range all {
		w.markAssigned(b)
	}
	return out
}

// lowerFor は `[disjoint] for (val v of 並び) { … }`（main/spec/check.hozo「繰り返し」）。TYPE_REQ16（並びでない）、WIRE_REQ4（変数の名前）。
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
	// 変数は、ブロックの中だけで見える: 変数だけの枠を、ブロックの枠の外に、一つ足す
	w.scope.frames = append(w.scope.frames, map[string]*binding{})
	v := &binding{name: s.Var.Name, typ: elem, span: s.Var.Span, isLoopVar: true, used: true, target: Target{Kind: TargetBinding, Decl: w.job.sym.fqn, Name: s.Var.Name, Span: s.Var.Span}}
	a.declareVal(w, v, "for の変数")
	v.used = false
	var body []ir.Statement
	if s.Body != nil {
		body = a.lowerBlock(w, s.Body.Stmts)
	}
	w.scope.frames = w.scope.frames[:len(w.scope.frames)-1]
	w.depth--
	w.loops = w.loops[:len(w.loops)-1]
	// この for を抜けて、集め終わる val
	for _, b := range loop.completes {
		a.finishCollect(b)
		w.markAssigned(b)
	}
	if seq == nil {
		return nil, false
	}
	return ir.ForStmt{Var: s.Var.Name, VarType: elemType, Of: seq, Body: body, Disjoint: s.Disjoint, Span: a.irSpan(s.Span)}, true
}

// lowerReturn は `return 式;`。WIRE_REQ3（void の op に return、最後以外の行の return）、WIRE_REQ2（値がない）、TYPE_REQ3（returns に渡せない）。
// 「返らない」式は、どの型の return にも書ける（main/spec/types.hozo「式の型」）。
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

// returnContext は `return` の式であること。match のアームがレコードリテラルと none だけのとき、当てはめる先を
// op の returns から決めるために渡す（main/spec/types.hozo「match の型」の 5.3）。
type returnContext struct {
	returns ir.Type
	// unresolved は、受ける側の val に型を書いたが、その型を、当てはめる先に使えないか（returns は nil）: 型が解決できなかった
	// （RES_REQ1、RES_REQ3、RES_REQ4 を出してある）か、並びでない型の val に集めている（TYPE_REQ16 を出す）。当てはめる先が
	// 決まらないことの TYPE_REQ7 を、重ねない（要求 TYPE_REQ7）。
	unresolved bool
	// code は、受ける側の型に渡せないときの診断（return なら TYPE_REQ3、val なら TYPE_REQ16。main/spec/types.hozo「match の型」の 8）。
	code string
}

// evalExpr は式の型（main/spec/types.hozo「式の型」）と IR の式。ret は式が `return` の式なら nil でない。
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

// armContext は値を対象にした match のアームの本体の文脈。呼び出しに対象と同じ Atom をそのまま渡していて、
// アームの中の対象の型では渡せなければ、TYPE_REQ4 ではなく MATCH_REQ4 にする。
type armContext struct {
	// subject は対象の Atom の同一性（narrowKey）。対象が名前でなければ空。
	subject string
	cases   string
}

// callTarget は呼び出し先の、引数の並びと呼び名（main/spec/types.hozo「呼び出しの引数」の表の一行）。
type callTarget struct {
	// what は診断での呼び名（"op a.f"、"read a.r"、"効果 a.e"、"状態 a.s の post"、"例外 a.E"）。
	what   string
	params []ir.OpParam
}

// wrappedCall は、呼び出し c が、デコレータの本体の、包んだ関数の引数の呼び出しか（main/spec/grammar.hozo「デコレータの本体」）。
// そうなら、その名前を返し、引数への参照を残す。包んだ関数の引数を持たない、本体のあるデコレータ（DEC_REQ24 が、宣言で
// 言っている）では、なくした書き方 包んだ関数の呼び出し を、その名前の op が見えていなければ、包んだ関数の呼び出しとして読み進める。
func (a *analyzer) wrappedCall(w *wiring, c *ast.Call) (string, bool) {
	if w.job.deco == nil || len(c.Callee.Segments) != 1 {
		return "", false
	}
	head := c.Callee.Segments[0]
	if b, ok := w.scope.lookup(head.Name); ok && b.wrapped {
		a.refs = append(a.refs, Ref{Span: head.Span, Target: b.target})
		return head.Name, true
	}
	if w.job.decoDecl.Wrapped == nil && head.Name == "proceed" {
		if _, rerr := a.resolveName(c.Callee, &scope{ns: w.sc.ns}, acCallPos); rerr != nil {
			return head.Name, true
		}
	}
	return "", false
}

// evalCall は配線の呼び出し（main/spec/check.hozo「配線からの呼び出し」）。名前を解決し、行き着いたものの種類で、何を呼ぶかを
// 決める（main/spec/resolve.hozo「呼び出しの読み分け」）: op、read、効果（effect の宣言）、直に呼ぶ組み込みの効果（状態.操作）。
// 位置の引数を、呼び出し先の引数名に対応付け（plugins/language/spec/ir-spec.hozo「正規化」）、型を照合する（TYPE_REQ4、MATCH_REQ4）。
// 別の名前空間の、export のない op なら NS_REQ4、別の名前空間の read か効果なら NS_REQ5。Bound は nil のまま
// （main/spec/check.hozo「bind」が、op の呼び出しにだけ埋める）。
func (a *analyzer) evalCall(w *wiring, c *ast.Call, arm *armContext) (exprType, ir.Call, bool) {
	call := ir.Call{Span: a.irSpan(c.Span)}
	if w.job.exc != nil {
		a.errorf("WIRE_REQ17", c.Span, "例外 %s の本体に、呼び出しは書けない（本体は、引数から、形の値を作るだけ）", w.job.sym.fqn)
		return unknownType(), call, false
	}
	if name, ok := a.wrappedCall(w, c); ok {
		// 包んだ関数の引数の呼び出し: 包んだ op の中身（main/spec/grammar.hozo「デコレータの本体」）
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
			// 呼べない操作（STATE_REQ1 / STATE_REQ6）には、引数の誤りを重ねて報告しない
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

// bindArgs は位置で渡した値を、呼び出し先の引数名に対応付け、型を照合する（main/spec/types.hozo「呼び出しの引数」）。
// 渡した値の数が引数の数を超えれば TYPE_REQ4（位置は、超えた最初の値）。足りない必須の引数と、引数に渡したレコードリテラルの
// 必須のフィールド（BIND_REQ4）は main/internal/check が見る。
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

// directCall は直に呼ぶ組み込みの効果（main/spec/check.hozo「直に呼ぶ組み込みの効果」）。
type directCall struct {
	effect ir.DirectEffect
	target callTarget
	// valid は、その状態の形で直に呼べる操作か（STATE_REQ1 にも STATE_REQ6 にも当たらない）。
	valid bool
}

// directEffect は配線で直に呼んだ「状態.操作(…)」。状態は今の名前空間の基底の状態（別の名前空間のものなら RES_REQ5）。
// 操作がその状態の形になければ STATE_REQ1、list の put / delete なら STATE_REQ6（どの列かを引数から決める規則がない）。
// 引数は、値を取る操作なら状態の要素の型の値一つ（名前は ir.DirectEffectParam）、nullable の delete はなし。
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
		a.errorf("STATE_REQ6", opSpan, "list の状態 %s の %s は、直には呼べない（どの列かを、引数から決める規則がない。名前を付けた effect を宣言して呼ぶ: effect fn 名前(…): effects %s.%s;。main/spec/check.hozo「直に呼ぶ組み込みの効果」）", st.Name, r.op, lastSegment(st.Name), r.op)
		return out, true
	}
	if r.op != ir.OpDelete && st.Element != nil {
		out.target.params = []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
	}
	out.valid = true
	return out, true
}

// lastSegment は FQN の最後の要素。
func lastSegment(fqn string) string {
	if i := strings.LastIndex(fqn, "."); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

// checkNS5 は NS_REQ4（main/spec/check.hozo「名前空間」）: 別の名前空間の、export のない op を呼んだ。位置は呼び出しの op の名前
// （デコレータの引数ならその引数の値）。Related にその op の宣言。from は呼ぶ側の名前空間。
func (a *analyzer) checkNS5(op *symbol, from *namespace, span source.Span) {
	d, ok := op.node.(*ast.OpDecl)
	if !ok || d.Export || op.ns == from {
		return
	}
	a.errorf("NS_REQ4", span, "op %s は名前空間 %s の内部の op で、別の名前空間 %s からは呼べない（呼べるようにするには export を付ける）", op.fqn, nsName(op.ns), nsName(from)).
		Related = []diag.Related{related(op.nameSpan, "op %s の宣言", op.fqn)}
}

// checkNS6 は NS_REQ5（main/spec/check.hozo「名前空間」）: 配線が、別の名前空間の read か効果（effect の宣言）を呼んだ。
// read と効果を使えるのは、宣言した名前空間（状態の持ち主）の配線だけ。位置は呼び出しの名前。Related にその宣言。
func (a *analyzer) checkNS6(decl *symbol, from *namespace, span source.Span) {
	if decl.ns == from {
		return
	}
	a.errorf("NS_REQ5", span, "%s %s は名前空間 %s のもので、別の名前空間 %s の配線からは呼べない（read と効果を呼べるのは、宣言した名前空間の配線だけ。その名前空間の op を通す）", decl.kind, decl.fqn, nsName(decl.ns), nsName(from)).
		Related = []diag.Related{related(decl.nameSpan, "%s %s の宣言", decl.kind, decl.fqn)}
}

// evaluatedArg は評価した引数。
type evaluatedArg struct {
	typ  exprType
	atom ir.Atom
	span source.Span
	// key は名前の Atom の同一性（narrowKey）。名前でなければ空。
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

// checkArg は引数の型の照合（TYPE_REQ4 / TYPE_REQ1）。アームの中の対象は、絞り込まれた型で評価されている。
// 対象と同じ Atom をそのまま渡していて渡せなければ MATCH_REQ4。引数の型が union で、値がアームに入るなら、そのアームを返す
// （main/spec/types.hozo「union に入れる」）。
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

// evalAtom は Atom の型と IR。
func (a *analyzer) evalAtom(w *wiring, at ast.Atom) (exprType, ir.Atom) {
	t, atom, _ := a.evalAtomKey(w, at)
	return t, atom
}

// evalAtomKey は Atom の型と IR と、名前の Atom の同一性（narrowKey。名前でなければ空）。
// 名前は束縛・引数・今の名前空間の状態と、そのフィールド（main/spec/resolve.hozo「位置ごとに受け付ける種類」の
// 「配線の値の位置の Path」）。束縛と引数は Atom.name、状態は Atom.state になる。別の名前空間の状態は RES_REQ5。
// アームの中では、対象は絞り込まれた型になる（スコープが持つ）。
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
			// 状態そのもの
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

// evalRecord はレコードリテラル。`{ item }` は `{ item: item }` に展開する（plugins/language/spec/ir-spec.hozo「正規化」）。
// 型は当てはめる先が決まるまで未定（etRecord）。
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
		rv.fields[i].out = &atom.Fields[i] // 当てはめが、入ったアームを書く先（main/spec/types.hozo「union に入れる」）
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

// matchClass は match が使う分類: classify の宣言か、標準の分類（main/spec/check.hozo「標準の分類」）。
type matchClass struct {
	// name は IR の Match.classify: classify の FQN か、標準の分類なら "list" / "nullable"。
	name string
	// classify は classify の宣言。標準の分類なら nil。
	classify *ir.Classify
	// cases は分類のケースのすべて（宣言順。標準の分類は ir.StandardCases の順）。
	cases []string
}

// label は診断に出す分類の呼び名。後ろに「のケース」と続ける形。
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

// standardClass は標準の分類（list / nullable）。ケースは、形ごとに違う（ir.StandardCases）。
func standardClass(name string) *matchClass {
	return &matchClass{name: name, cases: ir.StandardCases(name)}
}

// evalMatch は match。形は三つ（main/spec/grammar.hozo「配線」の表。合わなければ MATCH_REQ7）: 値を対象にした、値の分類か
// op の分類での match。値を対象にした、標準の分類での match（by list / by nullable）。状態の分類での match
// （対象を書かない）。MATCH_REQ2 と MATCH_REQ8 はどの形にも、MATCH_REQ4 / MATCH_REQ6 は値を対象にした match に掛かる。
// アームの中の対象の型は main/spec/types.hozo「アームの中の対象の型」、アームの型の集め方は同「match の型」。
// ret は match が `return` の式なら nil でない。value は、値を返す match か（偽なら、文としての match）。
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

// evalArms は match のアームのすべて。代入の済んだ val は、main/spec/check.hozo「値の入れ物」の「代入が済んでいるか」の表のとおりに
// 数える: どのアームも、match の前の集まりから始め、抜けたとき、「返らない」アームを除く、すべてのアームが入れた val を足す。
// 一部のアームだけが入れた val は、抜けた後、読めず、入れられず、集められない。each は、アームごとに、評価の前に呼ぶもの（nil なら、呼ばない）で、
// 返す関数を、評価の後に呼ぶ。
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
		// 次のアームからは、このアームが入れた val は、済んでいない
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

// matchValue は値を対象にした match の対象。
type matchValue struct {
	// key は対象が名前の Atom ならその同一性（narrowKey）。リテラル、レコードリテラル、none なら空で、
	// 絞り込みは何にも掛からない。
	key string
	typ exprType
}

// matchSubject は `match ([x] by C)` の対象（C は classify。解決できていなければ nil）。MATCH_REQ7 の
// 「値の分類・op の分類なのに対象がない」「状態の分類なのに対象がある」と、値を対象にした match の MATCH_REQ6。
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

// standardSubject は `match (x by list)` / `by nullable` の対象: 型が list<T>（by list）か nullable<T>（by nullable）の値
// （main/spec/check.hozo「標準の分類」）。状態に限らない。MATCH_REQ7: 対象がない、対象の型が array / optional でない。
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

// resolveClassifier は `match (x by C)` / `match (by C)` の C: classify（値の分類、op の分類、状態の分類）。
// どの名前空間のものでもよく、別の名前空間のものは修飾して書く。状態の分類が別の名前空間のものなら RES_REQ5
// （読むのは状態で、状態を読めるのは持ち主の名前空間だけ。main/spec/check.hozo「置き場」）。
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

// checkMATCH6 は MATCH_REQ6（main/spec/check.hozo「classify / match」）: 値の分類か op の分類での match で、対象の型が分類の対象の型に渡せない。
func (a *analyzer) checkMATCH6(subject exprType, c *ir.Classify, m *ast.Match) {
	want := c.SubjectType()
	if want == nil || subject.kind == etUnknown {
		return
	}
	if a.assign(subject, want) != assignOK {
		a.errorf("MATCH_REQ6", m.Subject.NodeSpan(), "match の対象の型 %s は classify %s の対象の型 %s に渡せない", exprName(subject), c.Name, typeName(want))
	}
}

// checkArmCases は、match のアームが受けるケースを確かめる（main/spec/check.hozo「アームが受けるケース」）。戻り値は、else のアームが
// 受けるケース: 分類のケースのうち、どのアームも名前で並べなかったもの（宣言順）。else のアームがなければ nil。
//
// MATCH_REQ2: 名前で並べたケースが分類のケース（標準の分類なら ir.StandardCases）でない、または二度並んでいる（Data.extra）。
// else のアームがなく、どのアームも並べていないケースがある（Data.missing）。
// MATCH_REQ8: else のアームが受けるケースが一つもない。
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
	// else のアームがあれば、並べなかったケースは、そのアームが受ける。足りないケースはない
	var missing, rest []string
	switch {
	case elseArm != nil:
		rest = unnamed
	case !m.Dropped:
		// 読めなかったアームが受けるはずのケースは、分からないので、足りないケースは言わない（決定 LANG_ADR499）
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

// armResult は評価したアーム。
type armResult struct {
	typ  exprType
	span source.Span
}

// evalArm はアーム。本体は呼び出し一つ、値一つ、throw 一つ、ブロック一つのどれか（main/spec/grammar.hozo「配線」の ArmBody）。
// 本体は、アームの中の対象の型（narrowArm）のもとで評価する。外のアームの絞り込みの上に重ねる（main/spec/types.hozo
// 「ケースが分かっている値」）。rest は、else のアームが受けるケース（checkArmCases）。isValue と ret は、ブロックのアームの
// return の扱い（main/spec/check.hozo「値を返すアーム」）。
func (a *analyzer) evalArm(w *wiring, arm *ast.MatchArm, class *matchClass, value *matchValue, rest []string, isValue bool, ret *returnContext) (exprType, ir.MatchArm) {
	out := ir.MatchArm{Span: a.irSpan(arm.Span), Else: arm.Else}
	var cases []string
	label := ""
	if arm.Else {
		// else のアームの cases は、それが受けるケース（宣言順。plugins/language/spec/ir-spec.hozo「配線」）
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
		// アームの本体の none は body の none（atom にはしない。plugins/language/spec/ir-spec.hozo「正規化」）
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

// directArmBlock は、今の文を、直に囲んでいるのが、match のアームのブロックなら、その枠。そうでなければ nil。
func (w *wiring) directArmBlock() *armBlockFrame {
	if n := len(w.armBlocks); n > 0 && w.armBlocks[n-1].depth == w.depth {
		return w.armBlocks[n-1]
	}
	return nil
}

// lowerArmBlock は、アームのブロック（main/spec/grammar.hozo「配線」の ArmBlock）。文の並びを、ほかのブロックと同じに下ろす。
// 値を返す match のアームなら、最後の文の return の式が、アームの値（main/spec/check.hozo「値を返すアーム」）。最後の文が、
// return でも、throw の文でも、「返らない」式の文でもなければ WIRE_REQ3。型は main/spec/types.hozo「match の型」の 1。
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
		// `return <返らない式>;` で終わるブロックも、その式を value に持つ（決定 LANG_ADR76）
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
		// 最後でない return は、lowerArmReturn が WIRE_REQ3 を出している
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

// lowerArmReturn は、アームのブロックの、直の文の `return 式;`。文としての match のアームなら WIRE_REQ13、最後の文でなければ
// WIRE_REQ3、式が「値がない」なら WIRE_REQ2。式は、ブロックの値（ir.BlockBody の value）になり、文の並びには、入れない。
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

// lowerThrow はアームの本体の `throw E`、`throw E(値, …)`（main/spec/check.hozo「throw」）。E は例外一つ（どの名前空間の
// ものでも。例外のユニオンとデコレータの引数は RES_REQ4）。引数は、例外の宣言の引数に位置で対応付け、呼び出しと同じ規則で
// 確かめる（main/spec/types.hozo「呼び出しの引数」）。
func (a *analyzer) lowerThrow(w *wiring, t *ast.Throw, arm *armContext) ir.ArmBody {
	body := ir.ThrowBody{Span: a.irSpan(t.Span)}
	if w.job.exc != nil {
		a.errorf("WIRE_REQ17", t.Span, "例外 %s の本体に、throw は書けない（本体は、引数から、形の値を作るだけ）", w.job.sym.fqn)
		return body
	}
	if len(t.Exception.Segments) == 1 {
		// throw e: 見えている、受けた例外の名前が、例外の宣言より先（main/spec/resolve.hozo「位置ごとに受け付ける種類」）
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

// narrowArm は main/spec/types.hozo「アームの中の対象の型」: アーム（受けるケースの並び cases。else のアームなら isElse）の中での
// 対象の型。外と型が違う対象だけを、スコープに掛ける表（narrowKey → 型）と IR の Narrowing の列で返す。
// 値を対象にした match（value が nil でない）なら対象はその Atom、状態の分類での match なら分類の対象の状態のそれぞれ。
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
		// 状態の分類の else のアームで、受けるケースが二つ以上なら、外のまま。ちょうど一つなら、そのケースを名前で書いたアームと同じ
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
		// 2. すべてのケースがその状態の as を持ち、書いた型がすべて等しい。そうでなければ外のまま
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

// narrowValue は値を対象にした match の、アームの中での対象の型（外での型は x）。main/spec/types.hozo「アームの中の対象の型」の
// 規則 1（標準の分類）と 3（値の分類、op の分類: case(C, Ks, B)）。
func (a *analyzer) narrowValue(x ir.Type, isElse bool, cases []string, class *matchClass) ir.Type {
	if class.classify == nil {
		// 1. 標準の分類: by nullable の Some だけのアームで、optional(T) は T。それ以外は外のまま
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
	// 3. もとの型 B: else のアームで、受けるケースが二つ以上なら、絞り込みを捨てた x（3.1）。すべてのケースが as を持ち、
	// 書いた型がすべて等しければ、その型（ただし、x がその型に渡せるなら x。3.2）。それ以外は x（3.3）
	base := uncase(x)
	if !isElse || len(cases) == 1 {
		if n := a.writtenType(class.classify, cases, ""); n != nil && !a.assignType(base, n) {
			if _, narrowed := n.(ir.CaseType); narrowed {
				// 書いた型が、もう、絞り込んだ型（`Passed: Order as Order on Stage.Accepted;`）なら、その型のまま:
				// 二つの分類の絞り込みを、同時に持つ型は、ない
				return n
			}
			base = n
		}
	}
	return ir.Case(class.classify.Name, cases, base)
}

// writtenType は、cases のすべてのケースが対象（状態の分類なら state、それ以外は ""）の as を持ち、書いた型が
// すべて等しければその型。そうでなければ nil。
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

// dropNarrowing は、match の型をそろえるときに、絞り込みを捨てた型（main/spec/types.hozo「match の型」の 5.1 のやり直しと、6 の、
// 渡せない本体があれば替える先。決定 LANG_ADR478）:
// 絞り込んだ型 U on C.K は U（決定 LANG_ADR478）、並びは、要素に同じことをした並び（決定 LANG_ADR478）。ほかの型は、そのまま
// （省略可能な型の中の絞り込みは、捨てない）。
func dropNarrowing(t ir.Type) ir.Type {
	switch x := t.(type) {
	case ir.CaseType:
		return x.Of
	case ir.ArrayType:
		return ir.Array(dropNarrowing(x.Of))
	}
	return t
}

// caseSpan は classify のケース名の定義の位置。
func (a *analyzer) caseSpan(c *ir.Classify, name string) source.Span {
	if s := a.syms[c.Name]; s != nil {
		if span, ok := classifyCaseSpan(s, name); ok {
			return span
		}
	}
	return source.Span{}
}

// matchType は main/spec/types.hozo「match の型」。「返らない」アームを除き、残りに値のある本体がなければ「値がない」。
// 値のある本体と「値がない」が混ざれば TYPE_REQ8。そろえる型 T は、型の決まった本体があれば、ほかのすべてが渡せる型
// （なければ TYPE_REQ8）。リテラルだけなら、その種類の核の型。レコードリテラルと none だけなら、return の式に限って
// op の returns から決める（そうでなければ TYPE_REQ7）。リテラルとレコードリテラルの本体は T に渡せること（型の決まった本体から
// 決めた T が、絞り込んだ型で、渡せない本体があれば、絞り込みを捨てた型に替えてから: main/spec/types.hozo「match の型」の 6）。
// none の本体があれば optional(T)。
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
		return neverType() // 2. すべてのアームが返らない
	}
	if len(typed)+len(literals)+len(records) == 0 {
		if unknown {
			return unknownType()
		}
		return noValue() // 3. 「値がない」と none だけ
	}
	if hasNoValue {
		a.errorf("TYPE_REQ8", m.Span, "match に値のある本体と値のない呼び出しが混ざっている")
		return unknownType()
	}
	if t, ok := a.matchIntoUnion(arms, ret, outArms); ok {
		return t // 8. 受ける側の型が union の位置
	}
	// 5. そろえる型。fromTyped は、型の決まった本体から決めたか（5.1）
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
			// 絞り込みを捨てた型で、同じことをする（T on C.A と T on C.B のアームは T にそろう）。並びなら、要素の絞り込みも
			// 捨てる（決定 LANG_ADR478）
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
	// 6. リテラルとレコードリテラルの本体は T に渡せること。型の決まった本体から決めた T が、絞り込んだ型で、渡せない本体があれば、
	// 絞り込みを捨てた型に替えてから、確かめる（リテラルとレコードリテラルは、絞り込んだ型の位置に渡せない。決定 LANG_ADR478）。
	// T が、要素が絞り込んだ型の並びのときも、同じに、要素の絞り込みを捨てた並びに替える（型の決まらない並びのリテラルの本体
	// [none] を、渡せるように。並びのリテラルそのものの型は、変えない。決定 LANG_ADR478）。
	// op の returns か、書いた型から決めた T（5.3）は、替えない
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
	// 7. none の本体があれば optional(T)。T が、絞り込んだ省略可能な型（U? on C.K）なら、絞り込みを捨てた U?:
	// none のアームを通った値が、ケース K にあるとは言えない（決定 LANG_ADR478）
	if hasNone {
		if _, optional := uncase(t).(ir.OptionalType); optional {
			return valueType(uncase(t))
		}
		return valueType(ir.Optional(t))
	}
	return valueType(t)
}

// armTypeNames はアームの型の表示（重複を除く。診断用）。
func armTypeNames(arms []armResult) string {
	var names []string
	for _, arm := range arms {
		if n := exprName(arm.typ); !contains(names, n) {
			names = append(names, n)
		}
	}
	return strings.Join(names, " と ")
}
