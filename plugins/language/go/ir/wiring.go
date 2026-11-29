package ir

// このファイルは、配線（文、式、呼び出し、match）を、辿る関数と、読む補助。

// WalkStatements は、文を、辿る順に、fn に渡す（main/docs/check.md「Sig(O, v)」の手順 0）: 書いた順で、中のブロックにも入る。
// for は、文そのものの後に、ブロックの文を上から。disjoint は、文そのものの後に、アームを書いた順に、アームの中の文を上から。
// try は、文そのものの後に、try のブロックの文、catch のブロックの文の順。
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
		}
	}
}

// StatementExpr は、文の式。式を持たない文（空の val、disjoint、for、try、throw）は ok が偽。
// 呼び出しの文と match の文は、その呼び出しと match を、式にして返す。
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
	}
	return nil, false
}

// DirectEffectParam は、直に呼ぶ組み込みの効果の、値を取る操作の引数名（plugins/language/docs/ir.md「配線」の Call の args）。
const DirectEffectParam = "value"

// CalledOp は呼び出し先が op なら、その FQN。read か効果の呼び出し（と、解決できなかった呼び出し）なら ""。
func (c Call) CalledOp() string {
	if o, ok := c.Callee.(OpCallee); ok {
		return o.Op
	}
	return ""
}

// String は "proceed"。
func (ProceedCallee) String() string { return "proceed" }

// IsProceed は、呼び出しが 包んだ関数の呼び出し か。
func (c Call) IsProceed() bool {
	_, ok := c.Callee.(ProceedCallee)
	return ok
}

// String は op の FQN。
func (c OpCallee) String() string { return c.Op }

// String は read の宣言の FQN。
func (c ReadCallee) String() string { return c.Read }

// String は効果の表示（[EffectRef] の String）。
func (c EffectCallee) String() string {
	if c.Effect == nil {
		return ""
	}
	return Text(c.Effect)
}

// SubjectAtom は値を対象にした match の対象の Atom。状態の分類での match なら nil。
func (m Match) SubjectAtom() Atom {
	if s, ok := m.Subject.(ValueSubject); ok {
		return s.Atom
	}
	return nil
}

// Builtin は標準の分類での match（`by list` / `by nullable`）か。
func (m Match) Builtin() bool { return IsStandardClassify(m.Classify) }

// SubjectState は、対象が状態そのもの（[StateAtom] でパスが空。`match token by nullable`）なら、その状態の FQN。
func (m Match) SubjectState() (state string, ok bool) {
	a, ok := m.SubjectAtom().(StateAtom)
	if !ok || len(a.Path) > 0 {
		return "", false
	}
	return a.State, true
}
