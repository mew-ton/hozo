package gobase

import (
	"slices"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (b *bodyGen) stmt(s ir.Statement, rest []ir.Statement) {
	switch x := s.(type) {
	case ir.ValStmt:
		if x.Expr == nil {
			name := b.bind(x.Name, x.Type)
			b.line("var " + name + " " + b.f.goType(x.Type))
			b.markUnused(name, x.Name, rest)
			return
		}
		if x.Arm != nil {
			expr := b.entered(x.Expr, x.Arm)
			name := b.bind(x.Name, x.Type)
			b.line("var " + name + " " + b.f.goType(x.Type) + " = " + expr)
			b.markUnused(name, x.Name, rest)
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			ci := b.call(&ex.Call)
			if x.Type != nil && ci.ret != nil && !b.fits(ci.ret, x.Type) {
				v := b.temp()
				b.line(v + ", err := " + ci.expr)
				b.fail()
				name := b.bind(x.Name, x.Type)
				b.line(name + " := " + b.convert(v, ci.ret, x.Type))
				b.markUnused(name, x.Name, rest)
				return
			}
			name := b.bind(x.Name, ci.ret)
			b.line(name + ", err := " + ci.expr)
			b.fail()
			b.markUnused(name, x.Name, rest)
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			// 型付き val でそのまま置けない値または型未定 Atom（レコード / none）は明示型で宣言する
			if at := b.atomType(ex.Atom); x.Type != nil && (at == nil || !b.fits(at, x.Type)) {
				expr, _ := b.atom(ex.Atom, x.Type)
				name := b.bind(x.Name, x.Type)
				b.line("var " + name + " " + b.f.goType(x.Type) + " = " + expr)
				b.markUnused(name, x.Name, rest)
				return
			}
			expr, typ := b.atom(ex.Atom, nil)
			name := b.bind(x.Name, typ)
			b.line(name + " := " + expr)
			b.markUnused(name, x.Name, rest)
		case ir.MatchExpr:
			b.match(&ex.Match, modeConst, x.Name, x.Type, rest)
		}
	case ir.AssignStmt:
		l, ok := b.lookupVar(x.Name)
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線が、宣言のない val %s に値を入れている（検査を通った IR には来ないはずの形）", b.op.Name, x.Name)
			return
		}
		if x.Arm != nil {
			b.line(l.expr + " = " + b.entered(x.Expr, x.Arm))
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			ci := b.call(&ex.Call)
			if ci.ret != nil && l.typ != nil && !b.fits(ci.ret, l.typ) {
				v := b.temp()
				b.line(v + ", err := " + ci.expr)
				b.fail()
				b.line(l.expr + " = " + b.convert(v, ci.ret, l.typ))
				return
			}
			b.needErr()
			b.line(l.expr + ", err = " + ci.expr)
			b.fail()
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			expr, _ := b.atom(ex.Atom, l.typ)
			b.line(l.expr + " = " + expr)
		case ir.MatchExpr:
			b.match(&ex.Match, modeAssign, x.Name, l.typ, nil)
		}
	case ir.CollectStmt:
		l, ok := b.lookupVar(x.Name)
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線が、宣言のない val %s に集めている（検査を通った IR には来ないはずの形）", b.op.Name, x.Name)
			return
		}
		var elem ir.Type
		if arr, isArray := strip(l.typ).(ir.ArrayType); isArray {
			elem = arr.Of
		}
		if x.Arm != nil {
			b.line(l.expr + " = append(" + l.expr + ", " + b.entered(x.Expr, x.Arm) + ")")
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			ci := b.call(&ex.Call)
			v := b.temp()
			b.line(v + ", err := " + ci.expr)
			b.fail()
			value := v
			if elem != nil && ci.ret != nil {
				value = b.convert(v, ci.ret, elem)
			}
			b.line(l.expr + " = append(" + l.expr + ", " + value + ")")
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			expr, _ := b.atom(ex.Atom, elem)
			b.line(l.expr + " = append(" + l.expr + ", " + expr + ")")
		case ir.MatchExpr:
			v := b.temp()
			b.matchInto(&ex.Match, v, elem)
			b.line(l.expr + " = append(" + l.expr + ", " + v + ")")
		}
	case ir.ReturnStmt:
		if x.Arm != nil {
			b.returnValue(b.entered(x.Expr, x.Arm))
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			b.returnCall(b.call(&ex.Call))
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			expr, _ := b.atom(ex.Atom, b.ret)
			b.returnValue(expr)
		case ir.MatchExpr:
			b.match(&ex.Match, modeReturn, "", nil, nil)
		}
	case ir.CallStmt:
		var states []string
		statesOfCall(&x.Call, &states)
		b.read(states, nil)
		b.callStmt(b.call(&x.Call))
	case ir.MatchStmt:
		b.match(&x.Match, modeStmt, "", nil, nil)
	case ir.DisjointStmt:
		b.line("// disjoint")
		b.line("{")
		b.depth++
		b.push()
		for _, arm := range x.Arms {
			if !arm.Block && len(arm.Statements) == 1 {
				b.stmt(arm.Statements[0], nil)
				continue
			}
			b.line("{")
			b.depth++
			b.push()
			b.block(arm.Statements)
			b.pop()
			b.depth--
			b.line("}")
		}
		b.pop()
		b.depth--
		b.line("}")
	case ir.TryStmt:
		b.tryStmt(x)
	case ir.ThrowStmt:
		var states []string
		for i := range x.Throw.Args {
			statesOfAtom(x.Throw.Args[i].Value, &states)
		}
		b.read(states, nil)
		b.returnErr(b.throwValue(&x.Throw))
	case ir.ForStmt:
		var states []string
		statesOfAtom(x.Of, &states)
		b.read(states, nil)
		seq, _ := b.atom(x.Of, nil)
		if x.Disjoint {
			b.line("// disjoint")
		}
		if usesName(x.Body, x.Var) {
			v := golang.LocalName(x.Var, b.e.reserved)
			b.line("for _, " + v + " := range " + seq + " {")
			b.depth++
			b.push()
			b.scopes[len(b.scopes)-1].vars[x.Var] = local{expr: v, typ: x.VarType}
		} else {
			b.line("for range " + seq + " {")
			b.depth++
			b.push()
		}
		b.block(x.Body)
		b.pop()
		b.depth--
		b.line("}")
	}
}

