package sema

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// siteKind はデコレータの付け先の種類（DEC_REQ1）。
type siteKind int

const (
	siteOp siteKind = iota
	siteField
	siteState
	siteException
	siteScalar
	siteModel
	siteUnion
	siteEffect
	siteRead
	siteClassify
	siteDecorator
	siteCase
	siteParam
	siteAmbient
	siteCall
)

func (k siteKind) String() string {
	return [...]string{"op", "field", "state", "exception", "scalar", "model", "union", "effect", "read", "classify", "decorator", "分類のケース", "引数", "ambient", "call"}[k]
}

// target は対応する Decorator.targets の値。付けられない種類なら ok が false。
func (k siteKind) target() (ir.DecoratorTarget, bool) {
	switch k {
	case siteOp:
		return ir.TargetOp, true
	case siteField:
		return ir.TargetField, true
	case siteState:
		return ir.TargetState, true
	case siteException:
		return ir.TargetException, true
	case siteScalar:
		return ir.TargetScalar, true
	case siteModel:
		return ir.TargetModel, true
	case siteUnion:
		return ir.TargetUnion, true
	case siteEffect:
		return ir.TargetEffect, true
	case siteRead:
		return ir.TargetRead, true
	case siteClassify:
		return ir.TargetClassify, true
	case siteDecorator:
		return ir.TargetDecorator, true
	case siteCase:
		return ir.TargetCase, true
	case siteParam:
		return ir.TargetParam, true
	case siteAmbient:
		return ir.TargetAmbient, true
	case siteCall:
		return ir.TargetCall, true
	}
	return nil, false
}

// appSite はデコレータの適用を下ろす場所。宣言の表がそろってから下ろす。
type appSite struct {
	decos []*ast.Decorator
	kind  siteKind
	sc    *scope
	out   *[]ir.Application
	// op は付け先が op のとき、デコレータが運ぶ reads / effects（Op.carried）を集める先。
	op     *opSite
	caseOf *ir.Classify
	// lowered は *out と同じ順の、書いた適用と指す宣言。
	lowered []loweredApp
}

// loweredApp は下ろした適用と指す宣言（名前付きなら汎用の側）。
type loweredApp struct {
	decl    *ast.Decorator
	generic *ir.Decorator
}

type opSite struct {
	sym  *symbol
	decl *ast.OpDecl
	op   *ir.Op
}

func (a *analyzer) addSite(decos []*ast.Decorator, kind siteKind, sc *scope, out *[]ir.Application) *appSite {
	if len(decos) == 0 {
		return nil
	}
	site := &appSite{decos: decos, kind: kind, sc: sc, out: out}
	a.sites = append(a.sites, site)
	return site
}

// lowerApplications はすべての適用を書かれた順に下ろし、op に付いた適用が運ぶ reads / effects を Op.carried に足す。
func (a *analyzer) lowerApplications() {
	for _, site := range a.sites {
		a.lowerSite(site)
	}
}

func (a *analyzer) lowerSite(site *appSite) {
	seen := map[string]source.Span{}
	for _, d := range site.decos {
		app, generic, ok := a.lowerApplication(d, site)
		if !ok {
			continue
		}
		a.checkDEC13(app, generic, d, seen)
		*site.out = append(*site.out, app)
		site.lowered = append(site.lowered, loweredApp{decl: d, generic: generic})
		if site.op != nil {
			a.carry(site.op, app, generic, d)
		}
	}
}

// carrier は reads / effects を運んだ適用の位置（THROWS_REQ1）。
type carrier struct {
	span source.Span
}

// carry はデコレータの reads / effects を適用の引数で展開して Op.carried に足す（Op.reads / Op.effects には足さない）。
// 運ばれた状態・効果が付いた op と別の名前空間のものなら READS_REQ1 / STATE_REQ2。
func (a *analyzer) carry(site *opSite, app ir.Application, dec *ir.Decorator, d *ast.Decorator) {
	if dec == nil || (len(dec.Reads) == 0 && len(dec.Effects) == 0) {
		return
	}
	op, name := site.op, site.sym.fqn
	carried := false
	for _, raw := range dec.Reads {
		for _, read := range carriedReads(raw, app.Args) {
			carried = true
			if containsRef(op.Carried.Reads, read) {
				continue
			}
			op.Carried.Reads = append(op.Carried.Reads, read)
			if rs := a.syms[ir.Text(read)]; rs != nil && rs.ns != site.sym.ns {
				a.errorf("READS_REQ1", d.Span, "op %s に、デコレータ %s が別の名前空間の%sを reads として運んでいる（デコレータの処理が読めるのは、付いた op の名前空間 %s の状態だけ。別の名前空間の状態は、その名前空間の op を通して読む）", name, dec.Name, readRefText(read), nsName(site.sym.ns))
			}
		}
	}
	for _, raw := range dec.Effects {
		for _, effect := range carriedEffects(raw, app.Args) {
			carried = true
			if containsRef(op.Carried.Effects, effect) {
				continue
			}
			op.Carried.Effects = append(op.Carried.Effects, effect)
			if owner := a.effectOwner(effect); owner != nil && owner != site.sym.ns {
				a.errorf("STATE_REQ2", d.Span, "op %s に、デコレータ %s が別の名前空間の効果 %s を運んでいる（%s は名前空間 %s の持ち主ではない）", name, dec.Name, effect, name, nsName(owner))
			}
		}
	}
	if carried {
		a.carriers[op] = append(a.carriers[op], carrier{span: d.Span})
	}
}

