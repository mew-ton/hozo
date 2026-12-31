package tsbase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// body は、配線一つの本体を書く（TS_REQ13〜16）。
type body struct {
	e  *emitter
	op *ir.Op
	b  strings.Builder
	// depth は、いまの字下げ（空白二つの数）。
	depth int
	// types は、引数、val、for の変数の、仕様の名前から型。
	types map[string]ir.Type
	// read は、本体のどこかが読む名前（TS_REQ13 の「本体が読まない引数」）。
	read map[string]bool
	// temps は、状態を読んだ値の通し番号の次。
	temps int
	// states は、いまの文で読んだ状態の FQN から、その値の名前（TS_REQ14 の「状態の参照」）。
	states map[string]string
	// names と pinned は、match のアームの中の、対象の名前と状態の値と型（TS_REQ17 の「対象」「絞り込んだ値」）。
	names  map[string]narrow
	pinned map[string]narrow
	// proceed は、本体のあるデコレータの層の中の、包んだ関数の呼び出しの式（TS_REQ24）。
	proceed string
	// owner は、この本体を書くメソッドの名前。layered は、本体のある層を持つ呼び出しを、ここまでに数えた数。wraps は、その層の
	// $bodies のメソッド（TS_REQ24 の「呼び出しに付けたとき」）。
	owner   string
	layered int
	wraps   []string
}

// narrow は、アームの中の値の式と型。
type narrow struct {
	expr string
	t    ir.Type
}

// wiringMethod は、単位の対象の配線 o の、$ops のメソッド（字下げは $ops の中）。
func (e *emitter) wiringMethod(o *ir.Op) string {
	g := e.newBody(o)
	g.owner = lastName(o.Name)
	s := "    " + e.opMethod(o).head() + " {\n" + g.write() + "    },\n"
	e.wraps = append(e.wraps, g.wraps...)
	return s
}

func (e *emitter) newBody(o *ir.Op) *body {
	return &body{e: e, op: o, depth: 3, types: map[string]ir.Type{}, read: readNames(o.Body.Statements),
		names: map[string]narrow{}, pinned: map[string]narrow{}}
}

// write は、本体の文（メソッドの中身）。
func (g *body) write() string {
	for _, p := range g.op.Params {
		g.types[p.Name] = p.Type
		if !g.read[p.Name] {
			g.line("void " + tslang.ParamName(p.Name) + ";")
		}
	}
	g.statements(g.op.Body.Statements)
	return g.b.String()
}

func (g *body) line(s string) {
	g.b.WriteString(strings.Repeat("  ", g.depth) + s + "\n")
}

func (g *body) statements(stmts []ir.Statement) {
	for _, st := range stmts {
		g.statement(st)
	}
}

// statement は、文一つ（TS_REQ16）。
func (g *body) statement(st ir.Statement) {
	g.states = map[string]string{}
	if g.matchStatement(st) {
		return
	}
	switch s := st.(type) {
	case ir.ValStmt:
		g.types[s.Name] = s.Type
		name := tslang.ParamName(s.Name)
		typ := g.e.tsType(s.Type, g.op.Name)
		switch {
		case s.Collected:
			g.line("const " + name + ": " + typ + " = [];")
		case s.Expr == nil:
			g.line("let " + name + ": " + typ + ";")
		default:
			value := g.expr(s.Expr, s.Type, s.Arm)
			g.line("const " + name + ": " + typ + " = " + value + ";")
			g.unread(s.Name)
		}
	case ir.AssignStmt:
		value := g.expr(s.Expr, g.types[s.Name], s.Arm)
		g.line(tslang.ParamName(s.Name) + " = " + value + ";")
		g.unread(s.Name)
	case ir.CollectStmt:
		var elem ir.Type
		if a, ok := g.types[s.Name].(ir.ArrayType); ok {
			elem = a.Of
		}
		g.line(tslang.ParamName(s.Name) + ".push(" + g.expr(s.Expr, elem, s.Arm) + ");")
	case ir.ReturnStmt:
		g.line("return " + g.expr(s.Expr, g.op.Returns, s.Arm) + ";")
	case ir.CallStmt:
		call, never := g.call(&s.Call)
		if never {
			g.line("return " + call + ";")
		} else {
			g.line(call + ";")
		}
	case ir.ForStmt:
		if s.Disjoint {
			g.line("// disjoint")
		}
		of := g.atom(s.Of, nil)
		g.types[s.Var] = s.VarType
		g.line("for (const " + tslang.ParamName(s.Var) + " of " + of + ") {")
		g.depth++
		if !g.read[s.Var] {
			g.line("void " + tslang.ParamName(s.Var) + ";")
		}
		g.statements(s.Body)
		g.depth--
		g.line("}")
	case ir.DisjointStmt:
		g.line("// disjoint")
		g.block(func() {
			for _, arm := range s.Arms {
				if arm.Block {
					g.block(func() { g.statements(arm.Statements) })
				} else {
					g.statements(arm.Statements)
				}
			}
		})
	case ir.TryStmt:
		g.try(&s)
	case ir.ThrowStmt:
		g.throw(&s.Throw)
	default:
		g.e.errorf(codeInternal, g.op.Name, "op %s の配線の文 %T の形がない", g.op.Name, st)
	}
}

