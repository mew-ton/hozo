package sema

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type pendingBind struct {
	ns   *namespace
	decl *ast.BindDecl
}

// lowerAll はすべての宣言を出現順に IR に下ろし、bind を解決する。
func (a *analyzer) lowerAll() {
	for _, ns := range a.nsOrder {
		for _, s := range ns.order {
			a.lower(s)
		}
	}
	for _, b := range a.pendingBinds {
		a.lowerBind(b)
	}
}

// lower は宣言を IR に下ろす。済んでいればその結果を返す。下ろしている途中（循環）なら nil を返し、
// 呼び手がそれぞれの規則（TYPE_REQ9 / UNION_REQ1）で報告する。
func (a *analyzer) lower(s *symbol) building {
	switch s.state {
	case lowered:
		return s.decl
	case lowering:
		return nil
	}
	s.state = lowering
	sc := &scope{ns: s.ns}
	a.checkDeclMemberNames(s.node)
	switch d := s.node.(type) {
	case *ast.ModelDecl:
		s.decl = a.lowerModel(s, d, sc)
	case *ast.ScalarDecl:
		s.decl = a.lowerScalar(s, d, sc)
	case *ast.UnionDecl:
		s.decl = a.lowerUnion(s, d, sc)
	case *ast.StateDecl:
		s.decl = a.lowerState(s, d, sc)
	case *ast.ExceptionDecl:
		s.decl = a.lowerException(s, d, sc)
	case *ast.EffectDecl:
		s.decl = a.lowerEffect(s, d, sc)
	case *ast.ReadDecl:
		s.decl = a.lowerRead(s, d, sc)
	case *ast.ClassifyDecl:
		s.decl = a.lowerClassify(s, d, sc)
	case *ast.DecoratorDecl:
		s.decl = a.lowerDecoratorDecl(s, d, sc)
	case *ast.OpDecl:
		s.decl = a.lowerOp(s, d, sc)
	case *ast.AmbientDecl:
		s.decl = a.lowerAmbient(s, d, sc)
	}
	s.state = lowered
	return s.decl
}

func (a *analyzer) base(s *symbol, doc *ast.DocComment, span source.Span, dctx docContext) ir.DeclBase {
	b := ir.DeclBase{Name: s.fqn, Span: a.irSpan(span)}
	if doc != nil {
		dctx.ns = s.ns
		dctx.span = s.nameSpan
		b.Description = a.lowerDoc(doc, dctx)
	}
	return b
}

// lowerModel は model の本体を下ろす。継承展開と Override は元のフィールドのデコレータが下りてから finalizeModels で行う。
func (a *analyzer) lowerModel(s *symbol, d *ast.ModelDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{})
	m := &ir.Model{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Exported: d.Export}
	a.models[s.fqn] = m
	a.fields[s.fqn] = map[string]source.Span{}
	a.addSite(d.Decorators, siteModel, sc, &m.Decorators)
	if d.Body != nil {
		m.Fields = a.lowerFields(d.Body.Fields, s.fqn, sc)
		m.Index = a.lowerIndex(d.Body.Index, sc)
	}
	a.addModelJob(&modelJob{sym: s, model: m, body: d.Body, extends: d.Extends, sc: sc})
	return m
}

// lowerIndex はインデックスの model のインデックス（TYPE_REQ11: キーは string か元が string の scalar）。
func (a *analyzer) lowerIndex(idx *ast.Index, sc *scope) *ir.ModelIndex {
	if idx == nil {
		return nil
	}
	out := &ir.ModelIndex{Name: idx.Name.Name, Span: a.irSpan(idx.Span)}
	if key, ok := a.lowerType(idx.Key, sc); ok {
		out.Key = key
		if !a.isStringLike(key) {
			a.errorf("TYPE_REQ11", idx.Key.NodeSpan(), "インデックスのキーの型 %s は string でも、元が string の scalar でもない", typeName(key))
		}
	}
	if value, ok := a.lowerType(idx.Value, sc); ok {
		out.Value = value
		a.rejectAmbient(value, idx.Value, "インデックスの model の値の型")
	}
	return out
}

func (a *analyzer) lowerFields(fields []*ast.Field, owner string, sc *scope) []ir.Field {
	out := make([]ir.Field, 0, len(fields))
	for _, f := range fields {
		if f == nil {
			continue
		}
		fld := ir.Field{Name: f.Name.Name, Span: a.irSpan(f.Span)}
		if f.Doc != nil {
			fld.Description = a.lowerDoc(f.Doc, docContext{ns: sc.ns, span: f.Name.Span})
		}
		if t, ok := a.lowerType(f.Type, sc); ok {
			fld.Type = t
			a.rejectAmbient(t, f.Type, "model のフィールド "+owner+"."+f.Name.Name+" の型")
		}
		a.fields[owner][f.Name.Name] = f.Name.Span
		out = append(out, fld)
	}
	var names []memberName
	for _, f := range fields {
		if f != nil {
			names = append(names, memberName{f.Name.Name, f.Name.Span})
		}
	}
	a.checkMemberNames("フィールド", names, true)
	// デコレータの適用はフィールドの列が確定してから（スライスの要素を指すため）
	for i, f := range fields {
		if f != nil && i < len(out) {
			a.addSite(f.Decorators, siteField, sc, &out[i].Decorators)
		}
	}
	return out
}

// checkLiteralRange は LIT_REQ1: 整数リテラルと Duration（ナノ秒）が 64 ビット符号付きの範囲を超える。
// 構文解析が先に SYN_REQ3 として落とすので普通は届かないが、Raw から確かめる。
func (a *analyzer) checkLiteralRange(l *ast.Literal) {
	if l.Kind != ast.IntLit || l.Raw == "" {
		return
	}
	if _, err := strconv.ParseInt(l.Raw, 10, 64); err != nil {
		a.errorf("LIT_REQ1", l.Span, "整数リテラル %s は 64 ビット符号付きの範囲を超える", l.Raw)
	}
}

// lowerScalar は scalar（TYPE_REQ9: 継承先の不正・循環、ambient と非 ambient の混在）。
func (a *analyzer) lowerScalar(s *symbol, d *ast.ScalarDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{})
	sl := &ir.Scalar{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Exported: d.Export}
	if d.Ambient {
		yes := true
		sl.Ambient = &yes
	}
	a.addSite(d.Decorators, siteScalar, sc, &sl.Decorators)
	switch t := d.Base.(type) {
	case *ast.CoreType:
		if d.Ambient {
			a.errorf("TYPE_REQ9", t.Span, "ambient の型 %s の元に、核の型 %s は書けない。元は、別の ambient の型（plugins/language/spec/types.hozo「ambient の型」）", s.fqn, t.Name)
			break
		}
		sl.Base = ir.CoreType{Name: ir.MustParse[ir.CoreName](t.Name)}
		if isUnknown(sl.Base) {
			a.errorf("TYPE_REQ20", t.Span, "scalar %s の元に、unknown は書けない（形を知らない値は、値の型にできない）", s.fqn)
		}
	case *ast.NamedType:
		if r, ok := a.resolve(t.Name, sc, acScalar); ok {
			switch baseAmbient := isAmbientScalar(r.sym); {
			case d.Ambient && !baseAmbient:
				a.errorf("TYPE_REQ9", t.Span, "ambient の型 %s の元に、ambient でない scalar %s は書けない。元は、別の ambient の型（plugins/language/spec/types.hozo「ambient の型」）", s.fqn, r.sym.fqn)
			case !d.Ambient && baseAmbient:
				a.errorf("TYPE_REQ9", t.Span, "scalar %s の元に、ambient の型 %s は書けない（plugins/language/spec/types.hozo「ambient の型」）", s.fqn, r.sym.fqn)
			case a.lower(r.sym) == nil && r.sym.state == lowering:
				a.errorf("TYPE_REQ9", t.Span, "scalar %s の継承が循環している（%s）", s.fqn, r.sym.fqn)
			default:
				sl.Base = ir.Ref(r.sym.fqn)
			}
		}
	case nil:
	default:
		a.errorf("TYPE_REQ9", d.Base.NodeSpan(), "scalar %s の extends の先は核の型か scalar でなければならない", s.fqn)
	}
	return sl
}

// rejectAmbient は TYPE_REQ24（ambient の型とその T? / T[] を拒否する）。
func (a *analyzer) rejectAmbient(t ir.Type, at ast.Type, where string) {
	if at != nil && a.holdsAmbient(t) {
		a.errorf("TYPE_REQ24", at.NodeSpan(), "%s に、ambient の型 %s は書けない（中を知らない型の値は、書き出せず、中身で分けられない）", where, typeName(t))
	}
}

func isAmbientScalar(s *symbol) bool {
	d, ok := s.node.(*ast.ScalarDecl)
	return ok && d.Ambient
}

// lowerUnion は union（arms か set。混在と重複は UNION_REQ1）。
func (a *analyzer) lowerUnion(s *symbol, d *ast.UnionDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{})
	u := &ir.Union{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Exported: d.Export, Variant: s.unionVariant}
	a.addSite(d.Decorators, siteUnion, sc, &u.Decorators)
	a.checkUnionMixed(s, d)
	if u.Variant == ir.UnionArms {
		u.Arms = a.lowerArms(s, d, sc)
	} else {
		u.Members = a.lowerMembers(s, d, sc)
	}
	return u
}

func (a *analyzer) checkUnionMixed(s *symbol, d *ast.UnionDecl) {
	arms, refs := 0, 0
	seen := map[string]bool{}
	for _, m := range d.Members {
		if m.Arm != nil {
			arms++
			if seen[m.Arm.Name] {
				a.errorf("UNION_REQ1", m.Arm.Span, "union %s にアーム %s が二度ある", s.fqn, m.Arm.Name)
			}
			seen[m.Arm.Name] = true
		} else if m.Target != nil {
			refs++
		}
	}
	if arms > 0 && refs > 0 {
		a.errorf("UNION_REQ1", s.nameSpan, "union %s にアーム（A: T）と参照（X;）が混ざっている", s.fqn)
	}
}