// carriedReads はデコレータの reads 要素を適用の引数 args で展開する。
func carriedReads(element ir.ReadRef, args []ir.Arg) []ir.ReadRef {
	switch x := element.(type) {
	case ir.NamedRead:
		return ir.NamedReads(carriedTargets(x.Read, args)...)
	case ir.DirectRead:
		return ir.StateReads(carriedTargets(x.State, args)...)
	}
	return nil
}

// carriedEffects はデコレータの effects 要素を適用の引数 args で展開する。
func carriedEffects(element ir.EffectRef, args []ir.Arg) []ir.EffectRef {
	if x, ok := element.(ir.NamedEffect); ok {
		return ir.NamedEffects(carriedTargets(x.Effect, args)...)
	}
	return []ir.EffectRef{element}
}

// carriedTargets は要素の FQN（`$param:名前` なら適用の引数の値）が指す宣言の FQN 列を返す。
func carriedTargets(element string, args []ir.Arg) []string {
	param, isParam := strings.CutPrefix(element, "$param:")
	if !isParam {
		return []string{element}
	}
	for _, arg := range args {
		if arg.Param == param {
			return argTargets(arg.Value)
		}
	}
	return nil
}

// argTargets は引数の値が指す宣言の FQN 列（`$param:`・リテラル・バリアントは除く）。
func argTargets(v ir.ArgValue) []string {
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
				out = append(out, t)
			}
		}
		return out
	case ir.ListValue:
		var out []string
		for _, item := range x.Items {
			out = append(out, argTargets(item)...)
		}
		return out
	}
	return nil
}

// checkDEC13 は DEC_REQ13（@repeatable のないデコレータの重複適用。名前付きは展開後の汎用デコレータで比べる）。
func (a *analyzer) checkDEC13(app ir.Application, dec *ir.Decorator, d *ast.Decorator, seen map[string]source.Span) {
	if dec != nil && dec.Repeatable {
		return
	}
	if first, dup := seen[app.Decorator]; dup {
		a.errorf("DEC_REQ13", d.Name.Span, "デコレータ %s が同じ宣言に二度付いている（何度も付けられるのは、宣言に @repeatable を持つデコレータだけ）", app.Decorator).Related = append([]diag.Related{}, related(first, "最初の適用"))
		return
	}
	seen[app.Decorator] = d.Name.Span
}

// lowerApplication は適用一つを下ろし、指す宣言（名前付きなら汎用の側）を返す。
func (a *analyzer) lowerApplication(d *ast.Decorator, site *appSite) (ir.Application, *ir.Decorator, bool) {
	r, ok := a.resolve(d.Name, site.sc, acDecorator)
	if !ok {
		return ir.Application{}, nil, false
	}
	sym := a.overloadFor(r.sym, site.kind, site.caseOf)
	dec, ok := a.lower(sym).(*ir.Decorator)
	if !ok {
		return ir.Application{}, nil, false
	}
	if len(r.sym.overloads) > 0 && !a.fits(dec, site.kind, site.caseOf) {
		// 付け先ごとに並べた宣言のどれにも合わない（DEC_REQ1）。引数の対応付け先が決まらないので適用を下ろさない
		a.errorf("DEC_REQ1", d.Name.Span, "デコレータ %s は %s に付けられない（同じ名前の宣言の for: %s）", dec.Name, site.kind, a.overloadTargets(r.sym))
		return ir.Application{}, nil, false
	}
	if d.FromDoc && !dec.Hint {
		a.errorf("DEC_REQ25", d.Name.Span, "説明のコメントの中に、タグとして書けるのは、@hint の付いたデコレータ（解釈されなくてよい、注記）だけ。%s は、宣言の前に @%s(…) と書く", dec.Name, d.Name.String())
		return ir.Application{}, nil, false
	}
	if d.FromDoc && !takesOneString(dec) {
		a.errorf("DEC_REQ25", d.Name.Span, "説明のコメントの中に、タグとして書けるのは、文章を一つ取るデコレータ（引数が string の一つ）だけ。%s は、宣言の前に @%s(…) と書く", dec.Name, d.Name.String())
		return ir.Application{}, nil, false
	}
	app := ir.Application{Decorator: dec.Name, Span: a.irSpan(d.Span)}
	generic := dec
	if dec.Alias != nil {
		generic, ok = a.aliasTarget(dec)
		if !ok {
			return ir.Application{}, nil, false
		}
		app.Decorator, app.Via = generic.Name, ir.Opt(dec.Name)
		app.Args = append([]ir.Arg{}, dec.Alias.Args...)
		if len(d.Args) > 0 {
			a.errorf("DEC_REQ11", d.Span, "名前付きデコレータ %s は引数を固定しているので、引数を渡せない", dec.Name)
		}
	} else {
		app.Args = a.lowerArgs(d.Args, dec, site.sc, d.Span, "DEC_REQ11")
	}
	a.checkDEC1(generic, site, d)
	return app, generic, true
}

