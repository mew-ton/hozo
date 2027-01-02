package pwcli

import (
	"cmp"
	"slices"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// step は、@cli.command を持つ op の一歩（PLAYWRIGHTCLI_REQ2）。持たなければ false。
func (g *generator) step(op *ir.Op) (step, bool) {
	cmd := applications(op.Decorators, command)
	if len(cmd) == 0 {
		return step{}, false
	}
	name, _ := stringArg(cmd[0], "name")
	s := step{op: op.Name, namespace: namespaceOf(op.Name), command: name}
	ok := true
	if op.Returns != nil {
		s.returns = g.codec(op.Returns)
		if r, ok := (op.Returns).(ir.RefType); ok {
			s.returnsNS = namespaceOf(r.Target)
		}
		if s.returns == "" {
			g.errorf(op.Name, "まだ実装していない: op %s の、model・union・scalar の名前でない戻り値", op.Name)
			ok = false
		}
	}
	if len(op.Params) > 0 {
		p := op.Params[0]
		if p.Name == "connection" || p.Name == "actor" || p.Name == "step" {
			g.errorf(op.Name, "まだ実装していない: op %s の、名前が %s の引数", op.Name, p.Name)
			return step{}, false
		}
		s.param = tslang.ParamName(p.Name)
		if r, isRef := p.Type.(ir.RefType); isRef {
			ns := namespaceOf(r.Target)
			s.paramType, s.paramNS = tslang.Alias(ns)+"."+tslang.DeclName(r.Target, ns), ns
		} else {
			g.errorf(op.Name, "まだ実装していない: op %s の、名前でない型の引数 %s", op.Name, p.Name)
			ok = false
		}
		g.inputs(&s, p)
	}
	return s, ok
}

// inputs は、入力の model のフィールドを、フラグ、位置引数、環境変数に分ける。型と引数の数は、語彙 cli が確かめている。
func (g *generator) inputs(s *step, p ir.OpParam) {
	r, _ := p.Type.(ir.RefType)
	model, _ := ir.As[ir.Model](g.p.Lookup(r.Target))
	if model == nil {
		return
	}
	type positional struct {
		at   int64
		expr string
	}
	var args []positional
	for _, f := range model.Fields {
		value := s.param + "." + f.Name
		switch {
		case has(f.Decorators, cliFlag):
			s.flags = append(s.flags, "...$flag("+jsString(nameOf(applications(f.Decorators, cliFlag)[0], f.Name))+", "+value+")")
		case has(f.Decorators, cliArg):
			at := int64(0)
			if l, ok := argOf(applications(f.Decorators, cliArg)[0], "position").(ir.LiteralValue); ok {
				if n, ok := l.Literal.(ir.IntLiteral); ok {
					at = n.Value
				}
			}
			args = append(args, positional{at, "...$arg(" + value + ")"})
		case has(f.Decorators, cliEnv):
			s.env = append(s.env, jsString(nameOf(applications(f.Decorators, cliEnv)[0], f.Name))+": $env("+value+")")
		}
	}
	slices.SortStableFunc(args, func(a, b positional) int { return cmp.Compare(a.at, b.at) })
	for _, a := range args {
		s.args = append(s.args, a.expr)
	}
}

func nameOf(a ir.Application, field string) string {
	if n, ok := stringArg(a, "name"); ok {
		return n
	}
	return field
}

// codec は、戻り値の型の定数（`$tools.Echo`）。model・union・scalar の名前でなければ空。
func (g *generator) codec(t ir.Type) string {
	r, ok := t.(ir.RefType)
	if !ok {
		return ""
	}
	switch g.p.Lookup(r.Target).(type) {
	case ir.Model, ir.Union, ir.Scalar:
	default:
		return ""
	}
	ns := namespaceOf(r.Target)
	return tslang.Alias(ns) + "." + tslang.DeclName(r.Target, ns)
}
