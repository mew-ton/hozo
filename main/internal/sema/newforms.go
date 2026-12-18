package sema

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type listVal struct {
	span  source.Span
	irs   ir.Span
	items []exprType
	spans []source.Span
	out   []ir.ListItem
}

func (a *analyzer) evalList(w *wiring, l *ast.ListLit) (exprType, ir.Atom) {
	lv := &listVal{span: l.Span, irs: a.irSpan(l.Span)}
	atom := ir.ListAtom{Items: []ir.ListItem{}, Span: lv.irs}
	for _, item := range l.Items {
		if item == nil {
			continue
		}
		t, va := a.evalAtom(w, item)
		lv.items = append(lv.items, t)
		lv.spans = append(lv.spans, item.NodeSpan())
		atom.Items = append(atom.Items, ir.ListItem{Value: va})
	}
	lv.out = atom.Items
	t := exprType{kind: etList, list: lv}
	if elem := a.listElemType(lv); elem != nil {
		t.typ = ir.ArrayType{Of: elem}
		atom.Type = t.typ
	}
	return t, atom
}

// listElemType は並びリテラルの要素群から共通の要素型を推論する（決まらなければ nil）。
func (a *analyzer) listElemType(lv *listVal) ir.Type {
	var typed, literals []exprType
	hasNone := false
	for _, t := range lv.items {
		switch t.kind {
		case etValue:
			typed = append(typed, t)
		case etList:
			if t.typ == nil {
				return nil
			}
			typed = append(typed, valueType(t.typ))
		case etLiteral:
			literals = append(literals, t)
		case etNone:
			hasNone = true
		case etUnknown:
			return nil
		default:
			return nil
		}
	}
	var elem ir.Type
	switch {
	case len(typed) > 0:
		for _, cand := range typed {
			all := true
			for _, other := range typed {
				if !a.assignType(other.typ, cand.typ) {
					all = false
					break
				}
			}
			if all {
				elem = cand.typ
				break
			}
		}
		if elem == nil {
			// 絞り込み付きでは揃わない場合、絞り込みを落とした型で再試行する。
			for _, cand := range typed {
				wide := dropNarrowing(cand.typ)
				all := true
				for _, other := range typed {
					if !a.assignType(other.typ, wide) {
						all = false
						break
					}
				}
				if all {
					elem = wide
					break
				}
			}
		}
		if elem == nil {
			return nil
		}
		if _, narrowed := elem.(ir.CaseType); narrowed {
			for _, l := range literals {
				if a.assign(l, elem) != assignOK {
					elem = uncase(elem)
					break
				}
			}
		}
		for _, l := range literals {
			if a.assign(l, elem) != assignOK {
				return nil
			}
		}
	case len(literals) > 0:
		elem = literals[0].typ
		for _, l := range literals[1:] {
			if !ir.TypeEqual(l.typ, elem) {
				return nil
			}
		}
	default:
		return nil
	}
	if hasNone {
		if _, optional := uncase(elem).(ir.OptionalType); optional {
			return uncase(elem)
		}
		return ir.Optional(elem)
	}
	return elem
}

// assignList は並びリテラルを型 t に当てはめる。dry == true のときは診断も IR への書き込みも行わない。
func (a *analyzer) assignList(lv *listVal, t ir.Type, dry bool) assignFailure {
	if isUnknown(stripOptional(t)) && lv.items != nil && a.listElemType(lv) != nil {
		if !dry {
			a.listTypes[lv.irs] = ir.ArrayType{Of: a.listElemType(lv)}
		}
		return assignOK
	}
	arr, ok := stripOptional(t).(ir.ArrayType)
	if !ok {
		return failType
	}
	for i, item := range lv.items {
		fail, arm := a.assignInto(item, arr.Of, lv.spans[i], true)
		if fail != assignOK {
			return failType
		}
		if !dry {
			_, arm = a.assignInto(item, arr.Of, lv.spans[i], false)
			lv.out[i].Arm = arm
		}
	}
	if !dry {
		a.listTypes[lv.irs] = arr
	}
	return assignOK
}