// overloadFor は付け先ごとに並べた宣言から kind（分類のケースなら caseOf）に合うものを選ぶ。
func (a *analyzer) overloadFor(sym *symbol, kind siteKind, caseOf *ir.Classify) *symbol {
	for _, o := range sym.overloads {
		if dec, ok := a.lower(o).(*ir.Decorator); ok && a.fits(dec, kind, caseOf) {
			return o
		}
	}
	return sym
}

func (a *analyzer) decoratorFor(fqn string, kind siteKind) *ir.Decorator {
	sym := a.syms[fqn]
	if sym == nil {
		return nil
	}
	dec, _ := a.lower(a.overloadFor(sym, kind, nil)).(*ir.Decorator)
	return dec
}

func (a *analyzer) fits(dec *ir.Decorator, kind siteKind, caseOf *ir.Classify) bool {
	t, ok := kind.target()
	if !ok {
		return false
	}
	if kind == siteCase {
		for _, k := range dec.CaseTargets {
			if k.Matches(caseOf) {
				return true
			}
		}
		return false
	}
	for _, want := range dec.Targets {
		if want == t {
			return true
		}
	}
	return false
}

func (a *analyzer) overloadTargets(sym *symbol) string {
	var parts []string
	for _, o := range sym.overloads {
		if dec, ok := a.lower(o).(*ir.Decorator); ok {
			parts = append(parts, targetsString(dec))
		}
	}
	return strings.Join(parts, " / ")
}

// takesOneString は文字列一つだけを取る非別名デコレータか。
func takesOneString(dec *ir.Decorator) bool {
	if dec.Alias != nil || len(dec.Params) != 1 || dec.Params[0].Rest {
		return false
	}
	pt, ok := dec.Params[0].Type.(ir.TypeParam)
	if !ok || len(pt.Types) != 1 {
		return false
	}
	core, ok := pt.Types[0].(ir.CoreType)
	return ok && core.Name == ir.CoreString
}

// aliasTarget は名前付きデコレータの汎用デコレータ（別名の別名なら DEC_REQ12 として false）。
func (a *analyzer) aliasTarget(dec *ir.Decorator) (*ir.Decorator, bool) {
	s := a.syms[dec.Alias.Target]
	if s == nil {
		return nil, false
	}
	g, ok := a.lower(s).(*ir.Decorator)
	if !ok || g.Alias != nil {
		return nil, false
	}
	return g, true
}

// checkDEC1 は DEC_REQ1（付け先の種類や分類のケースが targets にない）。
func (a *analyzer) checkDEC1(dec *ir.Decorator, site *appSite, d *ast.Decorator) {
	kind := site.kind
	t, ok := kind.target()
	if ok && kind == siteCase {
		for _, k := range dec.CaseTargets {
			if k.Matches(site.caseOf) {
				return
			}
		}
	} else if ok {
		for _, want := range dec.Targets {
			if want == t {
				return
			}
		}
	}
	a.errorf("DEC_REQ1", d.Name.Span, "デコレータ %s は %s に付けられない（for: %s）", dec.Name, kind, targetsString(dec))
}

func caseKindString(k ir.CaseKind) string {
	switch {
	case k.Classify != nil:
		return "case of " + ir.Val(k.Classify)
	case k.Subject != nil:
		return "case of " + typeName(k.Subject)
	}
	return "case of any"
}

func targetsString(dec *ir.Decorator) string {
	names := make([]string, 0, len(dec.Targets))
	cases := 0
	for _, t := range dec.Targets {
		if t != ir.TargetCase || cases >= len(dec.CaseTargets) {
			names = append(names, ir.Text(t))
			continue
		}
		k := dec.CaseTargets[cases]
		cases++
		names = append(names, caseKindString(k))
	}
	return strings.Join(names, ", ")
}

// lowerArgs は適用の引数を Param に対応付ける（違反は適用なら DEC_REQ11、別名なら DEC_REQ12）。
// 残りの引数（Param.rest）は常に一つの list Arg にまとめ、最初の値の位置（0 個なら末尾）に置く。
func (a *analyzer) lowerArgs(args []*ast.Arg, dec *ir.Decorator, sc *scope, span source.Span, code string) []ir.Arg {
	var out []ir.Arg
	given := map[string]bool{}
	rest, hasRest := restParam(dec)
	restAt := -1
	var restItems []ir.ArgValue
	for i, arg := range args {
		if arg == nil || arg.Value == nil {
			continue
		}
		p, ok := a.paramFor(arg, i, dec, code)
		if !ok {
			continue
		}
		if p.Rest {
			if restAt < 0 {
				restAt = len(out)
				out = append(out, ir.Arg{Param: p.Name})
			}
			// 値一つの型で受ける（残りの引数そのものではない）
			if v, ok := a.lowerArgValue(arg.Value, ir.Param{Name: p.Name, Type: p.Type}, sc); ok {
				restItems = append(restItems, v)
			}
			continue
		}
		if given[p.Name] {
			a.errorf(code, arg.Span, "デコレータ %s の引数 %s に二度渡している", dec.Name, p.Name)
			continue
		}
		given[p.Name] = true
		if v, ok := a.lowerArgValue(arg.Value, p, sc); ok {
			out = append(out, ir.Arg{Param: p.Name, Value: v})
		}
	}
	for _, p := range dec.Params {
		if !p.Optional && !p.Rest && !given[p.Name] {
			a.errorf(code, span, "デコレータ %s の必須の引数 %s が渡されていない", dec.Name, p.Name)
		}
	}
	if hasRest {
		if restAt < 0 {
			restAt = len(out)
			out = append(out, ir.Arg{Param: rest.Name})
		}
		out[restAt].Value = ir.ListValue{Items: restItems}
	}
	return out
}

