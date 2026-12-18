package sema

import (
	"time"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type exprKind int

const (
	// etUnknown は解決失敗した式。連鎖診断を防ぐためどの位置にも渡せる扱いにする。
	etUnknown exprKind = iota
	etValue
	etNoValue // void の呼び出し
	etNone
	etLiteral // typ は核の型、lit はリテラル値
	etRecord  // 当てはめ先が決まるまで型未定
	etList    // typ は要素から推論した型（未定なら nil）
	etNever   // never 呼び出し・throw・全アーム非復帰の match
)

type exprType struct {
	kind exprKind
	typ  ir.Type
	rec  *recordVal
	list *listVal
	lit  ir.Literal
}

func unknownType() exprType { return exprType{kind: etUnknown} }

func valueType(t ir.Type) exprType {
	if t == nil {
		return unknownType()
	}
	return exprType{kind: etValue, typ: t}
}
func noValue() exprType   { return exprType{kind: etNoValue} }
func noneType() exprType  { return exprType{kind: etNone} }
func neverType() exprType { return exprType{kind: etNever} }

func callType(returns ir.Type) exprType {
	switch {
	case returns == nil:
		return noValue()
	case ir.IsNever(returns):
		return neverType()
	}
	return valueType(returns)
}

func literalType(k ast.LiteralKind, lit ir.Literal) exprType {
	return exprType{kind: etLiteral, typ: literalCore(k), lit: lit}
}

func literalCore(k ast.LiteralKind) ir.Type {
	switch k {
	case ast.StringLit:
		return ir.String()
	case ast.IntLit:
		return ir.Int()
	case ast.FloatLit:
		return ir.Float()
	case ast.BoolLit:
		return ir.Boolean()
	case ast.DurationLit:
		return ir.Duration()
	}
	return nil
}

func typeName(t ir.Type) string {
	if t == nil {
		return "void"
	}
	return ir.Text(t)
}

func exprName(e exprType) string {
	switch e.kind {
	case etValue:
		return typeName(e.typ)
	case etNoValue:
		return "値がない"
	case etNone:
		return "none"
	case etLiteral:
		return typeName(e.typ) + " のリテラル"
	case etRecord:
		return "レコードリテラル"
	case etList:
		if e.typ != nil {
			return typeName(e.typ) + " の並びのリテラル"
		}
		return "並びのリテラル"
	case etNever:
		return "返らない"
	}
	return "不明"
}

func findField(m *ir.Model, name string) *ir.Field {
	for i := range m.Fields {
		if m.Fields[i].Name == name {
			return &m.Fields[i]
		}
	}
	return nil
}

func (a *analyzer) lowerLiteral(l *ast.Literal) ir.Literal {
	a.checkLiteralRange(l)
	switch l.Kind {
	case ast.StringLit:
		return ir.StringLiteral{Value: l.Str}
	case ast.IntLit:
		return ir.IntLiteral{Value: l.Int}
	case ast.FloatLit:
		return ir.FloatLiteral{Value: l.Float}
	case ast.BoolLit:
		return ir.BooleanLiteral{Value: l.Bool}
	case ast.DurationLit:
		return ir.DurationLiteral{Value: int64(durationOf(l.Duration))}
	}
	return nil
}

func (a *analyzer) lowerType(t ast.Type, sc *scope) (ir.Type, bool) {
	switch t := t.(type) {
	case nil:
		return nil, false
	case *ast.CoreType:
		return ir.CoreType{Name: ir.MustParse[ir.CoreName](t.Name)}, true
	case *ast.LiteralType:
		lit := a.lowerLiteral(t.Lit)
		if lit == nil {
			return nil, false
		}
		return ir.LiteralOf(lit), true
	case *ast.ArrayType:
		elem, ok := a.lowerType(t.Elem, sc)
		if !ok {
			return nil, false
		}
		return ir.Array(elem), true
	case *ast.OptionalType:
		elem, ok := a.lowerType(t.Elem, sc)
		if !ok {
			return nil, false
		}
		return ir.Optional(elem), true
	case *ast.ShapeType:
		elem, ok := a.lowerType(t.Elem, sc)
		if !ok {
			return nil, false
		}
		switch t.Shape {
		case "list":
			return ir.Array(elem), true
		case "nullable":
			return ir.Optional(elem), true
		}
		return elem, true
	case *ast.NamedType:
		return a.lowerNamedType(t, sc)
	case *ast.OnType:
		return a.lowerOnType(t, sc)
	}
	return nil, false
}

// isStringLike は string または string 系の scalar かを返す（TYPE_REQ11）。
func (a *analyzer) isStringLike(t ir.Type) bool {
	base := a.scalarBase(t)
	c, ok := base.(ir.CoreType)
	return ok && c.Name == ir.CoreString
}

func (a *analyzer) lowerNamedType(t *ast.NamedType, sc *scope) (ir.Type, bool) {
	r, ok := a.resolve(t.Name, sc, acTypePos)
	if !ok {
		return nil, false
	}
	if r.kind == rCase {
		a.errorf("RES_REQ4", t.Name.Span, "classify のケース %s は、そのままでは型にならない。絞り込んだ型は、T on %s と書く", t.Name.String(), t.Name.String())
		return nil, false
	}
	return ir.Ref(r.sym.fqn), true
}

// lowerOnType は絞り込み型 "T on C.K | C.K2" を下ろす（RES_REQ4 / TYPE_REQ12）。
// 対象型との照合は classify と op の相互参照を許すため checkPendingCaseTypes に先送りする。
func (a *analyzer) lowerOnType(t *ast.OnType, sc *scope) (ir.Type, bool) {
	of, ok := a.lowerType(t.Of, sc)
	var classify *symbol
	var cases []string
	for i := range t.Cases {
		qn := t.Cases[i]
		r, found := a.resolve(qn, sc, acCase)
		if !found {
			ok = false
			continue
		}
		if d, isClassify := r.sym.node.(*ast.ClassifyDecl); isClassify && d.Never {
			a.errorf("RES_REQ4", qn.Span, "classify %s は、対象のない分類（of never）なので、型には書けない（当たる値がない）", r.sym.fqn)
			ok = false
			continue
		}
		if d, isClassify := r.sym.node.(*ast.ClassifyDecl); isClassify && d.Exception {
			a.errorf("RES_REQ4", qn.Span, "classify %s は、例外の分類（of any exception）なので、型には書けない（受けた例外は、値ではない）", r.sym.fqn)
			ok = false
			continue
		}
		switch {
		case classify == nil:
			classify = r.sym
		case classify != r.sym:
			a.errorf("TYPE_REQ12", qn.Span, "絞り込んだ型に、二つの分類（%s と %s）のケースがある。一つの on が言うのは、一つの分類のこと", classify.fqn, r.sym.fqn)
			ok = false
			continue
		}
		if contains(cases, r.name) {
			a.errorf("TYPE_REQ12", qn.Span, "絞り込んだ型に、ケース %s が二度ある", r.name)
			ok = false
			continue
		}
		cases = append(cases, r.name)
	}
	if !ok || classify == nil {
		return nil, false
	}
	a.pendingCaseTypes = append(a.pendingCaseTypes, pendingCaseType{classify: classify, of: of, nameSpan: t.Cases[0].Span, argSpan: t.Of.NodeSpan()})
	return ir.Case(classify.fqn, cases, of), true
}

type pendingCaseType struct {
	classify *symbol
	of       ir.Type
	nameSpan source.Span
	argSpan  source.Span
}

func (a *analyzer) checkPendingCaseTypes() {
	for _, p := range a.pendingCaseTypes {
		a.checkCaseType(p)
	}
	a.pendingCaseTypes = nil
}

func (a *analyzer) checkCaseType(p pendingCaseType) {
	c, ok := a.lower(p.classify).(*ir.Classify)
	if !ok || c.Subject == nil {
		return
	}
	subject := c.SubjectType()
	if subject == nil {
		a.errorf("RES_REQ4", p.nameSpan, "classify %s は状態の分類で、ケースで絞り込んだ型は書けない（書けるのは値の分類と op の分類）", p.classify.fqn)
		return
	}
	if !a.assignType(p.of, subject) {
		a.errorf("TYPE_REQ12", p.argSpan, "%s は classify %s の対象の型 %s に渡せない", typeName(p.of), p.classify.fqn, typeName(subject))
	}
}

func nsName(ns *namespace) string {
	if ns.fqn == "" {
		return "（グローバル）"
	}
	return ns.fqn
}

func durationOf(ns int64) time.Duration { return time.Duration(ns) }
