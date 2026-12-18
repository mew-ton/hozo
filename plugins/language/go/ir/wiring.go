package ir

// WalkStatements は配線の文を記述順に走査する（ブロック内に入り、値アームの式は末尾の ArmValueStmt として渡す）。
func WalkStatements(stmts []Statement, fn func(st Statement)) {
	for _, st := range stmts {
		fn(st)
		switch s := st.(type) {
		case DisjointStmt:
			for _, arm := range s.Arms {
				WalkStatements(arm.Statements, fn)
			}
		case ForStmt:
			WalkStatements(s.Body, fn)
		case TryStmt:
			WalkStatements(s.Body, fn)
			WalkStatements(s.Catch.Body, fn)
		default:
			for _, b := range StatementArmBlocks(st) {
				WalkStatements(b.Body.Statements, fn)
				if v, ok := b.ValueStmt(); ok {
					WalkStatements([]Statement{v}, fn)
				}
			}
		}
	}
}

// ArmValueStmt は値アームの BlockBody.Value を走査時に文として扱うための疑似文（JSON には現れない）。
type ArmValueStmt struct {
	Expr Expr
	Span Span
}

func (ArmValueStmt) isStatement() {}

type ArmBlock struct {
	Match *Match
	Arm   int
	Body  BlockBody
}

func (b ArmBlock) ValueStmt() (Statement, bool) {
	if b.Body.Value == nil {
		return nil, false
	}
	return ArmValueStmt{Expr: b.Body.Value, Span: b.Match.Arms[b.Arm].Span}, true
}

// StatementArmBlocks は文の式が match のときブロック本体を持つアームを返す（入れ子内は含まない）。
func StatementArmBlocks(st Statement) []ArmBlock {
	e, ok := StatementExpr(st)
	if !ok {
		return nil
	}
	m, ok := e.(MatchExpr)
	if !ok {
		return nil
	}
	match := m.Match
	var out []ArmBlock
	for i, arm := range match.Arms {
		if b, isBlock := arm.Body.(BlockBody); isBlock {
			out = append(out, ArmBlock{Match: &match, Arm: i, Body: b})
		}
	}
	return out
}

// StatementExpr は文が持つ式を返す（空 val / disjoint / for / try / throw は false）。
func StatementExpr(st Statement) (expr Expr, ok bool) {
	switch s := st.(type) {
	case ValStmt:
		return s.Expr, s.Expr != nil
	case AssignStmt:
		return s.Expr, true
	case CollectStmt:
		return s.Expr, true
	case ReturnStmt:
		return s.Expr, true
	case CallStmt:
		return CallExpr{Call: s.Call}, true
	case MatchStmt:
		return MatchExpr{Match: s.Match}, true
	case ArmValueStmt:
		return s.Expr, s.Expr != nil
	}
	return nil, false
}

// DirectEffectParam は直接呼び出す組み込み効果の引数名。
const DirectEffectParam = "value"

func (c Call) CalledOp() string {
	if o, ok := c.Callee.(OpCallee); ok {
		return o.Op
	}
	return ""
}

func (ProceedCallee) String() string { return "proceed" }

func (c Call) IsProceed() bool {
	_, ok := c.Callee.(ProceedCallee)
	return ok
}

func (c OpCallee) String() string { return c.Op }

func (c ReadCallee) String() string { return c.Read }

func (c EffectCallee) String() string {
	if c.Effect == nil {
		return ""
	}
	return Text(c.Effect)
}

func (m Match) SubjectAtom() Atom {
	if s, ok := m.Subject.(ValueSubject); ok {
		return s.Atom
	}
	return nil
}

func (m Match) Builtin() bool { return IsStandardClassify(m.Classify) }

// SubjectState は対象が状態そのもの（パス空の StateAtom）ならその状態 FQN を返す。
func (m Match) SubjectState() (state string, ok bool) {
	a, ok := m.SubjectAtom().(StateAtom)
	if !ok || len(a.Path) > 0 {
		return "", false
	}
	return a.State, true
}