func restParam(dec *ir.Decorator) (ir.Param, bool) {
	if n := len(dec.Params); n > 0 && dec.Params[n-1].Rest {
		return dec.Params[n-1], true
	}
	return ir.Param{}, false
}

// paramFor は位置か名前で Param を引く。残りの引数には名前では渡せない（DEC_REQ11）。
func (a *analyzer) paramFor(arg *ast.Arg, index int, dec *ir.Decorator, code string) (ir.Param, bool) {
	rest, hasRest := restParam(dec)
	fixed := dec.Params
	if hasRest {
		fixed = fixed[:len(fixed)-1]
	}
	if arg.Name != nil {
		for _, p := range fixed {
			if p.Name == arg.Name.Name {
				return p, true
			}
		}
		if hasRest && rest.Name == arg.Name.Name {
			a.errorf(code, arg.Name.Span, "デコレータ %s の残りの引数 %s には、名前では渡せない（ほかの引数の後ろに、位置で並べる）", dec.Name, rest.Name)
			return ir.Param{}, false
		}
		a.errorf(code, arg.Name.Span, "デコレータ %s に引数 %s はない", dec.Name, arg.Name.Name)
		return ir.Param{}, false
	}
	if index < len(fixed) {
		return fixed[index], true
	}
	if hasRest {
		return rest, true
	}
	a.errorf(code, arg.Span, "デコレータ %s の引数は %d 個で、位置で渡した引数が多い", dec.Name, len(dec.Params))
	return ir.Param{}, false
}

func (a *analyzer) lowerArgValue(v *ast.ArgValue, p ir.Param, sc *scope) (ir.ArgValue, bool) {
	switch pt := p.Type.(type) {
	case ir.AnyParam:
		if v.IsList {
			a.errorf("TYPE_REQ4", v.Span, "引数 %s（any %s）にリストは渡せない", p.Name, pt.Of)
			return nil, false
		}
		return a.lowerAnyArg(v, p, pt, &scope{ns: sc.ns, decoParams: sc.decoParams})
	case ir.TypeParam:
		if u := a.unionParam(pt); u != nil {
			return a.lowerUnionArg(v, p, u, &scope{ns: sc.ns})
		}
		return a.lowerTypeArg(v, p, pt, sc)
	}
	return nil, false
}

// unionParam は Param.type が set のユニオンへの ref（例: `error: ApiError`）ならそのユニオン。
func (a *analyzer) unionParam(pt ir.TypeParam) *ir.Union {
	if len(pt.Types) != 1 {
		return nil
	}
	r, ok := pt.Types[0].(ir.RefType)
	if !ok {
		return nil
	}
	s := a.syms[r.Target]
	if s == nil || s.kind != kindUnion || s.unionVariant != ir.UnionSet {
		return nil
	}
	u, _ := a.lower(s).(*ir.Union)
	return u
}

