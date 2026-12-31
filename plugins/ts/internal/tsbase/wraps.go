package tsbase

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// resultName は、本体のあるデコレータの層が、内側の結果を受ける名前（TS_REQ24）。仕様の名前は $ で始まらないので、当たらない。
const resultName = "$result"

// wrapMethod は、op o の i 番目の層（本体のあるデコレータ）の、$bodies のメソッド（TS_REQ24）。
func (e *emitter) wrapMethod(o *ir.Op, ls []layer, i int) string {
	l := ls[i]
	syn := *o
	syn.Body = &ir.Wiring{Statements: wrapStatements(l.dec.Body.Statements, o)}
	g := e.newBody(&syn)
	g.proceed = e.layerCall(o, ls, i+1)
	if e.async[o.Name] {
		g.proceed = "await " + g.proceed
	}
	for _, p := range o.Params {
		g.read[p.Name] = true
	}
	g.decoratorArgs(l.dec, l.app, o.Name)
	m := e.opMethod(o)
	m.name = tslang.SeamMethod(o.Name, l.app.Decorator)
	g.owner = m.name
	s := "    " + m.head() + " {\n" + g.write() + "    },\n"
	e.wraps = append(e.wraps, g.wraps...)
	return s
}

// decoratorArgs は、デコレータ dec の値の引数を、適用 app に書いたリテラルで、本体の名前に置く（渡されていなければ undefined）。
// at は、診断の付け先。
func (g *body) decoratorArgs(dec *ir.Decorator, app ir.Application, at string) {
	for _, p := range dec.Params {
		tp, ok := p.Type.(ir.TypeParam)
		if !ok {
			continue
		}
		value := "undefined"
		for _, a := range app.Args {
			if a.Param != p.Name {
				continue
			}
			if lv, ok := a.Value.(ir.LiteralValue); ok {
				value = g.e.valueLiteral(lv.Literal)
			} else {
				g.e.errorf(codeInternal, at, "%s に付いた @%s の引数 %s が、リテラルでない", at, app.Decorator, p.Name)
			}
		}
		g.names[p.Name] = narrow{expr: value, t: tp.Types[0]}
	}
}

// wrapStatements は、値を返す op の層の本体を、内側の結果を返す形にする（TS_REQ24 の「包んだ関数の呼び出し」）。
func wrapStatements(stmts []ir.Statement, o *ir.Op) []ir.Statement {
	if o.Returns == nil {
		return stmts
	}
	proceeds := func(m ir.Match) bool {
		for _, a := range m.Arms {
			if c, ok := a.Body.(ir.CallExpr); ok && c.Call.IsProceed() {
				return true
			}
		}
		return false
	}
	out := make([]ir.Statement, 0, len(stmts)+1)
	held := false
	for i, st := range stmts {
		var expr ir.Expr
		switch x := st.(type) {
		case ir.CallStmt:
			if x.Call.IsProceed() {
				expr = ir.CallExpr{Call: x.Call}
			}
		case ir.MatchStmt:
			if proceeds(x.Match) {
				expr = ir.MatchExpr{Match: x.Match}
			}
		case ir.TryStmt:
			if cs, ok := first(x.Body).(ir.CallStmt); ok && cs.Call.IsProceed() {
				x.Body = append([]ir.Statement{ir.AssignStmt{Name: resultName, Expr: ir.CallExpr{Call: cs.Call}}}, x.Body[1:]...)
				out = append(out, ir.ValStmt{Name: resultName, Type: o.Returns}, x)
				held = true
				continue
			}
		}
		switch {
		case expr == nil:
			out = append(out, st)
		case i == len(stmts)-1:
			out = append(out, ir.ReturnStmt{Expr: expr})
		default:
			out = append(out, ir.ValStmt{Name: resultName, Type: o.Returns, Expr: expr})
			held = true
		}
	}
	if held {
		out = append(out, ir.ReturnStmt{Expr: ir.AtomExpr{Atom: ir.NameAtom{Path: []string{resultName}}}})
	}
	return out
}

func first(stmts []ir.Statement) ir.Statement {
	if len(stmts) == 0 {
		return nil
	}
	return stmts[0]
}