// settle は期待型のない位置での式型を確定する（要素型が決まらない並びリテラルは TYPE_REQ7）。
func (a *analyzer) settle(t exprType, span source.Span, where string) exprType {
	if t.kind != etList {
		return t
	}
	if t.typ == nil {
		a.errorf("TYPE_REQ7", span, "並びのリテラルの型が決まらない（%s）。当てはめる先のある位置に書くか、要素の型をそろえる", where)
		return unknownType()
	}
	return valueType(t.typ)
}

// evalCoalesce は `a ?? b` を評価する（TYPE_REQ22）。
func (a *analyzer) evalCoalesce(w *wiring, c *ast.Coalesce) (exprType, ir.Atom) {
	lt, la := a.evalAtom(w, c.Value)
	lt = a.settle(lt, c.Value.NodeSpan(), "?? の左")
	ft, fa := a.evalAtom(w, c.Fallback)
	out := ir.CoalesceAtom{Value: la, Fallback: fa, Span: a.irSpan(c.Span)}
	if lt.kind == etUnknown || ft.kind == etUnknown {
		return unknownType(), out
	}
	opt, isOpt := ir.Type(nil), false
	if lt.kind == etValue {
		opt, isOpt = uncase(lt.typ).(ir.OptionalType)
	}
	if !isOpt {
		a.errorf("TYPE_REQ22", c.Value.NodeSpan(), "?? の左 %s は、省略可能な型（T?）でない", exprName(lt))
		return unknownType(), out
	}
	inner := opt.(ir.OptionalType).Of
	if fail, _ := a.assignInto(ft, inner, c.Fallback.NodeSpan(), true); fail == assignOK {
		_, arm := a.assignInto(ft, inner, c.Fallback.NodeSpan(), false)
		out.Arm, out.Type = arm, inner
		return valueType(inner), out
	}
	if fail, _ := a.assignInto(ft, opt, c.Fallback.NodeSpan(), true); fail == assignOK {
		_, arm := a.assignInto(ft, opt, c.Fallback.NodeSpan(), false)
		out.Arm, out.Type = arm, opt
		return valueType(opt), out
	}
	a.errorf("TYPE_REQ22", c.Fallback.NodeSpan(), "?? の右 %s は、%s にも %s にも渡せない", exprName(ft), typeName(inner), typeName(opt))
	return unknownType(), out
}

// enumValue はリテラル型アーム `U.A` をリテラル値として評価する（非リテラルアームは RES_REQ9）。
func (a *analyzer) enumValue(r resolved, span source.Span) (exprType, ir.Atom) {
	u, _ := a.lower(r.sym).(*ir.Union)
	if u != nil {
		for _, arm := range u.Arms {
			if arm.Name != r.name {
				continue
			}
			if lt, ok := arm.Type.(ir.LiteralType); ok {
				return exprType{kind: etLiteral, typ: ir.LiteralCore(lt.Literal), lit: lt.Literal}, ir.LiteralAtom{Literal: lt.Literal, Span: a.irSpan(span)}
			}
			a.errorf("RES_REQ9", span, "union %s のアーム %s は、型がリテラルの型でないので、値として書けない（値がない）", u.Name, arm.Name)
			return unknownType(), nil
		}
	}
	return unknownType(), nil
}

