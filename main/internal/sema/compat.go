package sema

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type assignFailure string

const (
	assignOK assignFailure = ""
	// failScalar は核の型・リテラルを scalar 位置に渡した誤り（TYPE_REQ1）。
	failScalar assignFailure = "TYPE_REQ1"
	failType   assignFailure = "TYPE_REQ4"
	// failAmbiguous は union 位置で複数アームに適合する誤り（TYPE_REQ19、assignInto が報告済み）。
	failAmbiguous assignFailure = "TYPE_REQ19"
)

// assignInto は式 s を型 t に渡せるか判定し、union アームに暗黙ラップされる場合はその ArmRef を返す。
// 複数アームに適合すれば TYPE_REQ19 を報告して failAmbiguous を返す。dry == true は試行のみで診断・IR 書き込みを抑止する。
func (a *analyzer) assignInto(s exprType, t ir.Type, span source.Span, dry bool) (assignFailure, *ir.ArmRef) {
	un := a.unionArms(stripOptional(t))
	switch s.kind {
	case etUnknown, etNever, etNoValue, etNone:
		un = nil
	}
	if un == nil {
		return a.direct(s, t, dry), nil
	}
	if s.kind == etValue && (s.typ == nil || a.assignType(s.typ, t)) {
		return assignOK, nil
	}
	// union の各アームへの暗黙ラップは 1 段のみ（アーム内では再帰させない）。
	var hits []ir.UnionArm
	for _, arm := range un.Arms {
		if arm.Type != nil && a.direct(s, arm.Type, true) == assignOK {
			hits = append(hits, arm)
		}
	}
	switch len(hits) {
	case 0:
		return failType, nil
	case 1:
		if !dry {
			a.direct(s, hits[0].Type, false)
		}
		return assignOK, &ir.ArmRef{Union: stripOptional(t).(ir.RefType).Target, Arm: hits[0].Name}
	}
	if !dry {
		names := make([]string, len(hits))
		for i, h := range hits {
			names[i] = h.Name
		}
		a.errorf("TYPE_REQ19", span, "%s は、union %s のアーム %s の、どの型にも渡せて、どのアームに入るかが、決まらない", exprName(s), un.Name, strings.Join(names, "、"))
	}
	return failAmbiguous, nil
}

func (a *analyzer) direct(s exprType, t ir.Type, dry bool) assignFailure {
	if dry && s.kind == etList {
		return a.assignList(s.list, t, true)
	}
	if !dry || s.kind != etRecord {
		return a.assign(s, t)
	}
	m := a.modelOf(stripOptional(t))
	if m == nil || !a.fitRecord(s.rec, m, true) {
		return failType
	}
	return assignOK
}

// assign は union アーム暗黙ラップを除いた型適合を判定する。レコードリテラルは fitRecord で当てはめと診断を行う。
func (a *analyzer) assign(s exprType, t ir.Type) assignFailure {
	switch s.kind {
	case etUnknown:
		return assignOK
	case etNever:
		return assignOK
	case etNoValue:
		return failType
	case etNone:
		if _, ok := t.(ir.OptionalType); ok {
			return assignOK
		}
		return failType
	case etLiteral:
		return a.assignLiteral(s, t)
	case etRecord:
		return a.assignRecord(s.rec, t)
	case etList:
		return a.assignList(s.list, t, false)
	}
	if s.typ == nil || t == nil {
		return assignOK
	}
	if (isCore(s.typ) || isLiteralType(s.typ)) && a.isScalarRef(stripOptional(t)) {
		return failScalar
	}
	if a.assignType(s.typ, t) {
		return assignOK
	}
	return failType
}

func (a *analyzer) assignLiteral(s exprType, t ir.Type) assignFailure {
	target := stripOptional(t)
	if a.isScalarRef(target) {
		return failScalar
	}
	switch c := target.(type) {
	case ir.CoreType:
		if isUnknown(c) || literalAssignable(s.typ, c) {
			return assignOK
		}
	case ir.LiteralType:
		if s.lit != nil && literalFits(s.lit, c.Literal) {
			return assignOK
		}
	}
	return failType
}

// literalFits はリテラル値 v がリテラル型 want に適合するかを返す（整数リテラルは同値の小数リテラル型にも適合）。
func literalFits(v, want ir.Literal) bool {
	if ir.LiteralEqual(v, want) {
		return true
	}
	i, isInt := v.(ir.IntLiteral)
	f, isFloat := want.(ir.FloatLiteral)
	return isInt && isFloat && float64(i.Value) == f.Value
}