// lowerAnyArg は `any ...` の引数を下ろす（exception / effect は `|` と union の展開で refs）。
func (a *analyzer) lowerAnyArg(v *ast.ArgValue, p ir.Param, pt ir.AnyParam, sc *scope) (ir.ArgValue, bool) {
	if len(v.Terms) > 1 && pt.Of != ir.AnyException && pt.Of != ir.AnyEffect {
		a.errorf("TYPE_REQ4", v.Span, "引数 %s（any %s）に `|` の集合は渡せない（集合になるのは例外と効果だけ）", p.Name, pt.Of)
		return nil, false
	}
	var targets []string
	sawUnion := false
	for _, term := range v.Terms {
		if term.Literal != nil {
			a.errorf("TYPE_REQ4", term.Span, "引数 %s（any %s）にリテラルは渡せない", p.Name, pt.Of)
			return nil, false
		}
		if term.Name == nil {
			continue
		}
		r, ok := a.resolve(*term.Name, sc, anyAccept(pt.Of))
		if !ok {
			return nil, false
		}
		if pt.Of == ir.AnyVariant {
			return ir.VariantValue{Union: r.sym.fqn, Arm: r.name}, true
		}
		if pt.Of == ir.AnyClassifyCase {
			if pt.Case != nil {
				if c, _ := a.lower(r.sym).(*ir.Classify); c != nil && !pt.Case.Matches(c) {
					a.errorf("DEC_REQ7", term.Span, "引数 %s は、%s を受け取るが、%s.%s は、それに当たらない分類のケース", p.Name, caseKindString(*pt.Case), r.sym.fqn, r.name)
				}
			}
			return ir.CaseValue{Classify: r.sym.fqn, Case: r.name}, true
		}
		if r.kind == rDecl && r.sym.kind == kindUnion {
			sawUnion = true
			targets = append(targets, a.expandSet(r, kindOf(pt.Of), term.Span)...)
			continue
		}
		if pt.Of == ir.AnyOp {
			// デコレータの引数に渡した op も呼び出しとして NS_REQ4 を検査する（呼ぶ側は適用側、別名なら別名宣言の名前空間）
			a.checkNS5(r.sym, sc.ns, term.Span)
		}
		targets = append(targets, r.sym.fqn)
	}
	if len(targets) == 0 {
		return nil, false
	}
	if pt.On != nil {
		a.checkEffectOn(targets, pt, p, v.Span)
	}
	if len(v.Terms) == 1 && !sawUnion {
		return ir.RefValue{Target: targets[0]}, true
	}
	return ir.RefsValue{Targets: targets}, true
}

func anyAccept(of ir.AnyOf) accept {
	switch of {
	case ir.AnyException:
		return acException | acUnionSet
	case ir.AnyEffect:
		return acEffect | acUnionSet
	case ir.AnyState:
		return acState
	case ir.AnyOp:
		return acOp
	case ir.AnyModel:
		return acModel
	case ir.AnyVariant:
		return acVariant
	case ir.AnyClassifyCase:
		return acCase
	}
	return 0
}

func kindOf(of ir.AnyOf) declKind {
	if of == ir.AnyEffect {
		return kindEffect
	}
	return kindException
}

// checkEffectOn は DEC_REQ7（`any effect on s.op` は組み込みの効果だけを受け付け、操作が宣言から決まらない遷移の効果は拒否する）。
func (a *analyzer) checkEffectOn(targets []string, pt ir.AnyParam, p ir.Param, span source.Span) {
	for _, t := range targets {
		s := a.syms[t]
		if s == nil {
			continue
		}
		e, ok := a.lower(s).(*ir.Effect)
		if !ok {
			continue
		}
		switch target := e.Target.(type) {
		case ir.BuiltinTarget:
			if target.State != pt.On.State || target.Operation != pt.On.Operation {
				a.errorf("DEC_REQ7", span, "引数 %s は %s.%s への効果だけを受け付けるが、%s は %s.%s への効果", p.Name, pt.On.State, pt.On.Operation, t, target.State, target.Operation)
			}
		case ir.TransitionTarget:
			a.errorf("DEC_REQ7", span, "引数 %s は %s.%s への効果だけを受け付けるが、%s は %s の遷移", p.Name, pt.On.State, pt.On.Operation, t, target.Of)
		}
	}
}

// lowerUnionArg は set のユニオン型の引数（DEC_REQ7）。
func (a *analyzer) lowerUnionArg(v *ast.ArgValue, p ir.Param, u *ir.Union, sc *scope) (ir.ArgValue, bool) {
	if v.IsList {
		a.errorf("TYPE_REQ4", v.Span, "引数 %s（%s）にリストは渡せない", p.Name, u.Name)
		return nil, false
	}
	var targets []string
	for _, term := range v.Terms {
		if term.Name == nil {
			a.errorf("TYPE_REQ4", term.Span, "引数 %s（%s）にリテラルは渡せない", p.Name, u.Name)
			return nil, false
		}
		r, ok := a.resolve(*term.Name, sc, acException|acEffect|acUnionSet)
		if !ok {
			return nil, false
		}
		for _, m := range a.expandMember(r.sym, r, term.Span) {
			if !unionHas(u, m.fqn) {
				a.errorf("DEC_REQ7", term.Span, "%s は union %s のメンバーではない（引数 %s）", m.fqn, u.Name, p.Name)
				continue
			}
			targets = append(targets, m.fqn)
		}
	}
	if len(targets) == 0 {
		return nil, false
	}
	if len(targets) == 1 {
		return ir.RefValue{Target: targets[0]}, true
	}
	return ir.RefsValue{Targets: targets}, true
}

func unionHas(u *ir.Union, fqn string) bool {
	for _, m := range u.Members {
		if m.Target == fqn {
			return true
		}
	}
	return false
}

