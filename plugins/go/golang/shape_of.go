package golang

import (
	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func shapeOf(p *ir.Program, viewer string, inUnit func(*ir.Op) bool, seams map[string]string) *Shape {
	s := &Shape{}
	if p == nil {
		return s
	}
	ns := p.Namespace(viewer)
	if ns == nil {
		return s
	}
	declNS := map[string]string{}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d != nil {
				if _, dup := declNS[ir.Base(d).Name]; !dup {
					declNS[ir.Base(d).Name] = p.Namespaces[i].Name
				}
			}
		}
	}

	called := map[string]bool{}
	depOps := map[string]map[string]bool{}         // 別の名前空間 → 呼ぶ op
	builtins := map[string]map[ir.Operation]bool{} // 基底の状態 → 直に呼ぶ操作
	classifies := map[string]bool{}
	// calls op の calls 要素も配線からの呼び出しと同様に依存に数える（GO_REQ7）
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !HasCallsPort(o, inUnit(o)) {
			continue
		}
		for _, callee := range o.Calls {
			switch callee := callee.(type) {
			case ir.OpCallee:
				called[callee.Op] = true
				if m, known := declNS[callee.Op]; known && m != viewer {
					if depOps[m] == nil {
						depOps[m] = map[string]bool{}
					}
					depOps[m][callee.Op] = true
				}
			case ir.EffectCallee:
				if direct, ok := callee.Effect.(ir.DirectEffect); ok {
					if builtins[direct.State] == nil {
						builtins[direct.State] = map[ir.Operation]bool{}
					}
					builtins[direct.State][direct.Operation] = true
				}
			}
		}
	}
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || o.Body == nil || !inUnit(o) || !Emitted(o) {
			continue
		}
		eachCall(o.Body, func(c *ir.Call) {
			switch callee := c.Callee.(type) {
			case ir.OpCallee:
				name := callee.Op
				called[name] = true
				if m, known := declNS[name]; known && m != viewer {
					if depOps[m] == nil {
						depOps[m] = map[string]bool{}
					}
					depOps[m][name] = true
				}
			case ir.EffectCallee:
				// 直接呼び出しの組み込み効果のみ Builtins に足す（read / 宣言効果は呼び出し有無に関わらず全件単位に含める）
				if direct, ok := callee.Effect.(ir.DirectEffect); ok {
					if builtins[direct.State] == nil {
						builtins[direct.State] = map[ir.Operation]bool{}
					}
					builtins[direct.State][direct.Operation] = true
				}
			}
		})
		eachMatch(o.Body, func(m *ir.Match) {
			c, ok := ir.As[ir.Classify](p.Lookup(m.Classify))
			if !ok || c.DecidedBy != ir.DecidedPredicate {
				return
			}
			if _, isState := c.SubjectStates(); !isState {
				classifies[c.Name] = true
			}
		})
	}
	// 本体付きデコレータの本体も対象 op の配線として依存を数える
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !inUnit(o) || !Emitted(o) {
			continue
		}
		for _, app := range o.Decorators {
			dec, ok := OpDecorator(p, app.Decorator)
			if !ok || dec.Body == nil {
				continue
			}
			eachCall(dec.Body, func(c *ir.Call) {
				switch callee := c.Callee.(type) {
				case ir.OpCallee:
					name := callee.Op
					called[name] = true
					if m, known := declNS[name]; known && m != viewer {
						if depOps[m] == nil {
							depOps[m] = map[string]bool{}
						}
						depOps[m][name] = true
					}
				case ir.EffectCallee:
					if direct, ok := callee.Effect.(ir.DirectEffect); ok {
						if builtins[direct.State] == nil {
							builtins[direct.State] = map[ir.Operation]bool{}
						}
						builtins[direct.State][direct.Operation] = true
					}
				}
			})
			eachMatch(dec.Body, func(m *ir.Match) {
				c, ok := ir.As[ir.Classify](p.Lookup(m.Classify))
				if !ok || c.DecidedBy != ir.DecidedPredicate {
					return
				}
				if _, isState := c.SubjectStates(); !isState {
					classifies[c.Name] = true
				}
			})
		}
	}

	units := map[string]int{} // FQN → s.States の添字
	for _, d := range ns.Decls {
		switch x := d.(type) {
		case ir.State:
			u := StateUnit{FQN: x.Name, TypeName: StateUnitName(x.Name), Shape: ir.Text(x.Shape)}
			for _, operation := range builtinOrder {
				if builtins[x.Name][operation] {
					u.Builtins = append(u.Builtins, ir.Text(operation))
				}
			}
			units[x.Name] = len(s.States)
			s.States = append(s.States, u)
		case ir.Classify:
			if _, isState := x.SubjectStates(); !isState || x.DecidedBy != ir.DecidedPredicate {
				continue
			}
			u := StateUnit{FQN: x.Name, TypeName: StateUnitName(x.Name)}
			for _, c := range x.Cases {
				u.Predicates = append(u.Predicates, c.Name)
			}
			units[x.Name] = len(s.States)
			s.States = append(s.States, u)
		}
	}
	// 単位が N にない異常 IR は配置せず基底側で GO-INTERNAL を報告する
	for _, d := range ns.Decls {
		switch x := d.(type) {
		case ir.Read:
			if x.Implicit {
				continue // implicit read fn は、何も出さない（GO_REQ1）
			}
			if i, ok := units[ir.Val(x.State)]; ok {
				s.States[i].Reads = append(s.States[i].Reads, x.Name)
			}
		case ir.Effect:
			if x.Implicit {
				continue // implicit effect fn は、何も出さない
			}
			if i, ok := units[effectUnit(p, &x)]; ok {
				s.States[i].Effects = append(s.States[i].Effects, x.Name)
			}
		}
	}

	for _, d := range ns.Decls {
		if x, ok := ir.As[ir.Effect](d); ok && !x.Implicit {
			for _, c := range CheckedParams(p, x) {
				classifies[c.Classify] = true
			}
		}
	}

	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !Emitted(o) {
			continue
		}
		target := inUnit(o)
		if !target && !called[o.Name] {
			continue
		}
		os := OpShape{FQN: o.Name, Method: MethodName(o.Name), Exported: o.Exported, Place: place(o, target), Calls: HasCallsPort(o, target)}
		if target {
			for _, app := range o.Decorators {
				// 本体付きデコレータは継ぎ目宣言があっても本体展開として扱う（競合は基底が GO_REQ21 で報告）
				if dec, ok := OpDecorator(p, app.Decorator); ok && dec.Body != nil {
					if !hasLayer(os.Layers, app.Decorator) {
						os.Layers = append(os.Layers, Layer{Decorator: app.Decorator, Bodied: true, Method: WrapMethod(o.Name, app.Decorator), Args: app.Args})
					}
					continue
				}
				if _, has := seams[app.Decorator]; has && !contains(os.Seams, app.Decorator) {
					os.Seams = append(os.Seams, app.Decorator)
					os.Layers = append(os.Layers, Layer{Decorator: app.Decorator, Method: SeamMethod(o.Name, app.Decorator), Args: app.Args})
					s.Seams = append(s.Seams, Seam{Op: o.Name, Decorator: app.Decorator, Transpiler: seams[app.Decorator],
						Method: SeamMethod(o.Name, app.Decorator)})
				}
			}
			if len(os.Layers) > 0 && (os.Place == Wiring || os.Place == Never) {
				os.Body = BodyName(o.Name)
			}
		}
		if os.Place == Leaf {
			s.Leaves = append(s.Leaves, o.Name)
		}
		s.Ops = append(s.Ops, os)
	}

	for fqn := range classifies {
		s.Classify = append(s.Classify, fqn)
	}
	sort.Strings(s.Classify)
	var deps []string
	for m := range depOps {
		deps = append(deps, m)
	}
	sort.Strings(deps)
	for _, m := range deps {
		typeName, param := DepName(m)
		dep := Dep{Namespace: m, TypeName: typeName, Param: param}
		if other := p.Namespace(m); other != nil {
			for _, d := range other.Decls {
				if o, ok := ir.As[ir.Op](d); ok && depOps[m][o.Name] {
					dep.Ops = append(dep.Ops, o.Name)
				}
			}
		}
		s.Deps = append(s.Deps, dep)
	}

	// New 本体で `&ops{...}` を書くため引数名 ops を予約する（GO_REQ7）
	taken := map[string]bool{"ops": true}
	hasInner := false
	for _, o := range s.Ops {
		hasInner = hasInner || !o.Exported
	}
	if hasInner {
		// 分割出力の入口 New が inner.New(...) を呼ぶため引数名 inner を予約する
		taken[innerDir] = true
	}
	param := func(name, typ string) string {
		name = LocalName(lowerFirst(name), nil)
		for taken[name] {
			name += "_"
		}
		taken[name] = true
		s.New = append(s.New, Param{Name: name, Type: typ})
		return name
	}
	if len(s.Leaves) > 0 {
		param("leaves", "Leaves")
	}
	for i := range s.States {
		s.States[i].Param = param(short(s.States[i].FQN), s.States[i].TypeName)
	}
	for _, fqn := range s.Classify {
		param(short(fqn), TypeName(fqn, declNS[fqn])+"Cases")
	}
	for i := range s.Deps {
		s.Deps[i].Param = param(s.Deps[i].Param, s.Deps[i].TypeName)
	}
	if len(s.Seams) > 0 {
		param("seams", "Seams")
	}
	return s
}