func literalAssignable(lit ir.Type, c ir.CoreType) bool {
	l, ok := lit.(ir.CoreType)
	if !ok {
		return false
	}
	if l.Name == ir.CoreInt {
		return c.Name == ir.CoreInt || c.Name == ir.CoreFloat
	}
	return l.Name == c.Name
}

func (a *analyzer) assignRecord(r *recordVal, t ir.Type) assignFailure {
	m := a.modelOf(stripOptional(t))
	if m == nil {
		return failType
	}
	a.fitRecord(r, m, false)
	return assignOK
}

// assignType は型 s の値を型 t の位置に渡せるかを判定する。
func (a *analyzer) assignType(s, t ir.Type) bool {
	if s == nil || t == nil {
		return false
	}
	if ir.TypeEqual(s, t) {
		return true
	}
	// unknown には optional と ambient を含む型を除く全型が入る。
	if isUnknown(t) {
		_, optional := s.(ir.OptionalType)
		return !optional && !a.holdsAmbient(s)
	}
	if o, ok := t.(ir.OptionalType); ok && a.assignType(s, o.Of) {
		return true
	}
	switch sv := s.(type) {
	case ir.LiteralType:
		switch tv := t.(type) {
		case ir.CoreType:
			return literalAssignable(ir.LiteralCore(sv.Literal), tv)
		case ir.LiteralType:
			return literalFits(sv.Literal, tv.Literal)
		}
		return false
	case ir.CaseType:
		if tv, ok := t.(ir.CaseType); ok && tv.Classify == sv.Classify && ir.TypeEqual(sv.Of, tv.Of) && subset(sv.Cases, tv.Cases) {
			return true
		}
		return a.assignType(sv.Of, t)
	case ir.OptionalType:
		tv, ok := t.(ir.OptionalType)
		return ok && a.assignType(sv.Of, tv.Of)
	case ir.ArrayType:
		tv, ok := t.(ir.ArrayType)
		return ok && a.assignType(sv.Of, tv.Of)
	case ir.RefType:
		// scalar は 1 段ずつ継承元へ渡せる（model は継承関係があっても別 model へは渡せない）。
		// 循環・未解決の通常 scalar は渡せないが、ambient scalar は核の型に到達しないため extends 先へ渡せる。
		if sc := a.scalarSym(sv.Target); sc != nil && (isAmbientScalar(sc) || a.scalarBaseOf(sc) != nil) {
			if decl, ok := a.lower(sc).(*ir.Scalar); ok && decl.Base != nil {
				return a.assignType(decl.Base, t)
			}
		}
	}
	return false
}

// fitRecord はレコードリテラル r を model m に当てはめ、TYPE_REQ5 / TYPE_REQ6 と呼び出し引数外の BIND_REQ4 を検査する。
// dry == true（union アーム試行）では重複フィールドや曖昧な値を適合側に数え、本番当てはめで報告する。
func (a *analyzer) fitRecord(r *recordVal, m *ir.Model, dry bool) bool {
	if !dry {
		a.records++
		defer func() { a.records-- }()
		if a.records == 1 && a.callArgs == 0 {
			defer a.checkRequiredFields(r, m)
		}
	}
	ok := true
	seen := map[string]bool{}
	for i := range r.fields {
		f := &r.fields[i]
		if seen[f.name] {
			if !dry {
				a.errorf("TYPE_REQ6", f.span, "レコードリテラルにフィールド %s が二度ある", f.name)
				ok = false
			}
			continue
		}
		seen[f.name] = true
		mf := findField(m, f.name)
		if mf == nil {
			if !dry {
				a.errorf("TYPE_REQ5", f.span, "model %s にフィールド %s はない", m.Name, f.name)
			}
			ok = false
			continue
		}
		fail, arm := a.assignInto(f.typ, mf.Type, f.valueSpan, dry)
		if !dry && f.out != nil {
			f.out.Arm = arm
		}
		switch fail {
		case assignOK:
		case failAmbiguous:
			ok = ok && dry
		default:
			if !dry {
				a.errorf(string(fail), f.valueSpan, "フィールド %s.%s の型 %s に %s は渡せない", m.Name, f.name, typeName(mf.Type), exprName(f.typ))
			}
			ok = false
		}
	}
	return ok
}

func (a *analyzer) checkRequiredFields(r *recordVal, m *ir.Model) {
	missing := a.missingFields(nil, r, m, nil)
	if len(missing) == 0 {
		return
	}
	names := make([]string, len(missing))
	for i, p := range missing {
		names[i] = strings.Join(p, ".")
	}
	d := a.errorf("BIND_REQ4", r.span, "%s に当てはめたレコードリテラルで、必須のフィールド %s が埋まっていない", m.Name, strings.Join(names, "、"))
	d.Data = map[string]any{"missing": missing}
}