// lowerArms はアームの列。その場の model は `<ユニオンの FQN>.<アーム>` に合成する。
func (a *analyzer) lowerArms(s *symbol, d *ast.UnionDecl, sc *scope) []ir.UnionArm {
	var arms []ir.UnionArm
	for _, m := range d.Members {
		if m.Arm == nil || m.Type == nil {
			continue
		}
		arm := ir.UnionArm{Name: m.Arm.Name, Span: a.irSpan(m.Span)}
		if m.Doc != nil {
			arm.Description = a.lowerDoc(m.Doc, docContext{ns: sc.ns, span: m.Arm.Span})
		}
		if m.Type.Body != nil {
			arm.Type = ir.Ref(a.synthesize(s, m.Arm.Name, m.Type.Body, sc))
		} else if t, ok := a.lowerType(m.Type.Type, sc); ok {
			arm.Type = t
			a.rejectAmbient(t, m.Type.Type, "union "+s.fqn+" のアーム "+m.Arm.Name+" の型")
			if isUnknown(stripOptional(t)) {
				a.errorf("TYPE_REQ20", m.Type.Type.NodeSpan(), "union %s のアーム %s の型に、unknown は書けない（形を知らない値は、どのアームかを、決められない）", s.fqn, m.Arm.Name)
			}
			// UNION_REQ2: 同じ値のリテラル型のアームの重複
			if _, isLiteral := t.(ir.LiteralType); isLiteral {
				for _, prev := range arms {
					if prev.Type != nil && ir.TypeEqual(prev.Type, t) {
						a.errorf("UNION_REQ2", m.Type.Type.NodeSpan(), "union %s のアーム %s と %s が、同じ値のリテラルの型 %s を持つ（値から、どちらのアームかを、決められない）", s.fqn, prev.Name, m.Arm.Name, typeName(t))
						break
					}
				}
			}
		}
		arms = append(arms, arm)
	}
	return arms
}

// synthesize はその場の model を `<持ち主の FQN>.<名前>` として持ち主の直後に合成する。
func (a *analyzer) synthesize(owner *symbol, name string, body *ast.ModelBody, sc *scope) string {
	fqn := owner.fqn + "." + name
	m := &ir.Model{
		Name: fqn, Span: a.irSpan(body.Span),
		SynthesizedFrom: ir.Opt(owner.fqn),
	}
	a.models[fqn] = m
	a.fields[fqn] = map[string]source.Span{}
	m.Fields = a.lowerFields(body.Fields, fqn, sc)
	a.addModelJob(&modelJob{model: m, body: body, sc: sc})
	owner.synthesized = append(owner.synthesized, m)
	return fqn
}

// lowerMembers は set のメンバーを展開して平らにする（例外と効果の混在は UNION_REQ1）。
func (a *analyzer) lowerMembers(s *symbol, d *ast.UnionDecl, sc *scope) []ir.UnionMember {
	var members []ir.UnionMember
	kinds := map[declKind]bool{}
	for _, m := range d.Members {
		if m.Target == nil {
			continue
		}
		r, ok := a.resolve(*m.Target, sc, acMemberPos)
		if !ok {
			continue
		}
		var desc *ir.Doc
		if m.Doc != nil {
			desc = a.lowerDoc(m.Doc, docContext{ns: sc.ns, span: m.Target.Span})
		}
		for _, t := range a.expandMember(s, r, m.Target.Span) {
			kinds[t.kind] = true
			members = append(members, ir.UnionMember{Target: t.fqn, Description: desc, Span: a.irSpan(m.Span)})
		}
	}
	if kinds[kindException] && kinds[kindEffect] {
		a.errorf("UNION_REQ1", s.nameSpan, "union %s に例外と効果が混ざっている", s.fqn)
	}
	return members
}

type member struct {
	fqn  string
	kind declKind
}

func (a *analyzer) expandMember(owner *symbol, r resolved, span source.Span) []member {
	if r.sym.kind != kindUnion {
		return []member{{fqn: r.sym.fqn, kind: r.sym.kind}}
	}
	u, ok := a.lower(r.sym).(*ir.Union)
	if !ok {
		if r.sym.state == lowering {
			a.errorf("UNION_REQ1", span, "union %s のメンバーの参照が循環している（%s）", owner.fqn, r.sym.fqn)
		}
		return nil
	}
	var out []member
	for _, m := range u.Members {
		if ms := a.syms[m.Target]; ms != nil {
			out = append(out, member{fqn: m.Target, kind: ms.kind})
		}
	}
	return out
}

// expandSet は throws / effects の参照を FQN 列に展開する（種類違いのユニオンは RES_REQ4）。
func (a *analyzer) expandSet(r resolved, want declKind, span source.Span) []string {
	if r.kind != rDecl {
		return nil
	}
	var out []string
	for _, m := range a.expandMember(r.sym, r, span) {
		if m.kind != want {
			a.errorf("RES_REQ4", span, "union %s のメンバー %s は %s ではない", r.sym.fqn, m.fqn, want)
			continue
		}
		out = append(out, m.fqn)
	}
	return out
}

func (a *analyzer) lowerState(s *symbol, d *ast.StateDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{})
	st := &ir.State{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span}
	a.addSite(d.Decorators, siteState, sc, &st.Decorators)
	st.Shape = ir.StateSingle
	if t, ok := a.lowerType(d.Type, sc); ok {
		a.rejectAmbient(t, d.Type, "状態 "+s.fqn+" の型")
		st.Type = a.checkSTATE3(s, d, t)
		st.Shape, st.Element = ir.ShapeOf(st.Type)
	}
	return st
}

// checkSTATE3 は STATE_REQ3（list 状態の要素が optional）。
// 当たった状態も後続の検査を続けるため list<T> に直して返す（IR の element は optional にしない）。
func (a *analyzer) checkSTATE3(s *symbol, d *ast.StateDecl, t ir.Type) ir.Type {
	arr, ok := t.(ir.ArrayType)
	if !ok {
		return t
	}
	opt, ok := arr.Of.(ir.OptionalType)
	if !ok {
		return t
	}
	a.errorf("STATE_REQ3", d.Type.NodeSpan(), "状態 %s の型 %s は、列の要素に ? が付いている。列は値を持つので、要素は省略可能にできない（%s と書く。plugins/language/spec/check.hozo「状態の形」）", s.fqn, typeName(t), typeName(ir.Array(opt.Of)))
	return ir.Array(opt.Of)
}

func (a *analyzer) lowerDeclParams(params []*ast.OpParam, sc *scope) []ir.OpParam {
	var out []ir.OpParam
	for _, p := range params {
		if p == nil {
			continue
		}
		param := ir.OpParam{Name: p.Name.Name, Span: a.irSpan(p.Span)}
		if t, ok := a.lowerType(p.Type, sc); ok {
			param.Type = t
		}
		out = append(out, param)
	}
	return out
}

type paramSite struct {
	name string
	site *appSite
}

// addParamSites は引数のデコレータを param 付け先として登録する。out のスライス確定後に呼ぶ。
func (a *analyzer) addParamSites(params []*ast.OpParam, out []ir.OpParam, sc *scope) []paramSite {
	var sites []paramSite
	i := 0
	for _, p := range params {
		if p == nil {
			continue
		}
		if i >= len(out) {
			break
		}
		if site := a.addSite(p.Decorators, siteParam, sc, &out[i].Decorators); site != nil {
			sites = append(sites, paramSite{name: out[i].Name, site: site})
		}
		i++
	}
	return sites
}

// lowerException は exception（形が model でなければ TYPE_REQ21、本体の禁止文は WIRE_REQ17）。
func (a *analyzer) lowerException(s *symbol, d *ast.ExceptionDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{params: paramNames(d.Params), hasParams: true})
	e := &ir.Exception{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Exported: d.Export}
	a.addSite(d.Decorators, siteException, sc, &e.Decorators)
	e.Params = a.lowerDeclParams(d.Params, sc)
	a.addParamSites(d.Params, e.Params, sc)
	for _, p := range d.Params {
		if p == nil {
			continue
		}
		for _, prm := range e.Params {
			if prm.Name == p.Name.Name && prm.Type != nil {
				a.rejectAmbient(prm.Type, p.Type, "例外 "+s.fqn+" の引数 "+prm.Name+" の型")
				break
			}
		}
	}
	if d.Shape == nil || d.Body == nil {
		return e
	}
	shape, ok := a.lowerType(d.Shape, sc)
	ref, isRef := shape.(ir.RefType)
	if ok && (!isRef || a.syms[ref.Target] == nil || a.syms[ref.Target].kind != kindModel) {
		a.errorf("TYPE_REQ21", d.Shape.NodeSpan(), "例外 %s の形 %s は、model への参照でない（形に書けるのは、model の名前だけ）", s.fqn, typeName(shape))
		ok = false
	}
	if !ok {
		return e
	}
	shapeName := ref.Target
	e.Shape = &shapeName
	// 本体は op の配線と同じに下ろす。この一時 op は Program には入れない
	op := &ir.Op{Name: s.fqn, Span: b.Span, Params: e.Params, Returns: shape}
	decl := &ast.OpDecl{Span: d.Span, Name: d.Name, Params: d.Params, Body: d.Body}
	a.wirings = append(a.wirings, &wiringJob{sym: s, decl: decl, op: op, exc: e})
	return e
}

func (a *analyzer) lowerAmbient(s *symbol, d *ast.AmbientDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{})
	am := &ir.Ambient{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span}
	a.addSite(d.Decorators, siteAmbient, sc, &am.Decorators)
	if t, ok := a.lowerType(d.Type, sc); ok {
		am.Type = t
	}
	return am
}

// lowerEffect は effect（引数の型は宛先の状態の型とは照らさない）。
func (a *analyzer) lowerEffect(s *symbol, d *ast.EffectDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{params: paramNames(d.Params), hasParams: true})
	e := &ir.Effect{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Implicit: d.Implicit}
	site := a.addSite(d.Decorators, siteEffect, sc, &e.Decorators)
	e.Params = a.lowerDeclParams(d.Params, sc)
	a.callCarriers = append(a.callCarriers, &callCarrier{kind: siteEffect, sym: s, decl: site, params: a.addParamSites(d.Params, e.Params, sc), out: &e.Carried.Calls, effect: e})
	if d.Return != nil && !d.Return.Void {
		a.errorf("TYPE_REQ17", d.Return.Span, "effect fn %s は、値を返せない（効果の戻り値は、省くか、void と書く）", s.fqn)
	}
	a.lowerEffectThrows(s, e, d, sc)
	switch {
	case d.On != nil:
		a.lowerBuiltinTarget(s, e, d.On, sc)
		rowParamOK := a.checkRowParam(s, e, d)
		if d.Row != nil {
			a.lowerRow(s, e, d.Row, sc, rowParamOK)
		}
	case d.Transition != nil:
		a.lowerTransition(s, e, d.Transition, sc)
	}
	return e
}

