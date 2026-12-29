package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// readAtoms は未読・非 pinned の状態を `let <name> = self.<state>.get()?;` で読み出す（RUST_REQ8）。
func (w *wiringBody) readAtoms(atoms []ir.Atom) []string {
	w.states = map[string]string{}
	for state, name := range w.pinned {
		w.states[state] = name
	}
	var lines []string
	for _, state := range w.e.atomStates(atoms) {
		if _, read := w.states[state]; read {
			continue
		}
		var u *unit
		for _, x := range w.e.units {
			if x.state != nil && x.state.Name == state {
				u = x
			}
		}
		if u == nil {
			w.internal("状態 %s の単位が、名前空間 %s にない", state, w.e.view.Viewer)
			continue
		}
		name := rustlang.Ident(short(state))
		for w.visible(name) || w.avoid[name] {
			name += "_"
		}
		w.states[state] = name
		lines = append(lines, "let "+name+" = self."+u.param+".get()?;")
	}
	return lines
}

func (w *wiringBody) visible(name string) bool {
	for _, scope := range w.scopes {
		for _, l := range scope {
			if l.rust == name {
				return true
			}
		}
	}
	return false
}

func (e *emitter) emitted(fqn string) bool {
	for _, o := range e.ops {
		if o.Name == fqn {
			return true
		}
	}
	return false
}

func (w *wiringBody) noForm(from, to ir.Type) {
	w.e.errorf(codeNoForm, w.o.Name, "op %s の配線の本体が、型を unknown にそろえる式を持つ（%s: %s を %s に）。トランスパイラ rust は、まだ、その Rust の形を持たない", w.o.Name, w.where, displayOrVoid(from), displayOrVoid(to))
}

func displayOrVoid(t ir.Type) string {
	if t == nil {
		return "（値なし）"
	}
	return typeDisplay(t)
}

// alignsToUnknown は非 unknown 型を unknown（およびその optional / array）へ渡す式か判定する（RUST_REQ22）。
func alignsToUnknown(from, to ir.Type) bool {
	if from == nil || to == nil {
		return false
	}
	for {
		from, to = stripCase(from), stripCase(to)
		if o, ok := to.(ir.OptionalType); ok {
			to = o.Of
			if fo, ok := from.(ir.OptionalType); ok {
				from = fo.Of
			}
			continue
		}
		ta, toArray := to.(ir.ArrayType)
		fa, fromArray := from.(ir.ArrayType)
		if toArray && fromArray {
			from, to = fa.Of, ta.Of
			continue
		}
		break
	}
	return isUnknown(to) && !isUnknown(from)
}

func isUnknown(t ir.Type) bool {
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreUnknown
}

func (e *emitter) returnType(t ir.Type, at string) string {
	if t == nil {
		return "()"
	}
	return e.rustType(t, at)
}

// call は `?` 付与前の呼び出し式と戻り型・非復帰フラグを返す（RUST_REQ8）。
func (w *wiringBody) call(c *ir.Call) (expr string, returns ir.Type, never, ok bool) {
	e := w.e
	if len(c.Bound) > 0 {
		w.unimplemented("bind で埋まる位置を持つ呼び出し")
		return "", nil, false, false
	}
	var target string
	var params []ir.OpParam
	switch callee := c.Callee.(type) {
	case ir.OpCallee:
		op, isOp := ir.As[ir.Op](e.lookup(callee.Op))
		if !isOp {
			w.internal("呼ぶ op %s の宣言がない", callee.Op)
			return "", nil, false, false
		}
		target = "self." + rustlang.Ident(short(op.Name))
		if m := e.declNS[callee.Op]; m != e.view.Viewer {
			d := e.depOf[m]
			if d == nil {
				e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s の名前空間 %s の口がない（生成器の不具合）", w.o.Name, callee.Op, m)
				return "", nil, false, false
			}
			target = "self." + d.param + "." + rustlang.Ident(short(op.Name))
		} else if !e.emitted(op.Name) {
			e.errorf(codeInternal, w.o.Name, "op %s が呼ぶ op %s が、N の op にない（生成器の不具合）", w.o.Name, callee.Op)
			return "", nil, false, false
		}
		params, returns, never = op.Params, op.Returns, ir.IsNever(op.Returns)
	case ir.ReadCallee:
		r, isRead := ir.As[ir.Read](e.lookup(callee.Read))
		u := e.unitOf[callee.Read]
		if !isRead || u == nil {
			w.internal("呼ぶ read %s の、状態の単位が、名前空間 %s にない", callee.Read, e.view.Viewer)
			return "", nil, false, false
		}
		target, params, returns = "self."+u.param+"."+rustlang.Ident(short(r.Name)), r.Params, r.Returns
	case ir.EffectCallee:
		switch x := callee.Effect.(type) {
		case ir.NamedEffect:
			fx, isEffect := ir.As[ir.Effect](e.lookup(x.Effect))
			u := e.unitOf[x.Effect]
			if !isEffect || u == nil {
				w.internal("呼ぶ効果 %s の、宛先の単位が、名前空間 %s にない", x.Effect, e.view.Viewer)
				return "", nil, false, false
			}
			target, params = "self."+u.param+"."+rustlang.Ident(short(fx.Name)), fx.Params
		case ir.DirectEffect:
			u := e.stateUnit(x.State)
			if u == nil {
				w.internal("直に呼ぶ組み込みの効果 %s の、状態の単位が、名前空間 %s にない", ir.Text(callee.Effect), e.view.Viewer)
				return "", nil, false, false
			}
			target, params = "self."+u.param+"."+ir.Text(x.Operation), directParams(u.state, x.Operation)
		}
	default:
		w.unimplemented("本体のあるデコレータの中の、包んだ関数の呼び出し")
		return "", nil, false, false
	}
	args := make([]string, 0, len(params))
	for _, p := range params {
		var arg *ir.CallArg
		for i := range c.Args {
			if c.Args[i].Param == p.Name {
				arg = &c.Args[i]
			}
		}
		if arg == nil {
			args = append(args, "&None")
			continue
		}
		w.where = "引数 " + p.Name
		args = append(args, w.argument(arg.Value, p.Type, arg.Arm))
	}
	return target + "(" + strings.Join(args, ", ") + ")", returns, never, true
}

func (e *emitter) stateUnit(fqn string) *unit {
	for _, u := range e.units {
		if u.state != nil && u.state.Name == fqn {
			return u
		}
	}
	return nil
}

func directParams(st *ir.State, op ir.Operation) []ir.OpParam {
	if op == ir.OpDelete && st.Shape == ir.StateNullable {
		return nil
	}
	return []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
}
