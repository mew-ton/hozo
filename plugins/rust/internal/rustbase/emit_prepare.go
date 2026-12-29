package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"sort"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (e *emitter) prepare() {
	e.p = &e.view.Program
	e.ns = e.p.Namespace(e.view.Viewer)
	e.declNS = map[string]string{}
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := e.declNS[ir.NameOf(d)]; !dup {
				e.declNS[ir.NameOf(d)] = e.p.Namespaces[i].Name
			}
		}
	}
	files := map[string]bool{}
	for _, f := range e.view.Files {
		files[f] = true
	}
	byOwner := map[string]*unit{}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.State:
			st := x
			u := &unit{state: &st, typeName: rustlang.StateUnitName(st.Name)}
			byOwner[st.Name] = u
			e.units = append(e.units, u)
		case ir.Classify:
			if _, ofStates := x.SubjectStates(); ofStates && x.DecidedBy == ir.DecidedPredicate {
				c := x
				u := &unit{classify: &c, typeName: rustlang.StateUnitName(c.Name)}
				byOwner[c.Name] = u
				e.units = append(e.units, u)
			}
		}
	}
	e.unitOf = map[string]*unit{}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Read:
			if x.Implicit {
				continue // implicit read fn は、何も出さない（RUST_REQ1）
			}
			if u := byOwner[ir.Val(x.State)]; u != nil && u.state != nil {
				r := x
				u.reads = append(u.reads, &r)
				e.unitOf[x.Name] = u
			} else {
				e.errorf(codeInternal, x.Name, "read %s の読む状態 %s の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", x.Name, ir.Val(x.State), e.view.Viewer)
			}
		case ir.Effect:
			if x.Implicit {
				continue // implicit effect fn は、何も出さない
			}
			owner := e.effectUnitOwner(&x)
			if u := byOwner[owner]; u != nil {
				x := x
				u.effects = append(u.effects, &x)
				e.unitOf[x.Name] = u
			} else {
				e.errorf(codeInternal, x.Name, "effect %s の宛先の単位（%s）が、名前空間 %s にない（検査を通った IR には来ないはずの形）", x.Name, owner, e.view.Viewer)
			}
		}
	}
	e.inUnit = map[string]bool{}
	e.depOf = map[string]*dep{}
	e.direct = map[string]map[string]bool{}
	called := map[string]bool{}
	matched := map[string]bool{} // 単位の対象の配線が match に使う分類
	for _, d := range e.ns.Decls {
		if o, ok := ir.As[ir.Op](d); ok && files[o.Span.File] && opEmitted(o) {
			e.inUnit[o.Name] = true
			if o.Body == nil {
				// calls op の calls 要素も配線呼び出しと同様に依存に数える（RUST_REQ7）
				for _, c := range o.Calls {
					switch callee := c.(type) {
					case ir.OpCallee:
						called[callee.Op] = true
					case ir.EffectCallee:
						if x, isDirect := callee.Effect.(ir.DirectEffect); isDirect {
							if e.direct[x.State] == nil {
								e.direct[x.State] = map[string]bool{}
							}
							e.direct[x.State][ir.Text(x.Operation)] = true
						}
					}
				}
			}
			if o.Body != nil {
				ir.WalkStatements(o.Body.Statements, func(st ir.Statement) {
					if x, hasExpr := ir.StatementExpr(st); hasExpr {
						if mx, isMatch := x.(ir.MatchExpr); isMatch {
							matched[mx.Match.Classify] = true
						}
					}
				})
				eachCall(o.Body, func(c *ir.Call) {
					switch callee := c.Callee.(type) {
					case ir.OpCallee:
						called[callee.Op] = true
					case ir.EffectCallee:
						if x, isDirect := callee.Effect.(ir.DirectEffect); isDirect {
							if e.direct[x.State] == nil {
								e.direct[x.State] = map[string]bool{}
							}
							e.direct[x.State][ir.Text(x.Operation)] = true
						}
					}
				})
			}
		}
	}
	for _, d := range e.ns.Decls {
		if o, ok := ir.As[ir.Op](d); ok && opEmitted(o) && (e.inUnit[o.Name] || called[o.Name]) {
			e.ops = append(e.ops, o)
		}
	}
	for fqn := range called {
		if m, known := e.declNS[fqn]; known && m != e.view.Viewer && e.depOf[m] == nil {
			d := &dep{namespace: m}
			d.typeName, _ = rustlang.DepName(m)
			if ns := e.p.Namespace(m); ns != nil {
				for _, decl := range ns.Decls {
					if o, ok := ir.As[ir.Op](decl); ok && called[o.Name] {
						d.ops = append(d.ops, o)
					}
				}
			}
			e.depOf[m] = d
			e.deps = append(e.deps, d)
		}
	}
	sort.Slice(e.deps, func(i, j int) bool { return e.deps[i].namespace < e.deps[j].namespace })
	used := map[string]*predicate{}
	for fqn := range matched {
		if cl, ok := ir.As[ir.Classify](e.lookup(fqn)); ok && cl.DecidedBy == ir.DecidedPredicate && cl.SubjectType() != nil {
			used[cl.Name] = &predicate{classify: cl}
		}
	}
	usedBy := map[*unit]map[string]bool{}
	for _, u := range e.units {
		for _, x := range u.effects {
			for _, p := range x.Params {
				if _, cl := e.checkedParam(p); cl != nil {
					if used[cl.Name] == nil {
						used[cl.Name] = &predicate{classify: cl}
					}
					if usedBy[u] == nil {
						usedBy[u] = map[string]bool{}
					}
					usedBy[u][cl.Name] = true
				}
			}
		}
	}
	var fqns []string
	for fqn := range used {
		fqns = append(fqns, fqn)
	}
	sort.Strings(fqns)
	for _, fqn := range fqns {
		e.predicates = append(e.predicates, used[fqn])
	}
	e.nameParams()
	for _, u := range e.units {
		taken := map[string]bool{"inner": true}
		for _, pr := range e.predicates {
			if !usedBy[u][pr.classify.Name] {
				continue
			}
			field := pr.param
			for taken[field] {
				field += "_"
			}
			taken[field] = true
			u.checks = append(u.checks, unitCheck{predicate: pr, field: field})
		}
	}
}