// lowerEffectThrows は効果の throws を下ろす（REL_REQ1 / DOC_REQ1）。
func (a *analyzer) lowerEffectThrows(s *symbol, e *ir.Effect, d *ast.EffectDecl, sc *scope) {
	e.Throws = []string{}
	if d.Throws != nil {
		seen := map[string]bool{}
		for _, x := range a.lowerExceptionRefs(d.Throws.Exceptions, sc) {
			if seen[x] {
				a.errorf("REL_REQ1", d.Throws.Span, "%s の throws に例外 %s が二度ある", s.fqn, x)
				continue
			}
			seen[x] = true
			e.Throws = append(e.Throws, x)
		}
	}
	if e.Description == nil || d.Doc == nil {
		return
	}
	for _, dt := range e.Description.Throws {
		if slices.Contains(e.Throws, dt.Exception) {
			continue
		}
		span := d.Doc.Span
		for i := range d.Doc.Tags {
			if tag := &d.Doc.Tags[i]; tag.Kind == ast.DocThrows && strings.HasSuffix(dt.Exception, tag.Name.String()) {
				span = tag.Name.Span
				break
			}
		}
		a.errorf("DOC_REQ1", span, "@throws の %s は、効果 %s の throws にない", dt.Exception, s.fqn)
	}
}

type rowCase struct {
	classify *ir.Classify
	name     string
	span     source.Span // K の位置
}

// lowerRow は行の遷移（`effects s.op as …`）を下ろす（STATE_REQ7 / STATE_REQ8）。
// 宛先が決まらなかった効果では名前の解決だけ行い、rowParamOK が false なら形の検査を重ねない。
func (a *analyzer) lowerRow(s *symbol, e *ir.Effect, r *ast.RowClause, sc *scope, rowParamOK bool) {
	element, op := a.rowTarget(e)
	ok := true
	resolveCase := func(qn *ast.QualifiedName) *rowCase {
		n := len(qn.Segments)
		if n < 2 {
			ok = false
			return nil
		}
		last := qn.Segments[n-1]
		prefix := ast.QualifiedName{
			Span:     source.Span{File: qn.Span.File, Start: qn.Span.Start, End: qn.Segments[n-2].Span.End},
			Segments: qn.Segments[:n-1],
		}
		res, found := a.resolve(prefix, &scope{ns: sc.ns}, acClassify)
		if !found {
			ok = false
			return nil
		}
		c, isClassify := a.lower(res.sym).(*ir.Classify)
		if !isClassify || c.Subject == nil {
			ok = false
			return nil // 対象が決まっていない分類（CLS_REQ3 などで報告済み）には重ねて報告しない
		}
		if element != nil {
			subj, isType := c.Subject.(ir.TypeSubject)
			if !isType {
				a.errorf("STATE_REQ7", qn.Span, "effect %s の行の遷移: %s は%sで、行の分類（値の分類）ではない（plugins/language/spec/check.hozo「行の遷移」の「結びつき」）", s.fqn, c.Name, classifyKindName(c))
				ok = false
				return nil
			}
			if !ir.TypeEqual(subj.Type, element) && !ir.TypeEqual(subj.Type, ir.Optional(element)) {
				a.errorf("STATE_REQ7", qn.Span, "effect %s の行の遷移: classify %s の対象の型は %s で、書き込む状態の要素の型 %s でも %s でもない（plugins/language/spec/check.hozo「行の遷移」の「結びつき」）",
					s.fqn, c.Name, typeName(subj.Type), typeName(element), typeName(ir.Optional(element)))
				ok = false
				return nil
			}
		}
		span, isCase := classifyCaseSpan(res.sym, last.Name)
		if !isCase || c.Case(last.Name) == nil {
			a.errorf("STATE_REQ7", last.Span, "effect %s の行の遷移: %s は classify %s のケースではない（%s）", s.fqn, last.Name, c.Name, strings.Join(caseNames(c), " / "))
			ok = false
			return nil
		}
		a.addRef(last.Span, Target{Kind: TargetCase, Decl: c.Name, Name: last.Name, Span: span})
		return &rowCase{classify: c, name: last.Name, span: last.Span}
	}
	var after *rowCase
	if r.After.Case != nil {
		after = resolveCase(r.After.Case)
	}
	if element == nil || !ok {
		return
	}
	var rows []ir.OpParam
	var names []string
	for _, p := range e.Params {
		if p.Type != nil && ir.TypeEqual(uncase(p.Type), element) {
			rows = append(rows, p)
			names = append(names, p.Name)
		}
	}
	if len(rows) != 1 {
		found := "一つもない"
		if len(rows) > 1 {
			found = "二つ以上ある（" + strings.Join(names, "、") + "）"
		}
		a.errorf("STATE_REQ7", r.AsSpan, "effect %s の行の遷移: 型が %s（書き込む状態の要素の型）か、それを絞り込んだ型の引数が、%s。行の遷移を書く効果は、行を受け取る引数を、ちょうど一つ持つ（行の引数を持たない効果は as を書けない。plugins/language/spec/check.hozo「行の遷移」の「結びつき」）",
			s.fqn, typeName(element), found)
		return
	}
	if !rowParamOK || !a.checkSTATE8(s, op, r, after) {
		return
	}
	row := &ir.RowTransition{Param: rows[0].Name}
	if after != nil {
		row.Classify = ir.Opt(after.classify.Name)
		row.To = ir.Opt(after.name)
	}
	e.Row = row
}

func caseNames(c *ir.Classify) []string {
	out := make([]string, len(c.Cases))
	for i, cs := range c.Cases {
		out[i] = cs.Name
	}
	return out
}

func (a *analyzer) rowTarget(e *ir.Effect) (element ir.Type, op ir.Operation) {
	if target, ok := e.Target.(ir.BuiltinTarget); ok {
		op = target.Operation
		if sym := a.syms[target.State]; sym != nil {
			if st, ok := a.lower(sym).(*ir.State); ok {
				element = st.Element
			}
		}
	}
	return element, op
}

// checkRowParam は STATE_REQ8（put / delete の行の引数にはない側のケースに絞り込んだ型を書けない。as なしの効果にも掛かる）。
func (a *analyzer) checkRowParam(s *symbol, e *ir.Effect, d *ast.EffectDecl) bool {
	element, op := a.rowTarget(e)
	if element == nil || op == ir.OpPost {
		return true
	}
	var rows []ir.OpParam
	for _, p := range e.Params {
		if p.Type != nil && ir.TypeEqual(uncase(p.Type), element) {
			rows = append(rows, p)
		}
	}
	if len(rows) != 1 {
		return true
	}
	ct, narrowed := rows[0].Type.(ir.CaseType)
	if !narrowed {
		return true
	}
	sym := a.syms[ct.Classify]
	if sym == nil {
		return true
	}
	c, isClassify := a.lower(sym).(*ir.Classify)
	if !isClassify || c.Absent == nil || !contains(ct.Cases, ir.Val(c.Absent)) {
		return true
	}
	span := d.Span
	for _, p := range d.Params {
		if p.Name.Name == rows[0].Name {
			span = p.Type.NodeSpan()
		}
	}
	a.errorf("STATE_REQ8", span, "effect %s の行の引数 %s の型 %s は、ない側のケース %s を含む（%s は、ある行を受け取る。plugins/language/spec/check.hozo「行の遷移」の「操作ごとに書ける形」）",
		s.fqn, rows[0].Name, typeName(rows[0].Type), ir.Val(c.Absent), op)
	return false
}

// checkSTATE8 は STATE_REQ8（行の遷移の形が操作に合わない）。
func (a *analyzer) checkSTATE8(s *symbol, op ir.Operation, r *ast.RowClause, after *rowCase) bool {
	fail := func(span source.Span, format string, args ...any) bool {
		a.errorf("STATE_REQ8", span, "effect %s の行の遷移: %s（plugins/language/spec/check.hozo「行の遷移」の「操作ごとに書ける形」）", s.fqn, fmt.Sprintf(format, args...))
		return false
	}
	isAbsent := func(rc *rowCase) bool {
		return rc != nil && rc.classify.Absent != nil && rc.name == ir.Val(rc.classify.Absent)
	}
	switch op {
	case ir.OpPost:
		const forms = "post に書けるのは、as <ケース>（そのケースで入る）。入るケースが決まっていないなら、as を書かない"
		if r.After.Else {
			return fail(r.After.Span, "post の as に else は書けない。%s", forms)
		}
		if isAbsent(after) {
			return fail(after.span, "%s は、ない側のケースで、post の後のケースには書けない（入った行は、ある）。%s", after.name, forms)
		}
	case ir.OpPut:
		const forms = "put に書けるのは、as <ケース>（後のケース）か as else（後のケースは決まっていない）。前のケースは、行の引数の型で言う"
		if isAbsent(after) {
			return fail(after.span, "%s は、ない側のケースで、put の後のケースには書けない（行をなくすのは delete）。%s", after.name, forms)
		}
	case ir.OpDelete:
		const forms = "delete に書けるのは、as <ない側のケース>。消せる行を絞るなら、行の引数の型で言う。ない側のケースは、T? を対象にした分類に <名前>: T? as none; と書く"
		if r.After.Else {
			return fail(r.After.Span, "delete の as に else は書けない（消した後の行は、ない）。%s", forms)
		}
		if after != nil && !isAbsent(after) {
			if after.classify.Absent == nil {
				return fail(after.span, "classify %s は、ない側のケースを持たないので、delete の効果の as には書けない（「行がない」を言うケースがない）。%s", after.classify.Name, forms)
			}
			return fail(after.span, "delete の後のケースは、ない側のケース %s で、%s ではない（消した後の行は、ない）。%s", ir.Val(after.classify.Absent), after.name, forms)
		}
	}
	return true
}

