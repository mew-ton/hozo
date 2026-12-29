package gobase

import (
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func usesName(stmts []ir.Statement, name string) bool {
	var inAtom func(a ir.Atom) bool
	inAtom = func(a ir.Atom) bool {
		switch x := a.(type) {
		case ir.NameAtom:
			return len(x.Path) > 0 && x.Path[0] == name
		case ir.RecordAtom:
			for _, fd := range x.Fields {
				if inAtom(fd.Value) {
					return true
				}
			}
		}
		return false
	}
	inCall := func(c *ir.Call) bool {
		for _, a := range c.Args {
			if inAtom(a.Value) {
				return true
			}
		}
		return false
	}
	inMatch := func(m *ir.Match) bool {
		if a := m.SubjectAtom(); a != nil && inAtom(a) {
			return true
		}
		for _, arm := range m.Arms {
			switch body := arm.Body.(type) {
			case ir.CallExpr:
				if inCall(&body.Call) {
					return true
				}
			case ir.AtomExpr:
				if inAtom(body.Atom) {
					return true
				}
			case ir.ThrowBody:
				for _, a := range body.Args {
					if inAtom(a.Value) {
						return true
					}
				}
			}
		}
		return false
	}
	inExpr := func(x ir.Expr) bool {
		switch y := x.(type) {
		case ir.CallExpr:
			return inCall(&y.Call)
		case ir.MatchExpr:
			return inMatch(&y.Match)
		case ir.AtomExpr:
			return inAtom(y.Atom)
		}
		return false
	}
	used := false
	ir.WalkStatements(stmts, func(s ir.Statement) {
		if used {
			return
		}
		if f, ok := s.(ir.ForStmt); ok {
			used = inAtom(f.Of)
			return
		}
		if t, ok := s.(ir.ThrowStmt); ok {
			for _, a := range t.Throw.Args {
				if inAtom(a.Value) {
					used = true
				}
			}
			return
		}
		if x, ok := ir.StatementExpr(s); ok {
			used = inExpr(x)
		}
	})
	return used
}

func (b *bodyGen) bind(name string, typ ir.Type) string {
	goName := golang.LocalName(name, b.e.reserved)
	b.taken[goName] = true
	b.scopes[len(b.scopes)-1].vars[name] = local{expr: goName, typ: typ}
	return goName
}
