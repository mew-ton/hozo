package golang

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// OpDecorator は同名オーバーロードから op 付け先のデコレータ宣言を選ぶ。
func OpDecorator(p *ir.Program, fqn string) (*ir.Decorator, bool) {
	var first *ir.Decorator
	if p == nil {
		return nil, false
	}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			dec, ok := ir.As[ir.Decorator](d)
			if !ok || dec.Name != fqn {
				continue
			}
			if len(dec.Targets) == 0 {
				return dec, true
			}
			for _, t := range dec.Targets {
				if _, isOp := t.(ir.DecoratorTargetOp); isOp {
					return dec, true
				}
			}
			if first == nil {
				first = dec
			}
		}
	}
	return first, first != nil
}

// Emitted は基底が出力する op か返す（@extern と implicit fn は除外: GO_REQ1）。
func Emitted(o *ir.Op) bool { return o != nil && o.Extern == nil && !o.Implicit }

// HasCallsPort は Leaves メソッドが `<Op>Calls` を受け取るか返す（GO_REQ7）。
func HasCallsPort(o *ir.Op, target bool) bool {
	return target && Emitted(o) && o.Body == nil && len(o.Calls) > 0
}

func CallsTypeName(opName string) string { return MethodName(opName) + "Calls" }

func CallsImplName(opName string) string { return lowerFirst(short(opName)) + "Calls" }

// CallsParam は `<Op>Calls` の引数名（calls は予約語のため op 引数と衝突しない: GO_REQ7）。
const CallsParam = "calls"

// CallsMethod は `<Op>Calls` 上のメソッド名を返す（GO_REQ7）。
func CallsMethod(c ir.Callee) string {
	switch x := c.(type) {
	case ir.OpCallee:
		return MethodName(x.Op)
	case ir.ReadCallee:
		return MethodName(x.Read)
	case ir.EffectCallee:
		switch fx := x.Effect.(type) {
		case ir.NamedEffect:
			return MethodName(fx.Effect)
		case ir.DirectEffect:
			return MethodName(fx.State) + BuiltinMethod(ir.Text(fx.Operation))
		}
	}
	return ""
}

// CheckedParam は効果入口で検証する絞り込み引数（GO_REQ7）。
type CheckedParam struct {
	Param, Classify string
	Cases           []string
}

// CheckedParams は効果入口で述語判定が必要な引数一覧を返す（GO_REQ7）。
func CheckedParams(p *ir.Program, e *ir.Effect) []CheckedParam {
	if p == nil || e == nil {
		return nil
	}
	var out []CheckedParam
	for _, param := range e.Params {
		if classify, cases, ok := PredicateNarrowing(p, param.Type); ok {
			out = append(out, CheckedParam{Param: param.Name, Classify: classify, Cases: cases})
		}
	}
	return out
}

// PredicateNarrowing は型 t 自身が述語分類（値 / op）による絞り込みなら分類 FQN とケース列を返す（GO_REQ7 / GO_REQ12）。
func PredicateNarrowing(p *ir.Program, t ir.Type) (classify string, cases []string, ok bool) {
	c, isCase := t.(ir.CaseType)
	if !isCase || p == nil {
		return "", nil, false
	}
	cl, isClassify := ir.As[ir.Classify](p.Lookup(c.Classify))
	if !isClassify || cl.DecidedBy != ir.DecidedPredicate {
		return "", nil, false
	}
	if _, isState := cl.SubjectStates(); isState {
		return "", nil, false
	}
	return cl.Name, c.Cases, true
}

// CheckedUnitName は入口検証ラッパーの非公開型名（`checked<State>State`）を返す（GO_REQ7）。
func CheckedUnitName(stateOrClassify string) string {
	return "checked" + StateUnitName(stateOrClassify)
}

var builtinOrder = []ir.Operation{ir.OpPost, ir.OpPut, ir.OpDelete}

// place は op の実装配置を返す（状態読み書きは op ではなく read/effect 側の責務: GO_REQ7）。
func place(o *ir.Op, target bool) Place {
	switch {
	case o.Body != nil && target:
		return Wiring
	case o.Body == nil && ir.IsNever(o.Returns):
		return Never
	}
	return Leaf
}