// lowerRead は read（別名前空間の状態は RES_REQ5、状態以外は RES_REQ4。引数と結果の型は状態の型と照らさない）。
func (a *analyzer) lowerRead(s *symbol, d *ast.ReadDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{params: paramNames(d.Params), hasParams: true})
	rd := &ir.Read{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Implicit: d.Implicit}
	site := a.addSite(d.Decorators, siteRead, sc, &rd.Decorators)
	rd.Params = a.lowerDeclParams(d.Params, sc)
	a.callCarriers = append(a.callCarriers, &callCarrier{kind: siteRead, sym: s, decl: site, params: a.addParamSites(d.Params, rd.Params, sc), out: &rd.Carried.Calls, read: rd})
	switch {
	case d.Return == nil:
		a.errorf("TYPE_REQ17", d.Name.Span, "read fn %s は、戻り値の型を省けない（read は値を返す。read fn %s(…): T reads 状態; と書く）", s.fqn, d.Name.Name)
	case d.Return.Void, d.Return.Never:
		word := "void"
		if d.Return.Never {
			word = "never"
		}
		a.errorf("TYPE_REQ17", d.Return.Span, "read fn %s の戻り値に %s は書けない（read は値を返す）", s.fqn, word)
	}
	if d.Result != nil {
		if t, ok := a.lowerType(d.Result, sc); ok {
			rd.Returns = t
		}
	}
	if d.Implicit {
		// implicit read fn は宛先を持たず、付けた先の read fn から引き継ぐ
		return rd
	}
	r, ok := a.resolve(d.On, sc, acState)
	if !ok {
		return rd
	}
	if r.sym.ns != s.ns {
		a.errorf("RES_REQ5", d.On.Span, "read %s の on は別の名前空間の状態 %s を指している（read は状態の持ち主の名前空間に宣言する）", s.fqn, r.sym.fqn)
		return rd
	}
	rd.State = &r.sym.fqn
	return rd
}

// lowerBuiltinTarget は `effects s.op`（別名前空間は RES_REQ5、操作不整合は STATE_REQ1）。
func (a *analyzer) lowerBuiltinTarget(s *symbol, e *ir.Effect, on *ast.StateOpRef, sc *scope) {
	r, ok := a.resolve(on.State, sc, acState)
	if !ok {
		return
	}
	if r.sym.ns != s.ns {
		a.errorf("RES_REQ5", on.State.Span, "effect %s の on は別の名前空間の状態 %s を指している（効果は状態の持ち主の名前空間に宣言する）", s.fqn, r.sym.fqn)
		return
	}
	e.Target = ir.BuiltinTarget{State: r.sym.fqn, Operation: operationOf(on.Op)}
	e.Writes = []string{r.sym.fqn}
	a.checkSTATE1(r.sym, operationOf(on.Op), on.OpSpan)
}

var builtinOperations = map[ir.StateShape][]ir.Operation{
	ir.StateList:     {ir.OpPost, ir.OpPut, ir.OpDelete},
	ir.StateNullable: {ir.OpPost, ir.OpPut, ir.OpDelete},
	ir.StateSingle:   {ir.OpPut},
}

// checkSTATE1 は STATE_REQ1（組み込み効果の操作が状態の形にない）。
func (a *analyzer) checkSTATE1(state *symbol, op ir.Operation, span source.Span) bool {
	st, ok := a.lower(state).(*ir.State)
	if !ok {
		return false
	}
	allowed := builtinOperations[st.Shape]
	for _, o := range allowed {
		if o == op {
			return true
		}
	}
	names := make([]string, len(allowed))
	for i, o := range allowed {
		names[i] = ir.Text(o)
	}
	a.errorf("STATE_REQ1", span, "状態 %s は %s なので %s はできない（%s にできるのは %s だけ。plugins/language/spec/check.hozo「状態の形」）", state.fqn, st.Shape, op, st.Shape, strings.Join(names, " / "))
	return false
}

// lowerTransition は `effects X as A -> B`（別名前空間は RES_REQ5、ケース不整合は STATE_REQ4）。
func (a *analyzer) lowerTransition(s *symbol, e *ir.Effect, t *ast.Transition, sc *scope) {
	r, ok := a.resolve(t.Of, sc, acState|acClassify)
	if !ok {
		return
	}
	if r.sym.ns != s.ns {
		what := "状態"
		if r.sym.kind == kindClassify {
			what = "分類"
		}
		a.errorf("RES_REQ5", t.Of.Span, "effect %s の on は別の名前空間の%s %s を指している（効果は状態の持ち主の名前空間に宣言する）", s.fqn, what, r.sym.fqn)
		return
	}
	var cases []string
	var writes []string
	what := ""
	switch decl := a.lower(r.sym).(type) {
	case *ir.State:
		if !ir.HasBuiltinClassify(decl.Shape) {
			a.errorf("STATE_REQ4", t.Of.Span, "状態 %s は %s で組み込みの分類がないので、遷移の宛先にできない（常に一列。plugins/language/spec/check.hozo「状態の形」）", decl.Name, decl.Shape)
			return
		}
		cases, writes = ir.BuiltinCases(decl.Shape), []string{decl.Name}
		what = fmt.Sprintf("状態 %s（%s）の組み込みの分類", decl.Name, decl.Shape)
	case *ir.Classify:
		states, isStates := decl.SubjectStates()
		if !isStates {
			if decl.Subject != nil {
				a.errorf("RES_REQ4", t.Of.Span, "遷移の宛先にできるのは状態を対象にした classify だけで、%s は%s", decl.Name, classifyKindName(decl))
			}
			return // 対象が決まっていない分類（CLS_REQ3 などで報告済み）には重ねて報告しない
		}
		for _, c := range decl.Cases {
			cases = append(cases, c.Name)
		}
		writes = append([]string(nil), states...)
		what = "classify " + decl.Name + " "
	default:
		return
	}
	target := ir.TransitionTarget{Of: r.sym.fqn}
	target.From = a.lowerCaseSet(r.sym, t.From, cases, what, "前")
	target.To = a.lowerCaseSet(r.sym, t.To, cases, what, "後")
	e.Target = target
	e.Writes = writes
}

// lowerCaseSet は遷移の前後のケース集合（STATE_REQ4）。IR には書かれた順・書かれたまま載せる。
func (a *analyzer) lowerCaseSet(of *symbol, cs *ast.CaseSet, known []string, what, side string) ir.CaseSet {
	if cs == nil {
		return ir.Cases()
	}
	if cs.Any {
		return ir.AnyCase()
	}
	seen := map[string]bool{}
	out := make([]string, 0, len(cs.Cases))
	for _, c := range cs.Cases {
		out = append(out, c.Name)
		switch {
		case !contains(known, c.Name):
			a.errorf("STATE_REQ4", c.Span, "遷移の%sのケース %s は、%sのケースではない（%s）", side, c.Name, what, strings.Join(known, " / "))
		case seen[c.Name]:
			a.errorf("STATE_REQ4", c.Span, "遷移の%sのケースに %s が二度ある", side, c.Name)
		default:
			if span, ok := classifyCaseSpan(of, c.Name); ok {
				a.addRef(c.Span, Target{Kind: TargetCase, Decl: of.fqn, Name: c.Name, Span: span})
			}
		}
		seen[c.Name] = true
	}
	return ir.Cases(out...)
}

func operationOf(op ast.StateOp) ir.Operation {
	switch op {
	case ast.Post:
		return ir.OpPost
	case ast.Put:
		return ir.OpPut
	}
	return ir.OpDelete
}

// lowerClassify は classify（CLS_REQ1 / CLS_REQ2 / CLS_REQ5〜CLS_REQ8）。
func (a *analyzer) lowerClassify(s *symbol, d *ast.ClassifyDecl, sc *scope) building {
	b := a.base(s, d.Doc, d.Span, docContext{})
	c := &ir.Classify{Name: b.Name, Description: b.Description, Decorators: b.Decorators, Span: b.Span, Exported: d.Export}
	a.addSite(d.Decorators, siteClassify, sc, &c.Decorators)
	excSeen := map[string]string{}
	if d.Never {
		c.Subject = ir.TypeSubject{Type: ir.Never()}
	} else if d.Exception {
		c.Subject = ir.ExceptionSubject{}
	} else {
		c.Subject = a.lowerClassifySubject(s, d.Of, sc)
	}
	seen := map[string]bool{}
	rest := restCases{wrote: map[string]bool{}}
	var decorated []*ast.ClassifyCase
	for _, cs := range d.Cases {
		if cs == nil {
			continue
		}
		if seen[cs.Name.Name] {
			a.errorf("CLS_REQ1", cs.Name.Span, "classify %s にケース %s が二度ある", s.fqn, cs.Name.Name)
			continue
		}
		seen[cs.Name.Name] = true
		a.checkCaseName(s, cs.Name)
		cc := ir.ClassifyCase{Name: cs.Name.Name, Span: a.irSpan(cs.Span)}
		if cs.Doc != nil {
			cc.Description = a.lowerDoc(cs.Doc, docContext{ns: sc.ns, span: cs.Name.Span})
		}
		if d.Never {
			if len(cs.As) > 0 && cs.As[0] != nil {
				a.errorf("CLS_REQ9", cs.As[0].Span, "classify %s は、対象のない分類（of never）なので、ケース %s に as は書けない（ケースは、名前だけ）", s.fqn, cs.Name.Name)
			}
		} else if d.Exception {
			a.lowerExceptionCase(s, cs, &cc, sc, excSeen, &rest)
		} else {
			cc.As = a.lowerCaseTypings(s, c, cs, sc, &rest)
		}
		c.Cases = append(c.Cases, cc)
		decorated = append(decorated, cs)
	}
	if len(c.Cases) == 0 {
		a.errorf("CLS_REQ2", s.nameSpan, "classify %s にケースが一つもない", s.fqn)
	}
	if d.Never {
		c.DecidedBy = ir.DecidedNone
	} else if d.Exception {
		c.DecidedBy = ir.DecidedType
	} else {
		a.lowerNoneCase(s, c, &rest)
		a.lowerElseCase(s, c, &rest)
		c.DecidedBy = a.decidedBy(c)
		if c.DecidedBy == ir.DecidedType {
			a.checkDisjointCases(s, c, decorated)
		}
	}
	// ケースの前のデコレータ。c.Cases はもう伸びないので要素を指せる
	for i, cs := range decorated {
		if site := a.addSite(cs.Decorators, siteCase, sc, &c.Cases[i].Decorators); site != nil {
			site.caseOf = c
		}
	}
	return c
}

// checkDisjointCases は CLS_REQ12（型で決まる分類の、前のケースと共通の値があるケース）を検査する。
// 書いた型は互いに異なるので、共通の値があるのは「値がある」ケースと、値を細かく分けるケースの組だけ。written は c.Cases と同じ並び。
func (a *analyzer) checkDisjointCases(s *symbol, c *ir.Classify, written []*ast.ClassifyCase) {
	present, divided := "", ""
	for i, cs := range written {
		for _, as := range c.Cases[i].As {
			other := ""
			switch as.By {
			case ir.NarrowPresence:
				present, other = cs.Name.Name, divided
			case ir.NarrowVariant, ir.NarrowLiteral:
				divided, other = cs.Name.Name, present
			}
			if other == "" {
				continue
			}
			for _, ct := range cs.As {
				if ct != nil && ct.Type != nil {
					a.errorf("CLS_REQ12", ct.Type.NodeSpan(), "classify %s のケース %s は、前に書いたケース %s と、共通の値を持つ（型で決まる分類では、どの値も、当たるケースは一つまで。残りの値を受けるなら as else と書く）", s.fqn, cs.Name.Name, other)
					break
				}
			}
		}
	}
}