// lowerTypeArg は型で受ける引数（リテラル・`[ ]`・op の引数名 `$param:名前`）。
func (a *analyzer) lowerTypeArg(v *ast.ArgValue, p ir.Param, pt ir.TypeParam, sc *scope) (ir.ArgValue, bool) {
	if v.IsList {
		return a.lowerListArg(v, p, pt, sc)
	}
	if len(v.Terms) != 1 {
		a.errorf("TYPE_REQ4", v.Span, "引数 %s は型 %s で受けるので、`|` の集合は渡せない", p.Name, typesString(pt.Types))
		return nil, false
	}
	term := v.Terms[0]
	if term.Literal != nil {
		return a.lowerLiteralArg(term.Literal, p, pt)
	}
	if term.Name == nil {
		return nil, false
	}
	r, ok := a.resolve(*term.Name, sc, acOpParam)
	if !ok {
		return nil, false
	}
	info := sc.opParams.params[r.name]
	if info.typ != nil {
		switch a.anyAssignable(valueType(info.typ), pt.Types, term.Span) {
		case assignOK:
		case failAmbiguous:
			return nil, false // TYPE_REQ19 を、報告済み
		default:
			a.errorf("TYPE_REQ4", term.Span, "op の引数 %s の型 %s は、デコレータの引数 %s の型 %s に渡せない", r.name, typeName(info.typ), p.Name, typesString(pt.Types))
			return nil, false
		}
	}
	return ir.RefValue{Target: "$param:" + r.name}, true
}

func (a *analyzer) lowerListArg(v *ast.ArgValue, p ir.Param, pt ir.TypeParam, sc *scope) (ir.ArgValue, bool) {
	var elems []ir.Type
	for _, t := range pt.Types {
		if arr, ok := t.(ir.ArrayType); ok {
			elems = append(elems, arr.Of)
		}
	}
	if len(elems) == 0 {
		a.errorf("TYPE_REQ4", v.Span, "引数 %s の型 %s は array ではないので、リストは渡せない", p.Name, typesString(pt.Types))
		return nil, false
	}
	elemParam := ir.Param{Name: p.Name, Type: ir.TypeParam{Types: elems}}
	list := ir.ListValue{}
	for _, item := range v.List {
		if iv, ok := a.lowerArgValue(item, elemParam, sc); ok {
			list.Items = append(list.Items, iv)
		}
	}
	return list, true
}

func (a *analyzer) lowerLiteralArg(l *ast.Literal, p ir.Param, pt ir.TypeParam) (ir.ArgValue, bool) {
	if len(pt.Types) == 0 {
		return nil, false // 引数の型が解決できていない（報告済み）
	}
	value := a.lowerLiteral(l)
	lit := literalType(l.Kind, value)
	fail := failType
	for _, t := range pt.Types {
		f, _ := a.assignInto(lit, t, l.Span, false)
		if f == assignOK {
			return ir.LiteralValue{Literal: value}, true
		}
		if f == failAmbiguous {
			return nil, false // TYPE_REQ19 を、報告済み
		}
		if f == failScalar {
			fail = failScalar
		}
	}
	a.errorf(string(fail), l.Span, "%s", failMessage(fail, "引数 "+p.Name, lit, pt.Types[0]))
	return nil, false
}

// anyAssignable は s が types のどれかに渡せるか。union のアームが決まらなければ TYPE_REQ19 を出して failAmbiguous を返す。
func (a *analyzer) anyAssignable(s exprType, types []ir.Type, span source.Span) assignFailure {
	for _, t := range types {
		if f, _ := a.assignInto(s, t, span, false); f == assignOK || f == failAmbiguous {
			return f
		}
	}
	return failType
}

func typesString(ts []ir.Type) string {
	names := make([]string, len(ts))
	for i, t := range ts {
		names[i] = typeName(t)
	}
	return join(names)
}

