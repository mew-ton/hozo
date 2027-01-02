package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func statesOfAtom(a ir.Atom, out *[]string) {
	switch x := a.(type) {
	case ir.StateAtom:
		addUnique(out, x.State)
	case ir.RecordAtom:
		for _, fd := range x.Fields {
			statesOfAtom(fd.Value, out)
		}
	case ir.ListAtom:
		for _, it := range x.Items {
			statesOfAtom(it.Value, out)
		}
	case ir.CoalesceAtom:
		statesOfAtom(x.Value, out)
		statesOfAtom(x.Fallback, out)
	}
}

func statesOfCall(c *ir.Call, out *[]string) {
	for _, a := range c.Args {
		statesOfAtom(a.Value, out)
	}
	for _, bp := range c.Bound {
		addUnique(out, bp.State)
	}
}

func addUnique(out *[]string, s string) {
	for _, x := range *out {
		if x == s {
			return
		}
	}
	*out = append(*out, s)
}

// read は使用直前に状態の単位の Get で状態を読む（既読状態は同一変数へ再代入、skip は除外: GO_REQ8）。
func (b *bodyGen) read(states []string, skip map[string]bool) {
	for _, fqn := range states {
		if skip[fqn] || b.pinned[fqn] {
			continue
		}
		u, ok := b.e.units[fqn]
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線が読む状態 %s が、名前空間 %s の状態の単位でない（検査を通った IR には来ないはずの形）", b.op.Name, fqn, b.e.view.Viewer)
			continue
		}
		get := "o." + u.Param + ".Get(ctx)"
		if v, declared := b.stateVar(fqn); declared {
			b.line(v + ", err = " + get)
		} else {
			name := short(fqn)
			v = b.fresh(strings.ToLower(name[:1]) + name[1:])
			b.scopes[len(b.scopes)-1].states[fqn] = v
			b.line(v + ", err := " + get)
		}
		b.fail()
	}
}

type callInfo struct {
	expr  string
	ret   ir.Type // 呼ぶ先の戻り値の型（void と never の op と、効果は nil）
	never bool    // 「返らない」呼び出し（never を返す op）
}

// target は op / read / effect / 直接効果の統一的な呼び出し先情報（GO_REQ8）。
type target struct {
	recv   string       // メソッドの前: `o.`（同じ名前空間の op）、`o.<名前空間の引数名>.`、`o.<状態の単位の引数名>.`
	method string       // メソッドの名前
	params []ir.OpParam // ctx の後ろの引数の並び（Op.params、Read.params、Effect.params。直に呼ぶ組み込みの効果は、value 一つか、なし）
	ret    ir.Type      // 戻り値の型（void と never の op と、効果は nil）
	never  bool         // never を返す op か
	isOp   bool         // op か（bind で埋まる位置を持つのは、op の呼び出しだけ）
}

func (b *bodyGen) targetOf(c *ir.Call) (target, bool) {
	if _, ok := c.Callee.(ir.ProceedCallee); ok {
		t := target{never: ir.IsNever(b.op.Returns)}
		if b.op.Returns != nil && !t.never {
			t.ret = b.op.Returns
		}
		return t, true
	}
	return b.e.calleeTarget(c.Callee, b.op.Name)
}

func (e *emitter) calleeTarget(callee ir.Callee, owner string) (target, bool) {
	unit := func(fqn string) (string, bool) {
		u, ok := e.units[fqn]
		if !ok {
			e.errorf(codeInternal, owner, "op %s の配線が呼ぶ %s の宛先の状態 %s が、名前空間 %s の状態の単位でない（検査を通った IR には来ないはずの形）", owner, callee, fqn, e.view.Viewer)
			return "", false
		}
		return "o." + u.Param + ".", true
	}
	switch callee := callee.(type) {
	case ir.OpCallee:
		o := e.op(callee.Op)
		if o == nil {
			break
		}
		t := target{recv: "o.", method: golang.MethodName(o.Name), params: o.Params, isOp: true, never: ir.IsNever(o.Returns)}
		if ns := e.declNS[o.Name]; ns != e.view.Viewer {
			t.recv = "o." + e.fields.deps[ns] + "."
		}
		if o.Returns != nil && !t.never {
			t.ret = o.Returns
		}
		return t, true
	case ir.ReadCallee:
		r := e.read(callee.Read)
		u, placed := e.unitOf[callee.Read]
		if r == nil || !placed {
			break
		}
		return target{recv: "o." + u.Param + ".", method: golang.MethodName(r.Name), params: r.Params, ret: r.Returns}, true
	case ir.EffectCallee:
		switch fx := callee.Effect.(type) {
		case ir.NamedEffect:
			x := e.effect(fx.Effect)
			u, placed := e.unitOf[fx.Effect]
			if x == nil || !placed {
				break
			}
			return target{recv: "o." + u.Param + ".", method: golang.MethodName(x.Name), params: x.Params}, true
		case ir.DirectEffect:
			st, ok := ir.As[ir.State](e.lookup(fx.State))
			if !ok {
				break
			}
			recv, ok := unit(fx.State)
			if !ok {
				return target{}, false
			}
			t := target{recv: recv, method: golang.BuiltinMethod(ir.Text(fx.Operation))}
			if golang.BuiltinTakesValue(ir.Text(fx.Operation)) {
				t.params = []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
			}
			return t, true
		}
	}
	e.errorf(codeInternal, owner, "op %s の配線が呼ぶ %v が Program にないか、その状態の単位が名前空間 %s にない（検査を通った IR には来ないはずの形）", owner, callee, e.view.Viewer)
	return target{}, false
}

