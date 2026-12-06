package rustvalid

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// このファイルは、どの型が Validate を持つか（plugins/rust-valid/spec/rust-valid.hozo の Requirement.RUSTVALID_REQ1）。1〜5 は、go-valid の規則
// （plugins/go-valid/govalid の HasValidate）と同じで、6（union）だけが、rust-valid のもの。go-valid の規則の写しは import しない
// （相乗りのプラグインは、ほかの相乗りの規則に依らない。docs/packages.md「依存の向き」）。

// validated は、プログラム p の scalar、model、union のうち、Validate を持つものの FQN の集合。
func validated(p *ir.Program) map[string]bool {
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
	has := map[string]bool{}
	// 6: アームの型のどれかが、Validate を持つ scalar か model への ref である union
	union := func(d ir.Decl) bool {
		u, ok := ir.As[ir.Union](d)
		if !ok || u.Variant != ir.UnionArms {
			return false
		}
		for _, a := range u.Arms {
			if r, isRef := a.Type.(ir.RefType); isRef && has[r.Target] && scalarOrModel(decls[r.Target]) {
				return true
			}
		}
		return false
	}
	// 1 と 3: 自分に付いた制約で決まるもの
	for _, d := range order {
		switch x := d.(type) {
		case ir.Scalar:
			has[x.Name] = constrained(x.Decorators)
		case ir.Model:
			if viewSynthesized(&x, decls) {
				continue
			}
			for _, f := range x.Fields {
				has[x.Name] = has[x.Name] || constrained(f.Decorators)
			}
		}
	}
	// 2、4、5、6: 当たるものがなくなるまで繰り返す
	for changed := true; changed; {
		changed = false
		for _, d := range order {
			name := ir.Base(d).Name
			if has[name] {
				continue
			}
			switch x := d.(type) {
			case ir.Scalar:
				if r, ok := x.Base.(ir.RefType); ok && has[r.Target] {
					has[name], changed = true, true
				}
			case ir.Model:
				if viewSynthesized(&x, decls) {
					continue
				}
				for _, f := range x.Fields {
					if r, ok := through(p, f.Type).(ir.RefType); ok && has[r.Target] {
						has[name], changed = true, true
						break
					}
				}
			case ir.Union:
				if union(d) {
					has[name], changed = true, true
				}
			}
		}
	}
	return has
}

func scalarOrModel(d ir.Decl) bool {
	switch d.(type) {
	case ir.Scalar, ir.Model:
		return true
	}
	return false
}

// constrained は、デコレータの列に、valid の語彙の制約（標準でないものも）があるか。
func constrained(decorators []ir.Application) bool {
	for _, app := range decorators {
		if validvocab.Applied(app.Decorator) {
			return true
		}
	}
	return false
}

// through は、フィールドの型を、optional、array と、インデックスの model の値を通して見た型（Requirement.RUSTVALID_REQ1 の 4）。
func through(p *ir.Program, t ir.Type) ir.Type {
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

// viewSynthesized は、model m が、View が見る側のために合成した model（synthesizedFrom が op の FQN。Rust の型にならない）か。
func viewSynthesized(m *ir.Model, decls map[string]ir.Decl) bool {
	if m.SynthesizedFrom == nil {
		return false
	}
	_, isOp := ir.As[ir.Op](decls[ir.Val(m.SynthesizedFrom)])
	return isOp
}