// lowerDecoratorDecl は decorator の宣言（名前付きなら Alias のみ）。
func (a *analyzer) lowerDecoratorDecl(s *symbol, d *ast.DecoratorDecl, sc *scope) building {
	dec := &ir.Decorator{Exported: d.Export, Entry: d.Entry, Hint: d.Hint, Repeatable: d.Repeatable, Fakeable: d.Fakeable, Fn: d.Fn}
	if d.Alias != nil {
		b := a.base(s, d.Doc, d.Span, docContext{})
		dec.Name, dec.Description, dec.Decorators, dec.Span = b.Name, b.Description, b.Decorators, b.Span
		a.addSite(d.Decorators, siteDecorator, sc, &dec.Decorators)
		dec.Alias = a.lowerAlias(s, d.Alias, sc)
		return dec
	}
	params := &decoParamScope{decl: s.fqn, params: map[string]*ast.Param{}, types: map[string]ir.ParamType{}}
	for _, p := range d.Params {
		if p == nil || p.Type == nil {
			continue
		}
		param := a.lowerParam(p, sc)
		params.params[p.Name.Name] = p
		params.types[p.Name.Name] = param.Type
		dec.Params = append(dec.Params, param)
	}
	b := a.base(s, d.Doc, d.Span, docContext{params: setOf(params.params), hasParams: true})
	dec.Name, dec.Description, dec.Decorators, dec.Span = b.Name, b.Description, b.Decorators, b.Span
	a.addSite(d.Decorators, siteDecorator, sc, &dec.Decorators)
	dec.Targets = lowerTargets(d.For)
	if d.Fn {
		dec.Targets = []ir.DecoratorTarget{ir.TargetOp}
	}
	for _, t := range d.For {
		if t != nil && t.Case != nil {
			dec.CaseTargets = append(dec.CaseTargets, a.lowerCaseKind(t.Case, sc))
		}
	}
	csc := &scope{ns: s.ns, decoParams: params}
	for _, c := range d.Clauses {
		switch c := c.(type) {
		case *ast.ThrowsClause:
			if c.Outer {
				dec.OuterThrows = append(dec.OuterThrows, a.lowerThrows(c, csc))
			} else {
				dec.Throws = append(dec.Throws, a.lowerThrows(c, csc))
			}
		case *ast.CatchesClause:
			dec.Catches = append(dec.Catches, a.lowerCatches(c, csc))
		case *ast.ReadsClause:
			dec.Reads = append(dec.Reads, a.lowerDecoReads(c, csc)...)
		case *ast.EffectsClause:
			dec.Effects = append(dec.Effects, a.lowerDecoEffects(c, csc)...)
		}
	}
	a.checkREL1(s.fqn, dec.Throws, d.Span)
	a.checkREL1(s.fqn, dec.OuterThrows, d.Span)
	a.lowerImplicitCalls(s, d, dec, sc)
	if d.Hint {
		var why []string
		if len(d.Clauses) > 0 {
			why = append(why, "振る舞いを言う節（throws、outer throws、catches、reads、effects、implicit calls）を持つ")
		}
		if d.Body != nil {
			why = append(why, "本体を持つ")
		}
		if d.Entry {
			why = append(why, "@entry を持つ（入口は、解釈されることを期待する）")
		}
		if len(why) > 0 {
			a.errorf("DEC_REQ22", d.HintSpan, "デコレータ %s に @hint は付けられない: %s。@hint は、解釈されなくても、よいデコレータの印", s.fqn, strings.Join(why, "。"))
		}
	}
	switch wp := d.Wrapped; {
	case d.Body != nil && wp == nil:
		a.errorf("DEC_REQ24", d.Name.Span, "本体のあるデコレータ %s は、包んだ関数を、最初の引数で受け取る（decorator fn %s(next: fn) { next(); … }。名前は、自由）", s.fqn, d.Name.Name)
	case d.Body == nil && wp != nil:
		a.errorf("DEC_REQ24", wp.Span, "本体のないデコレータ %s は、包んだ関数の引数 %s: fn を持てない（プラグインが解釈するので、呼ぶ所がない）。本体を書くか、この引数を外す", s.fqn, wp.Name.Name)
	case wp != nil && params.params[wp.Name.Name] != nil:
		a.errorf("DEC_REQ24", wp.Name.Span, "包んだ関数の引数 %s は、デコレータ %s の、ほかの引数と同じ名前", wp.Name.Name, s.fqn)
	}
	if d.Body != nil {
		for _, c := range d.Clauses {
			if cc, ok := c.(*ast.CatchesClause); ok {
				a.errorf("DEC_REQ18", cc.Span, "本体のあるデコレータ %s に、catches の節は書けない（例外を受ける処理は、本体に書けない。例外を受けるデコレータは、本体を持たない形で宣言する）", s.fqn)
			}
		}
		a.wirings = append(a.wirings, &wiringJob{sym: s, deco: dec, decoDecl: d})
	}
	return dec
}

func setOf(m map[string]*ast.Param) map[string]bool {
	out := map[string]bool{}
	for k := range m {
		out[k] = true
	}
	return out
}

// lowerDecoReads はデコレータの reads の一節（read・state・any state の引数 `$param:名前`。どれでもなければ RES_REQ4）。
func (a *analyzer) lowerDecoReads(c *ast.ReadsClause, sc *scope) []ir.ReadRef {
	var out []ir.ReadRef
	for _, n := range c.Reads {
		r, ok := a.resolve(n, sc, acReadsPos|acDecoParam)
		if !ok {
			continue
		}
		if r.kind != rDecoParam {
			out = append(out, readRef(r.sym))
			continue
		}
		if a.checkAnyParam(sc, r.name, ir.AnyState, n.Span) {
			out = append(out, ir.DirectRead{State: "$param:" + r.name})
		}
	}
	return out
}

// lowerDecoEffects はデコレータの effects の一節（effect・効果の union・状態.操作・any effect の引数 `$param:名前`）。
func (a *analyzer) lowerDecoEffects(c *ast.EffectsClause, sc *scope) []ir.EffectRef {
	var out []ir.EffectRef
	for _, n := range c.Effects {
		r, ok := a.resolve(n, sc, acEffectsPos|acDecoParam)
		if !ok {
			continue
		}
		if r.kind == rDecoParam {
			if a.checkAnyParam(sc, r.name, ir.AnyEffect, n.Span) {
				out = append(out, ir.NamedEffect{Effect: "$param:" + r.name})
			}
			continue
		}
		out = append(out, a.effectRefs(r, n)...)
	}
	return out
}

