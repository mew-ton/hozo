package validvocab

import "github.com/mew-ton/hozo/plugins/language/go/ir"

// このファイルは、確かめる型の規則（plugins/valid/spec/valid.hozo の Check.Targets）の写し。制約を確かめるコードを出すトランスパイラ
// （go-valid と、その規則を使う相乗り）は、規則を自分で計算せず、ここの Checked を使う（決定 VALID_ADR8）。

// Checked は、プログラム p の scalar、model、union（arms）のうち、確かめる型（Check.Targets）の FQN の集合。仕様だけから決まり、
// 設定によらない。次のどれかに当たるものが確かめる型で、当たるものがなくなるまで繰り返して決める（互いを参照する model があってもよい）:
//
//  1. `@valid.*`（Applied）が付いた scalar。
//  2. 元の型（Scalar.base）が、確かめる scalar である scalar。
//  3. `@valid.*` が付いたフィールドを持つ model。
//  4. 確かめる型を、フィールドの型（Through で通して見たもの）に持つ model。インデックスの model そのものは、当たらない。
//  5. アームの型のどれかが、確かめる scalar か model への ref である union。
//
// 継承した model は、展開済みのフィールド（受け継いだデコレータを含む）で判定する。exception は、当たらない。View が見る側のために合成した
// model（synthesizedFrom が op の FQN）は、仕様の宣言でないので、当たらない。p が nil なら、空。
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
	// 1 と 3: 自分に付いた制約で決まるもの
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
	// 2、4、5: 当たるものがなくなるまで繰り返す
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

// armChecked は、union u（arms）のアームの型のどれかが、確かめる scalar か model（has）への ref か（Check.Targets の 5）。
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

// constrained は、decorators に `@valid.*`（標準の制約と、標準でない valid の制約。Applied）があるか。
func constrained(decorators []ir.Application) bool {
	for _, app := range decorators {
		if Applied(app.Decorator) {
			return true
		}
	}
	return false
}

// Through は、フィールドの型を、optional、array と、インデックスの model の値を通して見た型（`T?`、`T[]`、
// `model Items { [name: string]: T; }` の Items から T。Check.Targets の 4）。インデックスの model だけを辿って、同じ model に戻ったら
// （値を持たない循環）、その ref を返す。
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

// viewSynthesized は、model m が、View が見る側のために合成した model か（synthesizedFrom が op の FQN）。
func viewSynthesized(m *ir.Model, decls map[string]ir.Decl) bool {
	if m.SynthesizedFrom == nil {
		return false
	}
	_, isOp := ir.As[ir.Op](decls[ir.Val(m.SynthesizedFrom)])
	return isOp
}
