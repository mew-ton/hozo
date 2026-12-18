package sema

import (
	"time"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// exprKind は式の型の種類（main/spec/types.hozo「型の種類」: Type に加えて none の型とレコードリテラルの型、
// 「値がない」、「返らない」と、解決できなかったことを表す unknown）。
type exprKind int

const (
	// etUnknown は解決できなかった式。どの位置にも渡せる扱いにし、連鎖した診断を出さない。
	etUnknown exprKind = iota
	// etValue は型 typ の値。
	etValue
	// etNoValue は「値がない」（void の op の呼び出し。main/spec/types.hozo「式の型」）。
	etNoValue
	// etNone は none の型。
	etNone
	// etLiteral はリテラル。typ はその核の型（main/spec/types.hozo「互換」10）。
	etLiteral
	// etRecord はレコードリテラル。当てはめる先が決まるまで型は未定。
	etRecord
	// etList は並びのリテラル（main/spec/types.hozo「並びのリテラル」）。typ は、要素から決めた型（決まらなければ nil）。
	// 当てはめる先があれば、その型になる（assignList）。
	etList
	// etNever は「返らない」（never を返す op の呼び出し、アームの本体の throw、すべてのアームが返らない match）。
	etNever
)

// exprType は式の型。
type exprType struct {
	kind exprKind
	typ  ir.Type
	rec  *recordVal
	list *listVal
	// lit は etLiteral のときの、リテラルの値（リテラルの型の位置に渡せるかを、値で比べる。main/spec/types.hozo「互換」の 13）。
	lit ir.Literal
}

func unknownType() exprType { return exprType{kind: etUnknown} }

// valueType は型 t の値。t が nil（解決できなかった型）なら unknown。
func valueType(t ir.Type) exprType {
	if t == nil {
		return unknownType()
	}
	return exprType{kind: etValue, typ: t}
}
func noValue() exprType   { return exprType{kind: etNoValue} }
func noneType() exprType  { return exprType{kind: etNone} }
func neverType() exprType { return exprType{kind: etNever} }

// callType は呼び出しの式の型（main/spec/types.hozo「式の型」）: returns が null なら「値がない」、never なら「返らない」。
func callType(returns ir.Type) exprType {
	switch {
	case returns == nil:
		return noValue()
	case ir.IsNever(returns):
		return neverType()
	}
	return valueType(returns)
}

// literalType はリテラルの式の型。typ は、対応する核の型で、lit は、その値。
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

// typeName は診断に出す型の名前。
func typeName(t ir.Type) string {
	if t == nil {
		return "void"
	}
	return ir.Text(t)
}

// exprName は診断に出す式の型の名前。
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

// findField は model のフィールドを名前で引く。
func findField(m *ir.Model, name string) *ir.Field {
	for i := range m.Fields {
		if m.Fields[i].Name == name {
			return &m.Fields[i]
		}
	}
	return nil
}

// lowerLiteral は ast.Literal を IR のリテラルにする（plugins/language/spec/ir-spec.hozo「正規化」の `5m` → ナノ秒）。LIT_REQ1 も確かめる。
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

// --- 型の下ろし（main/spec/grammar.hozo「型」→ plugins/language/spec/ir-spec.hozo「型」） ---

// lowerType は型の位置の型を IR にする。解決できなければ ok は false（main/spec/resolve.hozo「位置ごとに受け付ける種類」の「型」）。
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
		return ir.Optional(elem), true // T?? → T?（plugins/language/spec/ir-spec.hozo「正規化」）
	case *ast.ShapeType:
		// 形の語は型の別の書き方（main/spec/types.hozo「形の書き方」）: list<T> は T[]、nullable<T> は T?、single<T> は T。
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

// isStringLike は string か、継承を辿った元が string の scalar か（TYPE_REQ11）。
func (a *analyzer) isStringLike(t ir.Type) bool {
	base := a.scalarBase(t)
	c, ok := base.(ir.CoreType)
	return ok && c.Name == ir.CoreString
}

// lowerNamedType は名前の型（ref）。classify のケースは、そのままでは型にならない（絞り込んだ型は T on C.K: lowerOnType）。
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

// lowerOnType は絞り込んだ型 T on C.K | C.K2（main/spec/types.hozo「型の種類」の「絞り込んだ型」）。C は値の分類か op の分類で、
// どの名前空間のものでもよい（main/spec/resolve.hozo「位置ごとに受け付ける種類」）。対象のない分類なら RES_REQ4。TYPE_REQ12: 並べたケースが
// 一つの分類のものでない、同じケースが二度ある。状態の分類（RES_REQ4）と、対象の型との照合（TYPE_REQ12）は、すべての宣言が
// 下りてから行う（checkPendingCaseTypes）。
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

// pendingCaseType は、宣言が下りてから確かめる、絞り込んだ型 T on C.Ks。
type pendingCaseType struct {
	classify *symbol
	of       ir.Type
	nameSpan source.Span
	argSpan  source.Span
}

// checkPendingCaseTypes は、型の位置の、絞り込んだ型を確かめる。分類の対象は op でありうる（op の分類）ので、
// 分類と op が互いを参照していても確かめられるように、すべての宣言が下りてから行う。
func (a *analyzer) checkPendingCaseTypes() {
	for _, p := range a.pendingCaseTypes {
		a.checkCaseType(p)
	}
	a.pendingCaseTypes = nil
}

// checkCaseType は RES_REQ4（C が状態の分類）と TYPE_REQ12（main/spec/types.hozo「診断」: T on C.Ks の T が C の対象の型に渡せない）。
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

// durationOf は int64 のナノ秒を time.Duration にする（plugins/language/spec/ir-spec.hozo「正規化」: Go の time.Duration と同じ単位）。
func durationOf(ns int64) time.Duration { return time.Duration(ns) }