// lowerParam は Param（`T?` や `any state?` は Optional、`...` は Rest）。
func (a *analyzer) lowerParam(p *ast.Param, sc *scope) ir.Param {
	param := ir.Param{Name: p.Name.Name, Rest: p.Rest}
	if p.Type.Any != nil {
		param.Type = a.lowerAnyType(p.Type.Any, sc)
		param.Optional = p.Type.Optional && !p.Rest
		return param
	}
	tp := ir.TypeParam{}
	for _, t := range p.Type.Types {
		if o, ok := t.(*ast.OptionalType); ok {
			param.Optional = !p.Rest
			t = o.Elem
		}
		if lt, ok := a.lowerParamType(t, sc); ok {
			tp.Types = append(tp.Types, lt)
		}
	}
	param.Type = tp
	return param
}

// lowerParamType は Param の型（通常の型に加えて set のユニオンへの ref も受け付ける）。
func (a *analyzer) lowerParamType(t ast.Type, sc *scope) (ir.Type, bool) {
	nt, ok := t.(*ast.NamedType)
	if !ok {
		return a.lowerType(t, sc)
	}
	r, ok := a.resolve(nt.Name, sc, acTypePos|acUnionSet)
	if !ok {
		return nil, false
	}
	if r.kind == rCase {
		a.errorf("RES_REQ4", nt.Name.Span, "classify のケース %s は、そのままでは型にならない。絞り込んだ型は、T on %s と書く", nt.Name.String(), nt.Name.String())
		return nil, false
	}
	return ir.Ref(r.sym.fqn), true
}

// lowerCaseKind は `case of …`（classify なら分類で絞り、型なら対象の型で絞る。どちらでもなければ RES_REQ4）。
func (a *analyzer) lowerCaseKind(k *ast.CaseKind, sc *scope) ir.CaseKind {
	out := ir.CaseKind{}
	switch {
	case k.Never:
		out.Subject = ir.Never()
	case k.Of != nil:
		if n, ok := k.Of.(*ast.NamedType); ok {
			r, ok := a.resolve(n.Name, sc, acClassify|acModel|acScalar|acUnionArms)
			if !ok || r.sym == nil {
				return out
			}
			if r.sym.kind == kindClassify {
				out.Classify = ir.Opt(r.sym.fqn)
				return out
			}
			out.Subject = ir.Ref(r.sym.fqn)
			return out
		}
		if t, ok := a.lowerType(k.Of, sc); ok {
			out.Subject = t
		}
	}
	return out
}

func (a *analyzer) lowerAnyType(t *ast.AnyType, sc *scope) ir.ParamType {
	if t.Kind == ast.AnyCase {
		k := ir.CaseKind{}
		if t.Case != nil {
			k = a.lowerCaseKind(t.Case, sc)
		}
		return ir.AnyParam{Of: ir.AnyClassifyCase, Case: &k}
	}
	ap := ir.AnyParam{Of: ir.MustParse[ir.AnyOf](t.Kind.String())}
	if t.On != nil {
		if r, ok := a.resolve(t.On.State, sc, acState); ok {
			ap.On = &ir.EffectOn{State: r.sym.fqn, Operation: operationOf(t.On.Op)}
		}
	}
	return ap
}

func lowerTargets(for_ []*ast.Target) []ir.DecoratorTarget {
	if len(for_) == 0 {
		return []ir.DecoratorTarget{ir.TargetOp}
	}
	out := make([]ir.DecoratorTarget, 0, len(for_))
	for _, t := range for_ {
		if t != nil {
			if t.Kind == ast.TargetCase {
				out = append(out, ir.TargetCase)
				continue
			}
			out = append(out, ir.MustParse[ir.DecoratorTarget](t.Kind.String()))
		}
	}
	return out
}

func (a *analyzer) lowerCatches(c *ast.CatchesClause, sc *scope) ir.CatchesClause {
	cc := ir.CatchesClause{Exceptions: a.lowerExceptionRefs(c.Exceptions, sc), Mode: ir.MustParse[ir.CatchMode](c.Outcome.String())}
	if c.Outcome == ast.Halts && c.Halts != nil {
		if r, ok := a.resolve(*c.Halts, sc, acHaltsPos); ok {
			if r.kind == rDecoParam {
				if a.checkAnyParam(sc, r.name, ir.AnyEffect, c.Halts.Span) {
					cc.Halts = ir.Opt("$param:" + r.name)
				}
			} else {
				cc.Halts = ir.Opt(r.sym.fqn)
			}
		}
	}
	return cc
}

// lowerAlias は名前付きデコレータ（DEC_REQ12: 別名の別名、または引数が合わない）。
func (a *analyzer) lowerAlias(s *symbol, al *ast.DecoratorAlias, sc *scope) *ir.DecoratorAlias {
	r, ok := a.resolve(al.Name, sc, acDecorator)
	if !ok {
		return nil
	}
	target, ok := a.lower(r.sym).(*ir.Decorator)
	if !ok || target.Alias != nil {
		a.errorf("DEC_REQ12", al.Name.Span, "名前付きデコレータ %s の元 %s も名前付きデコレータ（別名の別名は作れない）", s.fqn, r.sym.fqn)
		return nil
	}
	return &ir.DecoratorAlias{Target: target.Name, Args: a.lowerArgs(al.Args, target, sc, al.Span, "DEC_REQ12")}
}