// effectUnit は効果の宛先となる状態単位（基底状態または述語状態分類）の FQN を返す（GO_REQ7）。
func effectUnit(p *ir.Program, e *ir.Effect) string {
	switch t := e.Target.(type) {
	case ir.BuiltinTarget:
		return t.State
	case ir.TransitionTarget:
		switch d := p.Lookup(t.Of).(type) {
		case ir.State:
			return d.Name
		case ir.Classify:
			if d.DecidedBy == ir.DecidedPredicate {
				return d.Name
			}
			if states, ok := d.SubjectStates(); ok && len(states) == 1 {
				return states[0]
			}
		}
	}
	return ""
}

// Signature は op メソッドの引数・戻り値テキスト（先頭 ctx、末尾 error）を返す（GO_REQ6）。
func Signature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string) {
	results = "error"
	if ret := GoType(op.Returns, imports); ret != "" {
		results = "(" + ret + ", error)"
	}
	return unitParams(op.Params, imports, reserved), results
}

// ReadSignature は read メソッドの引数・戻り値テキストを返す（GO_REQ7）。
func ReadSignature(r *ir.Read, imports *Imports, reserved map[string]bool) (params, results string) {
	return unitParams(r.Params, imports, reserved), "(" + GoType(r.Returns, imports) + ", error)"
}

// EffectSignature は効果メソッドの引数・戻り値テキストを返す（GO_REQ7）。
func EffectSignature(e *ir.Effect, imports *Imports, reserved map[string]bool) (params, results string) {
	return unitParams(e.Params, imports, reserved), "error"
}

// BuiltinSignature は直接呼び出し組み込み効果メソッドの引数・戻り値テキストを返す（GO_REQ7）。
func BuiltinSignature(s *ir.State, operation string, imports *Imports) (params, results string) {
	params = "ctx " + qualify(imports, "context", "context") + ".Context"
	if BuiltinTakesValue(operation) {
		params += ", " + ir.DirectEffectParam + " " + GoType(s.Element, imports)
	}
	return params, "error"
}

func BuiltinTakesValue(operation string) bool { return operation != ir.Text(ir.OpDelete) }

func unitParams(ps []ir.OpParam, imports *Imports, reserved map[string]bool) string {
	out := []string{"ctx " + qualify(imports, "context", "context") + ".Context"}
	for _, p := range ps {
		out = append(out, LocalName(p.Name, reserved)+" "+GoType(p.Type, imports))
	}
	return strings.Join(out, ", ")
}

// SeamSignature は継ぎ目メソッドの引数（末尾に body コールバック）・戻り値テキストを返す（GO_REQ10）。
func SeamSignature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string) {
	params, results = Signature(op, imports, reserved)
	fn := "func(" + params + ")"
	if results != "" {
		fn += " " + results
	}
	return params + ", " + SeamBodyParam(op, reserved) + " " + fn, results
}

// SeamBodyParam は op 引数と衝突しない body 引数名を返す（GO_REQ10）。
func SeamBodyParam(op *ir.Op, reserved map[string]bool) string {
	used := map[string]bool{"ctx": true}
	for _, p := range op.Params {
		used[LocalName(p.Name, reserved)] = true
	}
	name := "body"
	for used[name] {
		name += "_"
	}
	return name
}

func eachCall(w *ir.Wiring, fn func(c *ir.Call)) {
	expr := func(e ir.Expr) {
		switch x := e.(type) {
		case ir.CallExpr:
			fn(&x.Call)
		case ir.MatchExpr:
			for j := range x.Match.Arms {
				if ce, ok := x.Match.Arms[j].Body.(ir.CallExpr); ok {
					fn(&ce.Call)
				}
			}
		}
	}
	ir.WalkStatements(w.Statements, func(st ir.Statement) {
		if e, ok := ir.StatementExpr(st); ok {
			expr(e)
		}
	})
}

func eachMatch(w *ir.Wiring, fn func(m *ir.Match)) {
	ir.WalkStatements(w.Statements, func(st ir.Statement) {
		if e, ok := ir.StatementExpr(st); ok {
			if m, isMatch := e.(ir.MatchExpr); isMatch {
				fn(&m.Match)
			}
		}
	})
}

// SeamDecorators は s.Seams に現れるデコレータ FQN を初出順で返す（GO_REQ12）。
func SeamDecorators(s *Shape) []string {
	var out []string
	for _, sm := range s.Seams {
		if !contains(out, sm.Decorator) {
			out = append(out, sm.Decorator)
		}
	}
	return out
}

func hasLayer(layers []Layer, decorator string) bool {
	for _, l := range layers {
		if l.Decorator == decorator {
			return true
		}
	}
	return false
}

func contains(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}