// lowerExceptionCase は例外の分類のケース（CLS_REQ10 / CLS_REQ1）。例外ユニオンは展開する。
func (a *analyzer) lowerExceptionCase(s *symbol, cs *ast.ClassifyCase, cc *ir.ClassifyCase, sc *scope, seen map[string]string, rest *restCases) {
	var typings []*ast.CaseTyping
	for _, ct := range cs.As {
		if ct != nil {
			typings = append(typings, ct)
		}
	}
	if len(typings) != 1 || !typings[0].AnyException {
		a.errorf("CLS_REQ10", cs.Name.Span, "classify %s は、例外の分類（of any exception）なので、ケース %s は、any exception as … を、ちょうど一つ持つ（%s: any exception as 例外 | 例外; か、%s: any exception as else;）", s.fqn, cs.Name.Name, cs.Name.Name, cs.Name.Name)
		return
	}
	t := typings[0]
	if t.Else {
		if rest.said {
			a.errorf("CLS_REQ1", t.ElseSpan, "classify %s に、残りのケース（as else）が二つ以上ある（残りは一つ。plugins/language/spec/check.hozo「残りのケース」）", s.fqn)
			return
		}
		rest.said = true
		yes := true
		cc.Rest = &yes
		return
	}
	for _, n := range t.Exceptions {
		r, ok := a.resolve(n, sc, acThrowsPos)
		if !ok || r.kind == rDecoParam {
			continue
		}
		for _, x := range a.expandSet(r, kindException, n.Span) {
			if prev, dup := seen[x]; dup {
				a.errorf("CLS_REQ10", n.Span, "classify %s のケース %s: 例外 %s は、もう、ケース %s にある（同じ例外は、二つのケースに書けない）", s.fqn, cs.Name.Name, x, prev)
				continue
			}
			seen[x] = cs.Name.Name
			cc.Exceptions = append(cc.Exceptions, x)
		}
	}
}

// restCases は classify 内の as else / as none の収集状態。
type restCases struct {
	said bool
	// wrote は as else を書いたケース名（誤りも含め CLS_REQ7 の比較対象から除く）。
	wrote map[string]bool
	first *elseTyping
	// broken はいずれかのケースの as に誤りがあったか（CLS_REQ7 / CLS_REQ8 の重複報告を抑止する）。
	broken bool
	none   *elseTyping
}

// presenceOnly は skip 以外の全ケースが T? を T に絞る as を持つか。
func presenceOnly(c *ir.Classify, subjectType ir.Type, skip map[string]bool) (ok bool, reason string) {
	if _, isStates := c.SubjectStates(); isStates {
		return false, "状態の分類"
	}
	if _, isOptional := subjectType.(ir.OptionalType); !isOptional {
		return false, fmt.Sprintf("対象の型 %s は、値がないことのある型（T?）ではない", typeName(subjectType))
	}
	n := 0
	for _, cs := range c.Cases {
		if skip[cs.Name] {
			continue
		}
		n++
		if len(cs.As) != 1 || cs.As[0].By != ir.NarrowPresence {
			return false, fmt.Sprintf("ケース %s が、対象を、値のある型に絞る as（T? as T）を持たない", cs.Name)
		}
	}
	if n == 0 {
		return false, "ほかに、ケースが一つもない"
	}
	return true, ""
}

// lowerNoneCase は `対象 as none` を検証して as に足す（CLS_REQ8）。
func (a *analyzer) lowerNoneCase(s *symbol, c *ir.Classify, rest *restCases) {
	e := rest.none
	if e == nil || rest.broken || e.subjectType == nil {
		return
	}
	if ok, reason := presenceOnly(c, e.subjectType, rest.wrote); !ok {
		a.errorf("CLS_REQ8", e.elseSpan, "classify %s のケース %s: ない側のケース（as none）を書けるのは、値の分類か op の分類で、対象の型が T?、ほかのケースが、どれも T? as T のとき。%s（plugins/language/spec/check.hozo「ない側のケース」）",
			s.fqn, e.name, reason)
		rest.none = nil
		return
	}
	if cc := c.Case(e.name); cc != nil {
		cc.As = append(cc.As, ir.CaseTyping{State: ir.Opt(e.state), Type: e.subjectType, By: ir.NarrowNone, Span: a.irSpan(e.span)})
		c.Absent = ir.Opt(e.name)
	}
}

type elseTyping struct {
	name        string
	state       string
	subjectType ir.Type
	span        source.Span // as else の全体
	elseSpan    source.Span // else
}

// lowerElseCase は `対象 as else` を検証して as に足す（CLS_REQ7）。
func (a *analyzer) lowerElseCase(s *symbol, c *ir.Classify, rest *restCases) {
	e := rest.first
	if e == nil || rest.broken || e.subjectType == nil {
		return
	}
	fail := func(format string, args ...any) {
		a.errorf("CLS_REQ7", e.elseSpan, "classify %s のケース %s: 残りのケース（as else）を書けるのは、残りが型で決まるときだけ。%s（plugins/language/spec/check.hozo「残りのケース」）",
			s.fqn, e.name, fmt.Sprintf(format, args...))
	}
	if rest.none != nil {
		fail("ない側のケース %s（as none）があるので、残りがない", rest.none.name)
		return
	}
	// 対象が T? で他ケースがすべて T? as T なら、残りは値がない側（述語で決まる分類でも書ける）
	if ok, _ := presenceOnly(c, e.subjectType, rest.wrote); ok {
		if cc := c.Case(e.name); cc != nil {
			cc.As = append(cc.As, ir.CaseTyping{State: ir.Opt(e.state), Type: e.subjectType, By: ir.NarrowElse, Span: a.irSpan(e.span)})
			c.Absent = ir.Opt(e.name)
		}
		return
	}
	if states, isStates := c.SubjectStates(); isStates && len(states) != 1 {
		fail("対象が二つ以上の状態の分類には書けない")
		return
	}
	var types []ir.Type
	var names []string
	var by ir.NarrowBy
	for _, cs := range c.Cases {
		if rest.wrote[cs.Name] {
			continue
		}
		var as *ir.CaseTyping
		for i := range cs.As {
			if ir.Val(cs.As[i].State) == e.state {
				as = &cs.As[i]
			}
		}
		if as == nil {
			fail("ケース %s は as を持たない（述語のケース）", cs.Name)
			return
		}
		if as.By == ir.NarrowPredicate {
			fail("ケース %s の as は、述語の要る絞り込み（型からは決まらない）", cs.Name)
			return
		}
		for i, t := range types {
			if ir.TypeEqual(t, as.Type) {
				fail("ケース %s と %s が同じ型 %s を書いている（述語のケース）", names[i], cs.Name, typeName(as.Type))
				return
			}
		}
		types, names, by = append(types, as.Type), append(names, cs.Name), as.By
	}
	if len(types) == 0 {
		fail("ほかに、型を書いたケースが一つもない")
		return
	}
	typ := e.subjectType
	absent := by == ir.NarrowPresence
	if by == ir.NarrowLiteral {
		// literal で true と false の両方を書いていれば、残りは「値がない」だけ（T? でなければ残りなし）
		_, optional := e.subjectType.(ir.OptionalType)
		if len(types) == 2 {
			if !optional {
				fail("ほかのケースが true と false の両方を書いていて、残りがない")
				return
			}
			absent = true
		}
	}
	// 省略可能な union は、アームをすべて覆っても、値がない側が残る
	if _, optional := e.subjectType.(ir.OptionalType); by == ir.NarrowVariant && !optional {
		remaining := a.remainingArms(e.subjectType, types)
		if len(remaining) == 0 {
			fail("ほかのケースが union のすべてのアームの型を覆っていて、残りのアームがない")
			return
		}
		if len(remaining) == 1 && remaining[0].Type != nil {
			typ = remaining[0].Type
		}
	}
	if cc := c.Case(e.name); cc != nil {
		cc.As = append(cc.As, ir.CaseTyping{State: ir.Opt(e.state), Type: typ, By: ir.NarrowElse, Span: a.irSpan(e.span)})
		if absent {
			// 単一状態の分類や true/false 両方を書いた literal 分類の残りは値がない側
			c.Absent = ir.Opt(e.name)
		}
	}
}

func (a *analyzer) remainingArms(u ir.Type, types []ir.Type) []ir.UnionArm {
	un := a.unionArms(u)
	if un == nil {
		return nil
	}
	var out []ir.UnionArm
	for _, arm := range un.Arms {
		named := false
		for _, t := range types {
			if arm.Type != nil && ir.TypeEqual(arm.Type, t) {
				named = true
			}
		}
		if !named {
			out = append(out, arm)
		}
	}
	return out
}

func classifyKindName(c *ir.Classify) string {
	switch c.Subject.(type) {
	case ir.OpSubject:
		return "op の分類"
	case ir.StatesSubject:
		return "状態の分類"
	case ir.ExceptionSubject:
		return "例外の分類"
	}
	return "値の分類"
}