// caughtField は受けた例外のフィールド参照 `e.f` を評価する（WIRE_REQ16）。
// 残余ケースを含まない例外 match/catch アーム内でのみ参照でき、全候補例外が同型の f を持つ必要がある。
func (a *analyzer) caughtField(w *wiring, at *ast.NameAtom, e *binding) (exprType, ir.Atom, string) {
	span := a.irSpan(at.Span)
	segs := segmentsOf(at.Name)
	out := ir.CaughtAtom{Name: e.name, Path: segs[1:], Exceptions: []string{}, Span: span}
	a.refs = append(a.refs, Ref{Span: at.Name.Segments[0].Span, Target: e.target})
	cands, ok := w.scope.caughtArms[e.name]
	if !ok {
		a.errorf("WIRE_REQ16", at.Span, "受けた例外 %s の値は、ここでは読めない（読めるのは、match (%s by 分類) と catch (%s by 分類) の、残りのケースを含まないアームの中だけ）", e.name, e.name, e.name)
		return unknownType(), out, ""
	}
	out.Exceptions = cands
	field := segs[1]
	var ft ir.Type
	for _, x := range cands {
		t, found := a.shapeField(x, field)
		if !found {
			a.errorf("WIRE_REQ16", at.Span, "受けた例外 %s でありうる例外 %s は、形に、フィールド %s を持たない", e.name, x, field)
			return unknownType(), out, ""
		}
		if ft != nil && !ir.TypeEqual(ft, t) {
			a.errorf("WIRE_REQ16", at.Span, "受けた例外 %s でありうる例外の、フィールド %s の型が、等しくない（%s と %s）", e.name, field, typeName(ft), typeName(t))
			return unknownType(), out, ""
		}
		ft = t
	}
	v := &valueRef{path: segs[:2], typ: valueType(ft), root: "c:" + e.name, fields: []string{field}}
	if ft == nil {
		v.typ = unknownType()
	}
	r := resolved{kind: rValue, value: v}
	var refs []Ref
	for _, seg := range at.Name.Segments[2:] {
		next, err := a.resolveField(r, seg, w.vsc, &refs)
		if err != nil {
			a.reportResolve(err)
			return unknownType(), out, ""
		}
		r = next
	}
	a.refs = append(a.refs, refs...)
	return r.value.typ, out, ""
}

func (a *analyzer) shapeField(fqn, name string) (ir.Type, bool) {
	s := a.syms[fqn]
	if s == nil {
		return nil, false
	}
	e, _ := a.lower(s).(*ir.Exception)
	if e == nil {
		return nil, false
	}
	if e.Shape != nil {
		m := a.models[*e.Shape]
		if m == nil {
			return nil, false
		}
		if f := findField(m, name); f != nil {
			return f.Type, true
		}
		return nil, false
	}
	for _, p := range e.Params {
		if p.Name == name {
			return p.Type, true
		}
	}
	return nil, false
}

// caughtCandidates はケース群が受ける展開済み例外一覧を返す。残余ケースを含む場合は false。
func caughtCandidates(c *ir.Classify, cases []string) ([]string, bool) {
	out := []string{}
	for _, k := range c.Cases {
		if !contains(cases, k.Name) {
			continue
		}
		if k.Rest != nil && *k.Rest {
			return nil, false
		}
		for _, x := range k.Exceptions {
			if !contains(out, x) {
				out = append(out, x)
			}
		}
	}
	return out, true
}

func (a *analyzer) fixLists(stmts []ir.Statement) {
	if len(a.listTypes) == 0 {
		return
	}
	for i := range stmts {
		stmts[i] = a.fixStmt(stmts[i])
	}
}

func (a *analyzer) fixStmt(s ir.Statement) ir.Statement {
	switch x := s.(type) {
	case ir.ValStmt:
		if x.Expr != nil {
			x.Expr = a.fixExpr(x.Expr)
		}
		return x
	case ir.AssignStmt:
		x.Expr = a.fixExpr(x.Expr)
		return x
	case ir.CollectStmt:
		x.Expr = a.fixExpr(x.Expr)
		return x
	case ir.ReturnStmt:
		x.Expr = a.fixExpr(x.Expr)
		return x
	case ir.CallStmt:
		a.fixCall(&x.Call)
		return x
	case ir.MatchStmt:
		a.fixMatch(&x.Match)
		return x
	case ir.DisjointStmt:
		for i := range x.Arms {
			a.fixLists(x.Arms[i].Statements)
		}
		return x
	case ir.ForStmt:
		x.Of = a.fixAtom(x.Of)
		a.fixLists(x.Body)
		return x
	case ir.TryStmt:
		a.fixLists(x.Body)
		a.fixLists(x.Catch.Body)
		return x
	case ir.ThrowStmt:
		for i := range x.Throw.Args {
			x.Throw.Args[i].Value = a.fixAtom(x.Throw.Args[i].Value)
		}
		return x
	}
	return s
}

