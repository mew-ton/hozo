package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// callee は、呼び出し先の、メソッドを引く式と、引数と、返らないか。
type callee struct {
	method string
	params []ir.OpParam
	never  bool
	isOp   bool
}

func (g *body) callee(c ir.Callee) (callee, bool) {
	p := g.e.p
	switch x := c.(type) {
	case ir.OpCallee:
		o, ok := ir.As[ir.Op](p.Lookup(x.Op))
		if !ok {
			break
		}
		recv := "$ops"
		if ns := g.e.declNS[x.Op]; ns != g.e.ns.Name {
			recv = depsAccess(tslang.DepsKey(ns))
		}
		return callee{method: recv + "." + lastName(o.Name), params: o.Params, never: isNever(o), isOp: true}, true
	case ir.ReadCallee:
		r, ok := ir.As[ir.Read](p.Lookup(x.Read))
		if !ok || r.State == nil {
			break
		}
		return callee{method: depsAccess(lastName(*r.State)) + "." + lastName(r.Name), params: r.Params}, true
	case ir.EffectCallee:
		switch r := x.Effect.(type) {
		case ir.NamedEffect:
			f, ok := ir.As[ir.Effect](p.Lookup(r.Effect))
			if !ok || len(f.Writes) != 1 {
				break
			}
			return callee{method: depsAccess(lastName(f.Writes[0])) + "." + lastName(f.Name), params: f.Params}, true
		case ir.DirectEffect:
			s, ok := ir.As[ir.State](p.Lookup(r.State))
			if !ok {
				break
			}
			op := operationName(r.Operation)
			out := callee{method: depsAccess(lastName(s.Name)) + "." + op}
			if _, nullable := s.Shape.(ir.StateShapeNullable); !nullable || op != "delete" {
				out.params = []ir.OpParam{{Name: ir.DirectEffectParam, Type: s.Element}}
			}
			return out, true
		}
	case ir.ProceedCallee:
		g.e.errorf(codeInternal, g.op.Name, "まだ実装していない: デコレータの本体（%s）", g.op.Name)
		return callee{}, false
	}
	g.e.errorf(codeInternal, g.op.Name, "op %s の配線が呼ぶ %v が Program にない", g.op.Name, c)
	return callee{}, false
}

// call は、呼び出し c の式（非同期なら await を付ける）と、それが返らないか（TS_REQ14）。
func (g *body) call(c *ir.Call) (string, bool) {
	t, ok := g.callee(c.Callee)
	if !ok {
		return "undefined", false
	}
	var bounds []bound
	if t.isOp {
		for _, bp := range c.Bound {
			bounds = append(bounds, bound{path: bp.Path, expr: g.stateValue(bp.State)})
		}
	}
	args := make([]string, len(t.params))
	for i, p := range t.params {
		var written *ir.RecordField
		for j := range c.Args {
			if c.Args[j].Param == p.Name {
				written = &ir.RecordField{Name: p.Name, Value: c.Args[j].Value, Arm: c.Args[j].Arm}
			}
		}
		value, ok := g.fill(written, p.Type, []string{p.Name}, bounds)
		if !ok {
			value = "undefined"
		}
		args[i] = value
	}
	s := t.method + "(" + strings.Join(args, ", ") + ")"
	if g.e.async.Callee(c.Callee) {
		s = "await " + s
	}
	return s, t.never
}

// stateValue は、いまの文で読んだ状態 fqn の値の名前。まだ読んでいなければ、文の前に読む（TS_REQ14 の「状態の参照」）。
func (g *body) stateValue(fqn string) string {
	if n, ok := g.pinned[fqn]; ok {
		return n.expr
	}
	if name, ok := g.states[fqn]; ok {
		return name
	}
	name := "$" + strconv.Itoa(g.temps)
	g.temps++
	get := depsAccess(lastName(fqn)) + ".get()"
	if g.e.async[fqn] {
		get = "await " + get
	}
	g.line("const " + name + " = " + get + ";")
	g.states[fqn] = name
	return name
}

// checkWiring は、配線 o の、この段で形を持たない書き方を断る（TS_REQ1）。
func (e *emitter) checkWiring(o *ir.Op) {
	notYet := func(what string) { e.errorf(codeInternal, o.Name, "まだ実装していない: 配線の中の %s（%s）", what, o.Name) }
	var atom func(a ir.Atom)
	atom = func(a ir.Atom) {
		switch x := a.(type) {
		case ir.AmbientAtom:
			notYet("ambient の値")
		case ir.RecordAtom:
			for _, f := range x.Fields {
				atom(f.Value)
			}
		case ir.ListAtom:
			for _, it := range x.Items {
				atom(it.Value)
			}
		case ir.CoalesceAtom:
			atom(x.Value)
			atom(x.Fallback)
		}
	}
	ir.WalkStatements(o.Body.Statements, func(st ir.Statement) {
		switch s := st.(type) {
		case ir.ForStmt:
			atom(s.Of)
		case ir.ThrowStmt:
			for _, a := range s.Throw.Args {
				atom(a.Value)
			}
		}
		x, ok := ir.StatementExpr(st)
		if !ok {
			return
		}
		switch v := x.(type) {
		case ir.MatchExpr:
			if cls, ok := ir.As[ir.Classify](e.p.Lookup(v.Match.Classify)); ok {
				if _, predicate := cls.DecidedBy.(ir.DecidedByPredicate); predicate {
					notYet("述語で決まる分類での match")
				}
			}
			if s, ok := v.Match.Subject.(ir.ValueSubject); ok {
				atom(s.Atom)
			}
			for _, arm := range v.Match.Arms {
				switch b := arm.Body.(type) {
				case ir.CallExpr:
					for _, a := range b.Call.Args {
						atom(a.Value)
					}
				case ir.AtomExpr:
					atom(b.Atom)
				case ir.ThrowBody:
					for _, a := range b.Args {
						atom(a.Value)
					}
				}
			}
		case ir.CallExpr:
			for _, a := range v.Call.Args {
				atom(a.Value)
			}
		case ir.AtomExpr:
			atom(v.Atom)
		}
	})
}