// tryStmt は try を即時実行クロージャにし、runtime.Exception のみ catch へ渡す（非仕様エラーはそのまま返却: GO_REQ8）。
func (b *bodyGen) tryStmt(x ir.TryStmt) {
	var cut []string
	for _, xs := range b.collectedAround(x) {
		kept := b.fresh("kept")
		b.line(kept + " := len(" + xs + ")")
		// 容量も切る: 後ろの append が、try のブロックの中で渡した並びを書き換えない
		cut = append(cut, xs+" = "+xs+"[:"+kept+":"+kept+"]")
	}
	caught := b.fresh("caught")
	b.line("// try")
	b.line("if " + caught + " := func(ctx " + b.f.im.Add("context", "context") + ".Context) error {")
	b.depth++
	b.push()
	ret := b.ret
	b.ret = nil // 関数の戻り値は error だけ: 失敗の扱いは return err
	b.block(x.Body)
	if !b.terminated {
		b.line("return nil")
	}
	b.ret = ret
	b.pop()
	b.depth--
	b.line("}(ctx); " + caught + " != nil {")
	b.depth++
	b.push()
	// 受けた例外名は newBodyOf で予約済み（WIRE_REQ4 で衝突なし）
	exc := golang.LocalName(x.Catch.Name, b.e.reserved)
	b.line("// catch (" + x.Catch.Name + ")")
	b.line("var " + exc + " " + b.f.im.Add(runtimePath, "runtime") + ".Exception")
	b.line("if !" + b.f.im.Add("errors", "errors") + ".As(" + caught + ", &" + exc + ") {")
	b.depth++
	b.returnErr(caught)
	b.depth--
	b.line("}")
	for _, s := range cut {
		b.line(s)
	}
	b.catches = append(b.catches, catchVar{name: x.Catch.Name, err: caught, exc: exc})
	b.block(x.Catch.Body)
	b.catches = b.catches[:len(b.catches)-1]
	b.pop()
	b.depth--
	b.line("}")
}

// collectedAround は、try 文の中で集める外の並びの Go 名を、書いた順で返す。
func (b *bodyGen) collectedAround(x ir.TryStmt) []string {
	var out []string
	ir.WalkStatements([]ir.Statement{x}, func(st ir.Statement) {
		c, ok := st.(ir.CollectStmt)
		if !ok {
			return
		}
		if l, ok := b.lookupVar(c.Name); ok && !slices.Contains(out, l.expr) {
			out = append(out, l.expr)
		}
	})
	return out
}
