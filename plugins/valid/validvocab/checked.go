package validvocab

import "github.com/mew-ton/hozo/plugins/language/go/ir"

// Checked は検証が必要な scalar / model / union（arms）の FQN 集合を不動点計算で求める。
func Checked(p *ir.Program) map[string]bool {
	has := map[string]bool{}
	if p == nil {
		return has
	}
	decls := map[string]ir.Decl{}
	var order []ir.Decl
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := decls[ir.Base(d).Name]; dup {
				continue
			}
			decls[ir.Base(d).Name] = d
			order = append(order, d)
		}
	}
	// 自身に直接付いた制約
	for _, d := range order {
		switch x := d.(type) {
		case ir.Scalar:
			if constrained(x.Decorators) {
				has[x.Name] = true
			}
		case ir.Model:
			if viewSynthesized(&x, decls) {
				continue
			}
			for _, f := range x.Fields {
				if constrained(f.Decorators) {
					has[x.Name] = true
				}
			}
		}
	}
	// 継承・フィールド・union アーム経由の伝播を不動点まで繰り返す
	for changed := true; changed; {
		changed = false
		for _, d := range order {
			name := ir.Base(d).Name
			if has[name] {
				continue
			}
			hit := false
			switch x := d.(type) {
			case ir.Scalar:
				r, ok := x.Base.(ir.RefType)
				hit = ok && has[r.Target]
			case ir.Model:
				if viewSynthesized(&x, decls) {
					continue
				}
				for _, f := range x.Fields {
					if r, ok := Through(p, f.Type).(ir.RefType); ok && has[r.Target] {
						hit = true
						break
					}
				}
			case ir.Union:
				hit = armChecked(x, decls, has)
			}
			if hit {
				has[name], changed = true, true
			}
		}
	}
	return has
}

func armChecked(u ir.Union, decls map[string]ir.Decl, has map[string]bool) bool {
	if u.Variant != ir.UnionArms {
		return false
	}
	for _, a := range u.Arms {
		r, isRef := a.Type.(ir.RefType)
		if !isRef || !has[r.Target] {
			continue
		}
		switch decls[r.Target].(type) {
		case ir.Scalar, ir.Model:
			return true
		}
	}
	return false
}

func constrained(decorators []ir.Application) bool {
	for _, app := range decorators {
		if Applied(app.Decorator) {
			return true
		}
	}
	return false
}

// Through は optional / array / インデックス model の値型を剥がした型を返す（循環時はその ref で止める）。
func Through(p *ir.Program, t ir.Type) ir.Type {
	seen := map[string]bool{}
	for {
		switch x := t.(type) {
		case ir.OptionalType:
			t = x.Of
		case ir.ArrayType:
			t = x.Of
		case ir.CaseType:
			t = x.Of
		case ir.RefType:
			idx := p.IndexOf(x)
			if idx == nil || idx.Value == nil || seen[x.Target] {
				return t
			}
			seen[x.Target] = true
			t = idx.Value
		default:
			return t
		}
	}
}

// viewSynthesized は View が合成した model（synthesizedFrom が op FQN）か返す。
func viewSynthesized(m *ir.Model, decls map[string]ir.Decl) bool {
	if m.SynthesizedFrom == nil {
		return false
	}
	_, isOp := ir.As[ir.Op](decls[ir.Val(m.SynthesizedFrom)])
	return isOp
}