// checkedParam は効果入口で述語検証が必要な絞り込み引数かを返す（RUST_REQ7）。
func (e *emitter) checkedParam(p ir.OpParam) (ir.CaseType, *ir.Classify) {
	ct, isCase := p.Type.(ir.CaseType)
	if !isCase {
		return ct, nil
	}
	cl, ok := ir.As[ir.Classify](e.lookup(ct.Classify))
	if !ok || cl.DecidedBy != ir.DecidedPredicate || cl.SubjectType() == nil {
		return ct, nil
	}
	return ct, cl
}

func (e *emitter) casesPath(c *ir.Classify, at string) string {
	return e.typePath(c.Name, at) + "Cases"
}

// nameParams は Impl::new 引数・Impl フィールド名を予約語・衝突回避付きで確定する（RUST_REQ7）。
func (e *emitter) nameParams() {
	taken := map[string]bool{}
	if len(e.leaves()) > 0 {
		taken["leaves"] = true
	}
	for _, u := range e.units {
		u.param = rustlang.Ident(short(u.owner()))
		for taken[u.param] {
			u.param += "_"
		}
		taken[u.param] = true
	}
	for _, pr := range e.predicates {
		pr.param = rustlang.Ident(short(pr.classify.Name))
		for taken[pr.param] {
			pr.param += "_"
		}
		taken[pr.param] = true
	}
	for _, d := range e.deps {
		_, d.param = rustlang.DepName(d.namespace)
		for taken[d.param] {
			d.param += "_"
		}
		taken[d.param] = true
	}
	for _, o := range e.ops {
		if len(e.seamsOf(o)) > 0 {
			e.seamsParam = "seams"
			for taken[e.seamsParam] {
				e.seamsParam += "_"
			}
			break
		}
	}
}

type seam struct {
	method     string // Seams のメソッドの名前（<op>_<デコレータ>）
	decorator  string // デコレータの FQN
	transpiler string // 継ぎ目を宣言したトランスパイラの名前
}

func (e *emitter) seamsOf(o *ir.Op) []seam {
	if !e.inUnit[o.Name] {
		return nil
	}
	var out []seam
	for _, app := range o.Decorators {
		transpiler, has := e.view.Config.Seams[app.Decorator]
		if !has {
			continue
		}
		method := rustlang.SeamMethod(o.Name, app.Decorator)
		out = append(out, seam{method: method, decorator: app.Decorator, transpiler: transpiler})
	}
	return out
}

func (u *unit) owner() string {
	if u.classify != nil {
		return u.classify.Name
	}
	return u.state.Name
}

func (u *unit) kind() string {
	if u.classify != nil {
		return "状態の分類"
	}
	return "状態"
}

// effectUnitOwner は効果の宛先となる状態単位の持ち主 FQN を返す（RUST_REQ7）。
func (e *emitter) effectUnitOwner(x *ir.Effect) string {
	switch t := x.Target.(type) {
	case ir.BuiltinTarget:
		return t.State
	case ir.TransitionTarget:
		if c, ok := ir.As[ir.Classify](e.lookup(t.Of)); ok && c.DecidedBy != ir.DecidedPredicate {
			if states, _ := c.SubjectStates(); len(states) == 1 {
				return states[0]
			}
		}
		return t.Of
	}
	return ""
}