func (a *analyzer) fixExpr(e ir.Expr) ir.Expr {
	switch x := e.(type) {
	case ir.CallExpr:
		a.fixCall(&x.Call)
		return x
	case ir.MatchExpr:
		a.fixMatch(&x.Match)
		return x
	case ir.AtomExpr:
		x.Atom = a.fixAtom(x.Atom)
		return x
	}
	return e
}

func (a *analyzer) fixCall(c *ir.Call) {
	for i := range c.Args {
		c.Args[i].Value = a.fixAtom(c.Args[i].Value)
	}
}

func (a *analyzer) fixMatch(m *ir.Match) {
	if v, ok := m.Subject.(ir.ValueSubject); ok {
		v.Atom = a.fixAtom(v.Atom)
		m.Subject = v
	}
	for i := range m.Arms {
		switch b := m.Arms[i].Body.(type) {
		case ir.CallExpr:
			a.fixCall(&b.Call)
			m.Arms[i].Body = b
		case ir.AtomExpr:
			b.Atom = a.fixAtom(b.Atom)
			m.Arms[i].Body = b
		case ir.ThrowBody:
			for j := range b.Args {
				b.Args[j].Value = a.fixAtom(b.Args[j].Value)
			}
			m.Arms[i].Body = b
		}
	}
}

func (a *analyzer) fixAtom(at ir.Atom) ir.Atom {
	switch x := at.(type) {
	case ir.ListAtom:
		if t, ok := a.listTypes[x.Span]; ok {
			x.Type = t
		}
		for i := range x.Items {
			x.Items[i].Value = a.fixAtom(x.Items[i].Value)
		}
		return x
	case ir.RecordAtom:
		for i := range x.Fields {
			x.Fields[i].Value = a.fixAtom(x.Fields[i].Value)
		}
		return x
	case ir.CoalesceAtom:
		x.Value = a.fixAtom(x.Value)
		x.Fallback = a.fixAtom(x.Fallback)
		return x
	}
	return at
}

func describeCands(xs []string) string { return strings.Join(xs, "、") }

var _ = fmt.Sprintf

// matchIntoUnion は期待型が union のときに各アームを個別に当てはめ、入ったアーム名を outArms に記録する。
func (a *analyzer) matchIntoUnion(arms []armResult, ret *returnContext, outArms []ir.MatchArm) (exprType, bool) {
	if ret == nil || ret.returns == nil || ir.IsNever(ret.returns) || len(arms) != len(outArms) {
		return exprType{}, false
	}
	p := stripOptional(ret.returns)
	if a.unionArms(p) == nil {
		return exprType{}, false
	}
	code := ret.code
	if code == "" {
		code = "TYPE_REQ3"
	}
	hasNone := false
	for i, arm := range arms {
		switch arm.typ.kind {
		case etNever, etUnknown, etNoValue:
			continue
		case etNone:
			hasNone = true
			if _, opt := ret.returns.(ir.OptionalType); !opt {
				a.errorf(code, arm.span, "アームの値 none は、%s に渡せない", typeName(ret.returns))
			}
			continue
		}
		fail, into := a.assignInto(arm.typ, p, arm.span, false)
		switch fail {
		case assignOK:
			outArms[i].Arm = into
		case failAmbiguous:
		default:
			a.errorf(code, arm.span, "アームの値 %s は、%s に渡せない", exprName(arm.typ), typeName(p))
		}
	}
	if hasNone {
		return valueType(ret.returns), true
	}
	return valueType(p), true
}