// lowerCaseTypings はケースの `対象 as T` を下ろす（CLS_REQ1 / CLS_REQ5 / CLS_REQ6）。as else と as none は rest に溜めて後段で確定する。
func (a *analyzer) lowerCaseTypings(s *symbol, c *ir.Classify, cs *ast.ClassifyCase, sc *scope, rest *restCases) []ir.CaseTyping {
	var out []ir.CaseTyping
	seen := map[string]bool{}
	for _, ct := range cs.As {
		if ct == nil {
			continue
		}
		if ct.AnyException {
			a.errorf("CLS_REQ10", ct.Span, "classify %s は、例外の分類ではないので、ケース %s に any exception as … は書けない（例外の分類は classify … of any exception）", s.fqn, cs.Name.Name)
			rest.broken = true
			continue
		}
		if ct.Else || ct.None {
			rest.wrote[cs.Name.Name] = true
		}
		var t ir.Type
		tok := true
		if !ct.Else && !ct.None {
			t, tok = a.lowerType(ct.Type, sc)
		}
		if c.Subject == nil {
			continue
		}
		state, subjectType, ok := a.caseTypingSubject(s, c, ct, sc)
		if !ok {
			rest.broken = true
			continue
		}
		if seen[state] {
			a.errorf("CLS_REQ5", ct.Subject.NodeSpan(), "classify %s のケース %s に、対象 %s の as が二度ある", s.fqn, cs.Name.Name, a.text(ct.Subject.NodeSpan()))
			rest.broken = true
			continue
		}
		seen[state] = true
		if ct.Else {
			if rest.said {
				a.errorf("CLS_REQ1", ct.ElseSpan, "classify %s に、残りのケース（as else）が二つ以上ある（残りは一つ。plugins/language/spec/check.hozo「残りのケース」）", s.fqn)
				continue
			}
			rest.said = true
			rest.first = &elseTyping{name: cs.Name.Name, state: state, subjectType: subjectType, span: ct.Span, elseSpan: ct.ElseSpan}
			continue
		}
		if ct.None {
			if rest.none != nil {
				a.errorf("CLS_REQ1", ct.NoneSpan, "classify %s に、ない側のケース（as none）が二つ以上ある（ない側は一つ。plugins/language/spec/check.hozo「ない側のケース」）", s.fqn)
				continue
			}
			rest.none = &elseTyping{name: cs.Name.Name, state: state, subjectType: subjectType, span: ct.Span, elseSpan: ct.NoneSpan}
			continue
		}
		if !tok || subjectType == nil {
			rest.broken = rest.broken || !tok
			continue
		}
		if !a.narrowable(subjectType, t) {
			a.errorf("CLS_REQ6", ct.Type.NodeSpan(), "classify %s のケース %s: 対象の型 %s を %s には絞り込めない（絞り込めるのは、対象の型に渡せる型か、対象の union のアームの型。plugins/language/spec/types.hozo「絞り込める型」）", s.fqn, cs.Name.Name, typeName(subjectType), typeName(t))
			rest.broken = true
			continue
		}
		if lt, isLiteral := t.(ir.LiteralType); isLiteral && !a.literalNarrowing(subjectType, lt) && !a.armOf(stripOptional(subjectType), t) {
			a.errorf("CLS_REQ11", ct.Type.NodeSpan(), "classify %s のケース %s: 対象の型 %s は、リテラルの型 %s では、分けられない（リテラルの型で分類できるのは、対象が boolean か、リテラルの型をアームに持つ union のときだけ。plugins/language/spec/check.hozo「ケースの型」）", s.fqn, cs.Name.Name, typeName(subjectType), typeName(t))
			rest.broken = true
			continue
		}
		out = append(out, ir.CaseTyping{State: ir.Opt(state), Type: t, By: a.narrowBy(subjectType, t), Span: a.irSpan(ct.Span)})
	}
	return out
}

func (a *analyzer) literalNarrowing(s ir.Type, t ir.LiteralType) bool {
	c, isCore := stripOptional(s).(ir.CoreType)
	_, isBool := t.Literal.(ir.BooleanLiteral)
	return isCore && c.Name == ir.CoreBoolean && isBool
}

// caseTypingSubject は `X as T` の X を分類の対象と照らす（不一致は CLS_REQ5）。
func (a *analyzer) caseTypingSubject(s *symbol, c *ir.Classify, ct *ast.CaseTyping, sc *scope) (state string, subjectType ir.Type, ok bool) {
	span := ct.Subject.NodeSpan()
	notSubject := func() (string, ir.Type, bool) {
		a.errorf("CLS_REQ5", span, "classify %s のケースの as の前の %s は、この分類の対象ではない（%s）", s.fqn, a.text(span), subjectText(c))
		return "", nil, false
	}
	var named *symbol
	nt, isName := ct.Subject.(*ast.NamedType)
	if isName {
		r, found := a.peek(nt.Name, sc)
		if !found {
			a.resolve(nt.Name, sc, acState|acOp|acTypePos) // 名前が見つからないことを言う
			return "", nil, false
		}
		if r.kind == rDecl {
			named = r.sym
		}
	}
	switch subj := c.Subject.(type) {
	case ir.OpSubject:
		if named == nil || named.kind != kindOp || named.fqn != subj.Op {
			return notSubject()
		}
		a.resolve(nt.Name, sc, acOp) // 参照を記録する
		return "", subj.Type, true
	case ir.StatesSubject:
		if named == nil || named.kind != kindState || !contains(subj.States, named.fqn) {
			return notSubject()
		}
		a.resolve(nt.Name, sc, acState)
		st, _ := a.lower(named).(*ir.State)
		if st == nil {
			return named.fqn, nil, true
		}
		return named.fqn, st.Type, true
	case ir.TypeSubject:
		if named != nil && symAccept(named)&acTypePos == 0 {
			return notSubject()
		}
		t, tok := a.lowerType(ct.Subject, sc)
		if !tok {
			return "", nil, false
		}
		if !ir.TypeEqual(t, subj.Type) {
			return notSubject()
		}
		return "", subj.Type, true
	}
	return "", nil, false
}

func subjectText(c *ir.Classify) string {
	switch subj := c.Subject.(type) {
	case ir.OpSubject:
		return "対象は op " + subj.Op
	case ir.StatesSubject:
		return "対象は状態 " + join(subj.States)
	case ir.TypeSubject:
		return "対象は型 " + typeName(subj.Type)
	}
	return "対象が決まっていない"
}

// narrowable は対象の型 S を T に絞り込めるか（代入可能、または非 optional 部が arms union で T がそのアーム型）。
func (a *analyzer) narrowable(s, t ir.Type) bool {
	if a.assignType(t, s) {
		return true
	}
	return a.armOf(stripOptional(s), t)
}

func (a *analyzer) unionArms(t ir.Type) *ir.Union {
	r, ok := t.(ir.RefType)
	if !ok {
		return nil
	}
	sym := a.syms[r.Target]
	if sym == nil || sym.kind != kindUnion {
		return nil
	}
	un, ok := a.lower(sym).(*ir.Union)
	if !ok || un.Variant != ir.UnionArms {
		return nil
	}
	return un
}

func (a *analyzer) armOf(u, t ir.Type) bool {
	un := a.unionArms(u)
	if un == nil {
		return false
	}
	for _, arm := range un.Arms {
		if arm.Type != nil && ir.TypeEqual(arm.Type, t) {
			return true
		}
	}
	return false
}

func (a *analyzer) narrowBy(s, t ir.Type) ir.NarrowBy {
	if o, ok := s.(ir.OptionalType); ok && ir.TypeEqual(o.Of, t) {
		return ir.NarrowPresence
	}
	if a.armOf(s, t) {
		return ir.NarrowVariant
	}
	if lt, ok := t.(ir.LiteralType); ok {
		if a.literalNarrowing(s, lt) {
			return ir.NarrowLiteral
		}
		if a.armOf(stripOptional(s), t) {
			return ir.NarrowVariant // 省略可能な union の対象で、リテラルの型のアーム（CLS_REQ11 を通ったもの）
		}
	}
	return ir.NarrowPredicate
}

// decidedBy は対象が単一で全ケースが異なる型ベースの絞り込みを持つなら type、それ以外は predicate。
func (a *analyzer) decidedBy(c *ir.Classify) ir.DecidedBy {
	state := ""
	var subjectType ir.Type
	switch subj := c.Subject.(type) {
	case ir.TypeSubject:
		subjectType = subj.Type
	case ir.OpSubject:
		subjectType = subj.Type
	case ir.StatesSubject:
		if len(subj.States) != 1 {
			return ir.DecidedPredicate
		}
		state = subj.States[0]
		if sym := a.syms[state]; sym != nil {
			if st, ok := a.lower(sym).(*ir.State); ok {
				subjectType = st.Type
			}
		}
	default:
		return ir.DecidedPredicate
	}
	if len(c.Cases) == 0 || subjectType == nil {
		return ir.DecidedPredicate
	}
	var types []ir.Type
	for _, cs := range c.Cases {
		var as *ir.CaseTyping
		for i := range cs.As {
			if ir.Val(cs.As[i].State) == state {
				as = &cs.As[i]
			}
		}
		if as == nil || as.By == ir.NarrowPredicate {
			return ir.DecidedPredicate
		}
		if as.By == ir.NarrowElse || as.By == ir.NarrowNone {
			continue
		}
		for _, t := range types {
			if ir.TypeEqual(t, as.Type) {
				return ir.DecidedPredicate
			}
		}
		types = append(types, as.Type)
	}
	return ir.DecidedType
}

// subjectKind は classify の対象が指す種類。
type subjectKind int

const (
	subjectType subjectKind = iota
	subjectState
	subjectStateClassify
	subjectOp
	subjectUnresolved
)

// lowerClassifySubject は classify の対象を下ろす（CLS_REQ3 / CLS_REQ4）。
func (a *analyzer) lowerClassifySubject(s *symbol, of []ast.Type, sc *scope) ir.ClassifySubject {
	if len(of) == 0 {
		return nil
	}
	kinds := make([]subjectKind, len(of))
	syms := make([]*symbol, len(of))
	states := 0
	for i, t := range of {
		kinds[i], syms[i] = a.subjectKindOf(t, sc)
		if kinds[i] == subjectState {
			states++
		}
	}
	if len(of) == 1 {
		switch kinds[0] {
		case subjectType, subjectUnresolved:
			if t, ok := a.lowerType(of[0], sc); ok {
				if isUnknown(stripOptional(t)) {
					a.errorf("TYPE_REQ20", of[0].NodeSpan(), "分類 %s の対象に、unknown は書けない（形を知らない値は、分類できない）", s.fqn)
				}
				a.rejectAmbient(t, of[0], "分類 "+s.fqn+" の対象")
				return ir.TypeSubject{Type: t}
			}
			return nil
		case subjectOp:
			return a.lowerOpSubject(s, of[0].(*ast.NamedType), sc)
		}
	}
	ok := true
	seen := map[string]bool{}
	var fqns []string
	for i, t := range of {
		span := t.NodeSpan()
		switch kinds[i] {
		case subjectUnresolved:
			// 名前が見つからないことを先に報告する（状態か型かは決まらない）
			a.resolve(t.(*ast.NamedType).Name, sc, acState|acTypePos)
			ok = false
		case subjectStateClassify:
			a.errorf("CLS_REQ3", span, "classify %s の対象 %s は状態の分類（対象にできるのは宣言した名前空間の基底の状態だけ。plugins/language/spec/check.hozo「状態の形」）", s.fqn, syms[i].fqn)
			ok = false
		case subjectType, subjectOp:
			what := "型"
			if kinds[i] == subjectOp {
				what = "op"
			}
			if states > 0 {
				a.errorf("CLS_REQ3", span, "classify %s の対象に%sと状態が混ざっている（%s は状態ではない）", s.fqn, what, a.text(span))
			} else {
				a.errorf("CLS_REQ3", span, "classify %s の対象が二つ以上あるのに、%s は状態ではない（値の分類の対象は型一つ、op の分類の対象は op 一つ）", s.fqn, a.text(span))
			}
			ok = false
		case subjectState:
			nt := t.(*ast.NamedType)
			r, rok := a.resolve(nt.Name, sc, acState) // 参照を記録する
			if !rok {
				ok = false
				continue
			}
			if r.sym.ns != s.ns {
				a.errorf("CLS_REQ3", span, "classify %s の対象 %s は別の名前空間の状態（対象にできるのは宣言した名前空間 %s の基底の状態だけ）", s.fqn, r.sym.fqn, nsName(s.ns))
				ok = false
				continue
			}
			if seen[r.sym.fqn] {
				a.errorf("CLS_REQ3", span, "classify %s の対象に状態 %s が二度ある", s.fqn, r.sym.fqn)
				continue
			}
			seen[r.sym.fqn] = true
			fqns = append(fqns, r.sym.fqn)
		}
	}
	if !ok || len(fqns) == 0 {
		return nil
	}
	return ir.StatesSubject{States: fqns}
}