func (a *analyzer) missingFields(path []string, r *recordVal, m *ir.Model, missing [][]string) [][]string {
	for _, mf := range m.Fields {
		fpath := append(append([]string(nil), path...), mf.Name)
		var given *recordFieldVal
		for i := range r.fields {
			if r.fields[i].name == mf.Name {
				given = &r.fields[i]
				break
			}
		}
		if given == nil {
			if _, opt := mf.Type.(ir.OptionalType); !opt {
				missing = append(missing, fpath)
			}
			continue
		}
		if given.typ.kind != etRecord {
			continue
		}
		if fm := a.placedModel(given.typ, mf.Type, given.valueSpan); fm != nil {
			missing = a.missingFields(fpath, given.typ.rec, fm, missing)
		}
	}
	return missing
}

func (a *analyzer) placedModel(s exprType, t ir.Type, span source.Span) *ir.Model {
	if fail, arm := a.assignInto(s, t, span, true); fail == assignOK && arm != nil {
		for _, ua := range a.unionArms(stripOptional(t)).Arms {
			if ua.Name == arm.Arm {
				return a.modelOf(stripOptional(ua.Type))
			}
		}
		return nil
	}
	return a.modelOf(stripOptional(t))
}

type recordVal struct {
	span   source.Span
	fields []recordFieldVal
}

type recordFieldVal struct {
	name      string
	span      source.Span
	valueSpan source.Span
	typ       exprType
	out       *ir.RecordField
}

func stripOptional(t ir.Type) ir.Type {
	if o, ok := t.(ir.OptionalType); ok {
		return o.Of
	}
	return t
}

func isUnknown(t ir.Type) bool {
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreUnknown
}

func isCore(t ir.Type) bool {
	_, ok := t.(ir.CoreType)
	return ok
}

func isLiteralType(t ir.Type) bool {
	_, ok := t.(ir.LiteralType)
	return ok
}

func (a *analyzer) modelOf(t ir.Type) *ir.Model {
	r, ok := t.(ir.RefType)
	if !ok {
		return nil
	}
	return a.models[r.Target]
}

func (a *analyzer) scalarSym(fqn string) *symbol {
	s := a.syms[fqn]
	if s == nil || s.kind != kindScalar {
		return nil
	}
	return s
}

func (a *analyzer) isAmbientRef(t ir.Type) bool {
	r, ok := t.(ir.RefType)
	if !ok {
		return false
	}
	s := a.scalarSym(r.Target)
	return s != nil && isAmbientScalar(s)
}

func (a *analyzer) holdsAmbient(t ir.Type) bool {
	switch v := t.(type) {
	case ir.OptionalType:
		return a.holdsAmbient(v.Of)
	case ir.ArrayType:
		return a.holdsAmbient(v.Of)
	case ir.CaseType:
		return a.holdsAmbient(v.Of)
	}
	return a.isAmbientRef(t)
}

func (a *analyzer) isScalarRef(t ir.Type) bool {
	r, ok := t.(ir.RefType)
	return ok && a.scalarSym(r.Target) != nil
}

// scalarBaseOf は scalar の継承鎖を辿った先の核の型を返す（循環・未解決・ambient は nil）。
func (a *analyzer) scalarBaseOf(s *symbol) ir.Type {
	seen := map[string]bool{}
	for s != nil && !seen[s.fqn] {
		seen[s.fqn] = true
		sc, ok := a.lower(s).(*ir.Scalar)
		if !ok || sc.Base == nil {
			return nil
		}
		r, ok := sc.Base.(ir.RefType)
		if !ok {
			return sc.Base
		}
		s = a.scalarSym(r.Target)
	}
	return nil
}

func (a *analyzer) scalarBase(t ir.Type) ir.Type {
	if r, ok := t.(ir.RefType); ok {
		if s := a.scalarSym(r.Target); s != nil {
			return a.scalarBaseOf(s)
		}
	}
	return t
}

func subset(a, b []string) bool {
	for _, x := range a {
		if !contains(b, x) {
			return false
		}
	}
	return true
}

func contains(list []string, x string) bool {
	for _, y := range list {
		if y == x {
			return true
		}
	}
	return false
}

func failMessage(fail assignFailure, what string, got exprType, want ir.Type) string {
	if fail == failScalar {
		return fmt.Sprintf("%s: 核の型の値 %s を scalar %s の位置に渡せない（検証を通していない）", what, exprName(got), typeName(want))
	}
	return fmt.Sprintf("%s: %s に %s は渡せない", what, typeName(want), exprName(got))
}