func (g *body) block(inner func()) {
	g.line("{")
	g.depth++
	inner()
	g.depth--
	g.line("}")
}

// unread は、読まれない val の直後に void を置く（TS_REQ13）。
func (g *body) unread(name string) {
	if !g.read[name] {
		g.line("void " + tslang.ParamName(name) + ";")
	}
}

// expr は、式 x を、型 to の位置（arm があれば、その選択肢）に置く式。
func (g *body) expr(x ir.Expr, to ir.Type, arm *ir.ArmRef) string {
	switch v := x.(type) {
	case ir.CallExpr:
		call, _ := g.call(&v.Call)
		return g.wrap(call, arm)
	case ir.AtomExpr:
		return g.placed(v.Atom, to, arm, nil, nil)
	}
	g.e.errorf(codeInternal, g.op.Name, "op %s の配線の式 %T の形がない", g.op.Name, x)
	return "undefined"
}

// readNames は、stmts が読む名前（名前の値のパスの頭）。
func readNames(stmts []ir.Statement) map[string]bool {
	out := map[string]bool{}
	ir.WalkStatements(stmts, func(st ir.Statement) {
		switch s := st.(type) {
		case ir.ForStmt:
			atomNames(s.Of, out)
		case ir.ThrowStmt:
			for _, a := range s.Throw.Args {
				atomNames(a.Value, out)
			}
		}
		x, ok := ir.StatementExpr(st)
		if !ok {
			return
		}
		exprNames(x, out)
	})
	return out
}

func exprNames(x ir.Expr, out map[string]bool) {
	switch v := x.(type) {
	case ir.CallExpr:
		for _, a := range v.Call.Args {
			atomNames(a.Value, out)
		}
	case ir.AtomExpr:
		atomNames(v.Atom, out)
	case ir.MatchExpr:
		if s, ok := v.Match.Subject.(ir.ValueSubject); ok {
			atomNames(s.Atom, out)
		}
		for _, arm := range v.Match.Arms {
			switch b := arm.Body.(type) {
			case ir.CallExpr:
				exprNames(b, out)
			case ir.AtomExpr:
				exprNames(b, out)
			case ir.ThrowBody:
				for _, a := range b.Args {
					atomNames(a.Value, out)
				}
			}
		}
	}
}

func atomNames(a ir.Atom, out map[string]bool) {
	switch x := a.(type) {
	case ir.NameAtom:
		out[x.Path[0]] = true
	case ir.RecordAtom:
		for _, f := range x.Fields {
			atomNames(f.Value, out)
		}
	case ir.ListAtom:
		for _, it := range x.Items {
			atomNames(it.Value, out)
		}
	case ir.CoalesceAtom:
		atomNames(x.Value, out)
		atomNames(x.Fallback, out)
	}
}