// lowerOpSubject は op の分類の対象（どの名前空間でも export 不要。値を返さない op は CLS_REQ4）。
// 戻り値の型は AST から直接読む（op の型がこの分類で絞り込んだ型を使っていても循環しないようにするため）。
func (a *analyzer) lowerOpSubject(s *symbol, nt *ast.NamedType, sc *scope) ir.ClassifySubject {
	r, ok := a.resolve(nt.Name, sc, acOp)
	if !ok {
		return nil
	}
	od, isOp := r.sym.node.(*ast.OpDecl)
	if !isOp {
		return nil
	}
	if od.Return == nil || od.Return.Void || od.Return.Never {
		a.errorf("CLS_REQ4", nt.Name.Span, "classify %s の対象の op %s は値を返さない（分類できるのは、その op が返した値）", s.fqn, r.sym.fqn)
		return nil
	}
	if op, lowered := a.lower(r.sym).(*ir.Op); lowered {
		if op.Returns == nil {
			return nil // 戻り値の型が解決できなかった（RES_REQ* で報告済み）
		}
		return ir.OpSubject{Op: op.Name, Type: op.Returns}
	}
	// op を下ろしている途中なので、診断を重ねずに戻り値の型だけ読む
	t, ok := a.quietType(od.Return.Type, &scope{ns: r.sym.ns})
	if !ok {
		return nil
	}
	return ir.OpSubject{Op: r.sym.fqn, Type: t}
}

// quietType は診断も参照も残さずに型を下ろす（同じ型を本来の位置で報告するため）。
func (a *analyzer) quietType(t ast.Type, sc *scope) (ir.Type, bool) {
	diags, refs, pending := len(a.diags), len(a.refs), len(a.pendingCaseTypes)
	out, ok := a.lowerType(t, sc)
	a.diags, a.refs, a.pendingCaseTypes = a.diags[:diags], a.refs[:refs], a.pendingCaseTypes[:pending]
	return out, ok
}

// subjectKindOf は診断・参照を残さずに対象の種類を判別する。
func (a *analyzer) subjectKindOf(t ast.Type, sc *scope) (subjectKind, *symbol) {
	nt, ok := t.(*ast.NamedType)
	if !ok {
		return subjectType, nil
	}
	r, ok := a.peek(nt.Name, sc)
	if !ok {
		return subjectUnresolved, nil
	}
	if r.kind != rDecl {
		return subjectType, nil
	}
	switch r.sym.kind {
	case kindState:
		return subjectState, r.sym
	case kindOp:
		return subjectOp, r.sym
	case kindClassify:
		if c, ok := a.lower(r.sym).(*ir.Classify); ok {
			if _, isStates := c.SubjectStates(); isStates {
				return subjectStateClassify, r.sym
			}
		}
	}
	return subjectType, r.sym
}

// lowerOp は op の宣言部を下ろす（本体は後段で下ろす）。
func (a *analyzer) lowerOp(s *symbol, d *ast.OpDecl, sc *scope) building {
	params := map[string]*opParamInfo{}
	op := &ir.Op{Name: s.fqn, Span: a.irSpan(d.Span), Implicit: d.Implicit, Calls: []ir.Callee{}}
	if d.Extern != nil {
		op.Extern = ir.Opt(d.Extern.Value)
	}
	for _, p := range d.Params {
		if p == nil {
			continue
		}
		param := ir.OpParam{Name: p.Name.Name, Span: a.irSpan(p.Span)}
		if t, ok := a.lowerType(p.Type, sc); ok {
			param.Type = t
		}
		params[p.Name.Name] = &opParamInfo{typ: param.Type, span: p.Name.Span}
		op.Params = append(op.Params, param)
	}
	if d.Doc != nil {
		op.Description = a.lowerDoc(d.Doc, docContext{ns: s.ns, span: s.nameSpan, params: paramNames(d.Params), hasParams: true})
	}
	op.Exported = d.Export
	switch {
	case d.Return == nil || d.Return.Void:
	case d.Return.Never:
		op.Returns = ir.Never()
		a.neverOps = append(a.neverOps, &neverOp{sym: s, decl: d, op: op})
	default:
		if t, ok := a.lowerType(d.Return.Type, sc); ok {
			op.Returns = t
		}
	}
	var firstCalls *ast.CallsClause
	for _, c := range d.Clauses {
		if cc, ok := c.(*ast.CallsClause); ok && firstCalls == nil {
			firstCalls = cc
		}
	}
	for _, c := range d.Clauses {
		switch c := c.(type) {
		case *ast.EffectsClause:
			a.checkSTATE5(s, d, firstCalls, c.Span, "effects")
			op.Effects = append(op.Effects, a.lowerOpEffects(c, sc)...)
		case *ast.ReadsClause:
			a.checkSTATE5(s, d, firstCalls, c.Span, "reads")
			for _, r := range a.lowerReads(c, sc) {
				if !containsRef(op.Reads, r) {
					op.Reads = append(op.Reads, r)
				}
			}
		case *ast.ThrowsClause:
			op.Throws = append(op.Throws, a.lowerThrows(c, sc))
		case *ast.CallsClause:
			for _, callee := range a.lowerOpCalls(s, d, c, sc) {
				if !containsRef(op.Calls, callee) {
					op.Calls = append(op.Calls, callee)
				}
			}
		}
	}
	a.checkREL1(s.fqn, op.Throws, d.Span)
	if firstCalls != nil && d.Body != nil {
		a.errorf("WIRE_REQ19", keywordSpan(firstCalls.Span, "calls"), "op %s は、calls の節と本体を、両方は持てない（calls の op は、呼ぶ先だけを宣言し、中身は人が書く。本体を書くなら、calls の節を外す）", s.fqn).
			Related = []diag.Related{related(d.Body.Span, "本体")}
	}
	opScope := &scope{ns: s.ns, opParams: &opParamScope{decl: s.fqn, params: params}}
	declSite := a.addSite(d.Decorators, siteOp, opScope, &op.Decorators)
	if declSite != nil {
		declSite.op = &opSite{sym: s, decl: d, op: op}
	}
	a.callCarriers = append(a.callCarriers, &callCarrier{kind: siteOp, sym: s, decl: declSite, params: a.addParamSites(d.Params, op.Params, opScope), out: &op.Carried.Calls})
	if d.Body != nil {
		a.wirings = append(a.wirings, &wiringJob{sym: s, decl: d, op: op})
	}
	return op
}

func keywordSpan(span source.Span, word string) source.Span {
	end := span.Start + source.Offset(len(word))
	if end > span.End {
		end = span.End
	}
	return source.Span{File: span.File, Start: span.Start, End: end}
}

// checkSTATE5 は STATE_REQ5（葉の op に reads / effects は書けない）。
func (a *analyzer) checkSTATE5(s *symbol, d *ast.OpDecl, calls *ast.CallsClause, span source.Span, clause string) {
	if d.Body != nil || calls != nil || d.Extern != nil {
		return
	}
	what := "read を"
	if clause == "effects" {
		what = "効果（effect）を"
	}
	a.errorf("STATE_REQ5", span, "葉の op %s は %s の節を書けない（葉は状態に触れない。%s宣言して、配線で呼ぶ。plugins/language/spec/check.hozo「葉の op」）", s.fqn, clause, what)
}

// lowerOpCalls は op の calls 節を下ろす（RES_REQ4 / RES_REQ5 / NS_REQ4 / NS_REQ5 / STATE_REQ1 / STATE_REQ6 / WIRE_REQ20）。
func (a *analyzer) lowerOpCalls(s *symbol, d *ast.OpDecl, c *ast.CallsClause, sc *scope) []ir.Callee {
	var out []ir.Callee
	for _, n := range c.Calls {
		r, ok := a.resolve(n, sc, acCallPos)
		if !ok {
			continue
		}
		if r.kind == rStateOp {
			if direct, ok := a.directEffect(sc.ns, r, n); ok {
				out = append(out, ir.EffectCallee{Effect: direct.effect})
			}
			continue
		}
		if a.rejectImplicitCall(r.sym, n.Span, "op "+s.fqn+" の calls") {
			continue
		}
		switch r.sym.kind {
		case kindOp:
			a.checkNS5(r.sym, sc.ns, n.Span)
			a.checkWIRE20(s, d, r.sym, n.Span)
			out = append(out, ir.OpCallee{Op: r.sym.fqn})
		case kindRead:
			a.checkNS6(r.sym, sc.ns, n.Span)
			out = append(out, ir.ReadCallee{Read: r.sym.fqn})
		case kindEffect:
			a.checkNS6(r.sym, sc.ns, n.Span)
			out = append(out, ir.EffectCallee{Effect: ir.NamedEffect{Effect: r.sym.fqn}})
		}
	}
	return out
}

func isImplicit(sym *symbol) bool {
	switch d := sym.node.(type) {
	case *ast.OpDecl:
		return d.Implicit
	case *ast.ReadDecl:
		return d.Implicit
	case *ast.EffectDecl:
		return d.Implicit
	}
	return false
}