// call は呼び出し式を生成する（bind 状態は事前に read 済み前提: GO_REQ8）。
func (b *bodyGen) call(c *ir.Call) callInfo {
	e := b.e
	t, ok := b.targetOf(c)
	if !ok {
		return callInfo{expr: "nil"}
	}
	if c.IsProceed() {
		return callInfo{expr: b.proceed, ret: t.ret, never: t.never}
	}
	var bounds []boundValue
	if t.isOp { // bind は、read と効果の引数を埋めない
		for _, bp := range c.Bound {
			st, ok := ir.As[ir.State](e.lookup(bp.State))
			v, read := b.stateVar(bp.State)
			if !ok || !read || len(bp.Path) == 0 {
				continue
			}
			bounds = append(bounds, boundValue{path: bp.Path, expr: v, typ: st.Type})
		}
	}
	args := []string{"ctx"}
	for _, p := range t.params {
		var written ir.Atom
		var into *ir.ArmRef
		for i := range c.Args {
			if c.Args[i].Param == p.Name {
				written, into = c.Args[i].Value, c.Args[i].Arm
			}
		}
		var whole *boundValue
		below := false
		for i := range bounds {
			if bounds[i].path[0] != p.Name {
				continue
			}
			if len(bounds[i].path) == 1 {
				whole = &bounds[i]
			} else {
				below = true
			}
		}
		arg := ""
		switch {
		case whole != nil: // 位置が引数そのもの
			arg = b.convert(whole.expr, whole.typ, p.Type)
		case written != nil:
			arg = b.placed(written, p.Type, into, []string{p.Name}, bounds)
		case below: // 渡されていない引数の中のフィールド
			arg = b.record(nil, p.Type, []string{p.Name}, bounds)
		default: // 渡されていない省略可能な引数
			arg = "nil"
		}
		args = append(args, arg)
	}
	var callee *ir.Op
	if op, isOp := c.Callee.(ir.OpCallee); isOp && t.isOp {
		callee, _ = ir.As[ir.Op](e.lookup(op.Op))
	}
	expr := b.wrapCall(c, callee, t.recv+t.method, strings.Join(args, ", "))
	return callInfo{expr: expr, ret: t.ret, never: t.never}
}

// throwValue は throw が生成する例外値の式を返す（GO_REQ8）。
func (b *bodyGen) throwValue(t *ir.ThrowBody) string {
	if t.Caught != nil {
		// throw e は受けたエラーを包み直さずそのまま返す
		cv, ok := b.catchOf(ir.Val(t.Caught))
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線の throw %s が、catch のブロックの外にある（検査を通った IR には来ないはずの形）", b.op.Name, ir.Val(t.Caught))
			return "nil"
		}
		return cv.err
	}
	typ := b.f.goType(ir.Ref(t.Exception))
	x, ok := ir.As[ir.Exception](b.e.lookup(t.Exception))
	if !ok {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線が投げる %s が Program にない（検査を通った IR には来ないはずの形）", b.op.Name, t.Exception)
		return "nil"
	}
	var fields, args []string
	if x.Shape != nil && x.Body != nil {
		for _, a := range golang.ExceptionAmbients(b.e.p, x) {
			args = append(args, b.ambient(&ir.AmbientAtom{Ambient: a.FQN}, a.Type))
		}
	}
	for _, p := range x.Params {
		value := "nil"
		for i := range t.Args {
			if t.Args[i].Param == p.Name {
				value = b.placed(t.Args[i].Value, p.Type, t.Args[i].Arm, nil, nil)
			}
		}
		fields = append(fields, golang.FieldName(p.Name)+": "+value)
		args = append(args, value)
	}
	if x.Shape != nil && x.Body != nil {
		ctor := "New" + typ
		if i := strings.LastIndex(typ, "."); i >= 0 {
			ctor = typ[:i+1] + "New" + typ[i+1:]
		}
		return ctor + "(" + strings.Join(args, ", ") + ")"
	}
	return typ + "{" + strings.Join(fields, ", ") + "}"
}