// rejectImplicitCall は RES_REQ4（implicit 関数はデコレータの implicit calls 以外から直接呼べない）。
func (a *analyzer) rejectImplicitCall(sym *symbol, span source.Span, where string) bool {
	if !isImplicit(sym) {
		return false
	}
	a.errorf("RES_REQ4", span, "%s %s は implicit の付いた関数で、%s からは呼べない（呼べるのは、デコレータの implicit calls だけ）", sym.kind, sym.fqn, where).
		Related = []diag.Related{related(sym.nameSpan, "%s %s の宣言", sym.kind, sym.fqn)}
	return true
}

// checkWIRE20 は WIRE_REQ20（@extern でない op が @extern op を呼んだ）。
func (a *analyzer) checkWIRE20(caller *symbol, d *ast.OpDecl, callee *symbol, span source.Span) {
	cd, ok := callee.node.(*ast.OpDecl)
	if !ok || cd.Extern == nil || d.Extern != nil {
		return
	}
	a.errorf("WIRE_REQ20", span, "op %s は、核の印 @extern の付いた op %s を呼べない（extern の op の中身は既存のコードにあり、Hozo は、それを渡す口を作らない。呼べるのは、extern の付いた op だけ）", caller.fqn, callee.fqn).
		Related = []diag.Related{related(callee.nameSpan, "op %s の宣言", callee.fqn)}
}

// lowerOpEffects は op の effects 節を下ろす（名前空間をまたいだ効果も書ける）。
func (a *analyzer) lowerOpEffects(c *ast.EffectsClause, sc *scope) []ir.EffectRef {
	var out []ir.EffectRef
	for _, n := range c.Effects {
		r, ok := a.resolve(n, sc, acEffectsPos)
		if !ok {
			continue
		}
		out = append(out, a.effectRefs(r, n)...)
	}
	return out
}

// effectRefs は effects 要素の解決結果を EffectRef 列にする（操作不整合は STATE_REQ1）。
func (a *analyzer) effectRefs(r resolved, n ast.QualifiedName) []ir.EffectRef {
	if r.kind == rStateOp {
		a.checkSTATE1(r.sym, r.op, n.Last().Span)
		return []ir.EffectRef{ir.DirectEffect{State: r.sym.fqn, Operation: r.op}}
	}
	return ir.NamedEffects(a.expandSet(r, kindEffect, n.Span)...)
}

func (a *analyzer) effectOwner(e ir.EffectRef) *namespace {
	fqn := ""
	switch x := e.(type) {
	case ir.NamedEffect:
		fqn = x.Effect
	case ir.DirectEffect:
		fqn = x.State
	}
	if sym := a.syms[fqn]; sym != nil {
		return sym.ns
	}
	return nil
}

// lowerReads は reads 節を下ろす（read または state。どれでもなければ RES_REQ4）。
func (a *analyzer) lowerReads(c *ast.ReadsClause, sc *scope) []ir.ReadRef {
	var out []ir.ReadRef
	for _, n := range c.Reads {
		r, ok := a.resolve(n, sc, acReadsPos)
		if !ok {
			continue
		}
		out = append(out, readRef(r.sym))
	}
	return out
}

func readRef(sym *symbol) ir.ReadRef {
	if sym.kind == kindRead {
		return ir.NamedRead{Read: sym.fqn}
	}
	return ir.DirectRead{State: sym.fqn}
}

func readRefText(r ir.ReadRef) string {
	if _, ok := r.(ir.NamedRead); ok {
		return " read " + ir.Text(r) + " "
	}
	return "状態 " + ir.Text(r) + " "
}

func containsRef[T comparable](list []T, x T) bool {
	for _, y := range list {
		if y == x {
			return true
		}
	}
	return false
}

// neverOp は never を返す op（デコレータ適用後に THROWS_REQ1 を検査する）。
type neverOp struct {
	sym  *symbol
	decl *ast.OpDecl
	op   *ir.Op
}

// checkNeverOps は THROWS_REQ1（never を返す op の条件検査）。
func (a *analyzer) checkNeverOps() {
	for _, n := range a.neverOps {
		a.checkTHROWS3(n)
	}
}

func (a *analyzer) checkTHROWS3(n *neverOp) {
	d, op, name := n.decl, n.op, n.sym.fqn
	if d.Body != nil {
		a.errorf("THROWS_REQ1", n.sym.nameSpan, "never を返す op %s は本体を持てない（決して返さない op は、例外を一つ投げる葉）", name)
	}
	var throws *ast.ThrowsClause
	for _, c := range d.Clauses {
		if tc, ok := c.(*ast.ThrowsClause); ok && throws == nil {
			throws = tc
		}
	}
	throwsSpan := n.sym.nameSpan
	if throws != nil {
		throwsSpan = throws.Span
	}
	var exceptions []string
	for _, tc := range op.Throws {
		for _, e := range tc.Exceptions {
			if !contains(exceptions, e) {
				exceptions = append(exceptions, e)
			}
		}
	}
	if len(exceptions) != 1 {
		if len(exceptions) == 0 {
			a.errorf("THROWS_REQ1", throwsSpan, "never を返す op %s は、throws に例外をちょうど一つ書く（投げる例外がない）", name)
		} else {
			a.errorf("THROWS_REQ1", throwsSpan, "never を返す op %s は、throws に例外をちょうど一つ書く（%s）", name, join(exceptions))
		}
	}
	for _, e := range exceptions {
		if sym := a.syms[e]; sym != nil {
			if ex, ok := a.lower(sym).(*ir.Exception); ok && len(ex.Params) > 0 {
				a.errorf("THROWS_REQ1", throwsSpan, "never を返す op %s の例外 %s は引数を持つ（引数を持つ例外は、配線のアームで値を渡して投げる: throw %s(…)）", name, e, e)
				break
			}
		}
	}
	if len(d.Params) > 0 && d.Params[0] != nil {
		a.errorf("THROWS_REQ1", d.Params[0].Span, "never を返す op %s は引数を持てない", name)
	}
	// 節に書いた reads / effects は葉なので STATE_REQ5 で既に弾かれる
	if carriers := a.carriers[op]; len(carriers) > 0 {
		a.errorf("THROWS_REQ1", carriers[0].span, "never を返す op %s は、reads も effects も運ぶデコレータを持てない", name)
	}
	for _, app := range op.Decorators {
		dec := a.decoratorFor(app.Decorator, siteOp)
		if dec == nil || len(dec.Catches) == 0 {
			continue
		}
		span := n.sym.nameSpan
		if ds := a.decoratorSpan(d.Decorators, app); ds != (source.Span{}) {
			span = ds
		}
		a.errorf("THROWS_REQ1", span, "never を返す op %s に、catches を持つデコレータ %s は付けられない", name, app.Decorator)
		break
	}
}

func paramNames(params []*ast.OpParam) map[string]bool {
	m := map[string]bool{}
	for _, p := range params {
		if p != nil {
			m[p.Name.Name] = true
		}
	}
	return m
}

// lowerThrows は throws の一節を下ろす（REL_REQ4）。
func (a *analyzer) lowerThrows(c *ast.ThrowsClause, sc *scope) ir.ThrowsClause {
	tc := ir.ThrowsClause{Exceptions: a.lowerExceptionRefs(c.Exceptions, sc)}
	for _, r := range c.Relations {
		if r == nil {
			continue
		}
		rel := ir.Relation{Kind: ir.Prevents}
		if r.Kind == ast.Keeps {
			rel.Kind = ir.Keeps
		}
		tc.Relations = append(tc.Relations, rel)
	}
	a.checkREL5(tc, c.Span)
	return tc
}

func (a *analyzer) lowerExceptionRefs(names []ast.QualifiedName, sc *scope) []string {
	var out []string
	for _, n := range names {
		r, ok := a.resolve(n, sc, acThrowsPos)
		if !ok {
			continue
		}
		if r.kind == rDecoParam {
			if a.checkAnyParam(sc, r.name, ir.AnyException, n.Span) {
				out = append(out, "$param:"+r.name)
			}
			continue
		}
		out = append(out, a.expandSet(r, kindException, n.Span)...)
	}
	return out
}

// checkAnyParam はデコレータの引数が `any of` か確認する（違えば RES_REQ4）。
func (a *analyzer) checkAnyParam(sc *scope, name string, of ir.AnyOf, span source.Span) bool {
	if sc.decoParams == nil {
		return false
	}
	if p, ok := sc.decoParams.types[name].(ir.AnyParam); ok && p.Of == of {
		return true
	}
	a.errorf("RES_REQ4", span, "デコレータの引数 %s は any %s ではないので、この位置では指せない", name, of)
	return false
}

// checkREL1 は REL_REQ1（throws の全節を通した例外の重複）。
func (a *analyzer) checkREL1(owner string, clauses []ir.ThrowsClause, span source.Span) {
	seen := map[string]bool{}
	for _, c := range clauses {
		for _, e := range c.Exceptions {
			if seen[e] {
				a.errorf("REL_REQ1", span, "%s の throws に例外 %s が二度ある", owner, e)
			}
			seen[e] = true
		}
	}
}

// checkREL5 は REL_REQ4（一つの ThrowsClause に prevents と keeps が混在）。
func (a *analyzer) checkREL5(c ir.ThrowsClause, span source.Span) {
	prevents, keeps := false, false
	for _, r := range c.Relations {
		if r.Kind == ir.Prevents {
			prevents = true
		} else {
			keeps = true
		}
	}
	if prevents && keeps {
		a.errorf("REL_REQ4", span, "例外 %s の throws に prevents と keeps の両方がある", join(c.Exceptions))
	}
}

func (a *analyzer) lowerBind(b pendingBind) {
	d := b.decl
	sc := &scope{ns: b.ns}
	state, ok := a.resolve(ast.QualifiedName{Span: d.Name.Span, Segments: []ast.Ident{d.Name}}, sc, acState)
	if ok && state.sym.ns != b.ns {
		a.errorf("RES_REQ4", d.Name.Span, "bind の状態 %s は現在の名前空間 %s のものでなければならない", state.sym.fqn, nsName(b.ns))
		ok = false
	}
	target, tok := a.resolve(d.Target, &scope{ns: b.ns, asNamespace: true}, acNamespace)
	if !ok || !tok {
		return
	}
	a.binds = append(a.binds, ir.Bind{
		Namespace: b.ns.fqn,
		State:     state.sym.fqn,
		Target:    ir.BindTarget{Namespace: target.ns.fqn, Deep: d.Deep},
		Span:      a.irSpan(d.Span),
	})
}

func related(span source.Span, format string, args ...any) diag.Related {
	return diag.Related{Span: span, Message: fmt.Sprintf(format, args...)}
}
