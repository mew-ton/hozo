package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// letPattern は型 from.typ から絞り込み先 to の値を取り出す let パターンを返す。
// deref=true は Some(Box<Union>) からヴァリアントを抜くために `.as_deref()` が必要な場合。
func (w *wiringBody) letPattern(from value, to ir.Type) (pat func(bind string) string, refutable, deref bool, bound value) {
	cur, target := stripCase(from.typ), stripCase(to)
	some := false
	bound = value{place: true}
	if o, optional := cur.(ir.OptionalType); optional {
		if _, targetOptional := target.(ir.OptionalType); !targetOptional {
			some, refutable = true, true
			cur = stripCase(o.Of)
			bound.boxref = from.boxed
		}
	}
	var variants []string
	if ref, isRef := cur.(ir.RefType); isRef && w.rtype(cur) != w.rtype(target) {
		if u, isUnion := ir.As[ir.Union](w.e.lookup(ref.Target)); isUnion {
			path := w.e.typePath(u.Name, w.o.Name)
			for i := range u.Arms {
				arm := &u.Arms[i]
				if !isLiteralType(arm.Type) && w.rtype(arm.Type) == w.rtype(target) {
					variants = append(variants, path+"::"+rustlang.TypeForm(arm.Name))
					cur = stripCase(arm.Type)
					bound.boxref = w.e.reaches(arm.Type, u.Name, map[string]bool{})
				}
			}
			refutable = refutable || len(variants) < len(u.Arms)
		}
	}
	bound.typ = cur
	if !some && len(variants) == 0 {
		return nil, false, false, bound
	}
	deref = some && len(variants) > 0 && from.boxed
	return func(bind string) string {
		text := bind
		if len(variants) > 0 {
			parts := make([]string, len(variants))
			for i, v := range variants {
				parts[i] = v + "(" + bind + ")"
			}
			text = strings.Join(parts, " | ")
			if !some && len(parts) > 1 {
				text = "(" + text + ")"
			}
		}
		if some {
			text = "Some(" + text + ")"
		}
		return text
	}, refutable, deref, bound
}

func (w *wiringBody) wrapScalar(v value, to ir.Type) (value, bool) {
	if v.typ == nil {
		return value{}, false
	}
	if w.rtype(v.typ) == w.rtype(to) {
		v.typ = to
		return v, true
	}
	if suffix, ok := w.narrowSuffix(v.typ, to); ok {
		return value{code: w.own(v) + suffix, typ: to}, true
	}
	chain := w.scalarChain(to)
	for i, t := range chain {
		if w.rtype(t) != w.rtype(v.typ) {
			continue
		}
		code := w.own(v)
		for j := i - 1; j >= 0; j-- {
			code = w.e.typePath(chain[j].(ir.RefType).Target, w.o.Name) + "(" + code + ")"
		}
		return value{code: code, typ: to}, true
	}
	return value{}, false
}

func (w *wiringBody) narrowSuffix(from, to ir.Type) (string, bool) {
	from, to = stripCase(from), stripCase(to)
	switch f := from.(type) {
	case ir.OptionalType:
		if t, ok := to.(ir.OptionalType); ok {
			return w.narrowMaps(f.Of, t.Of)
		}
	case ir.ArrayType:
		if t, ok := to.(ir.ArrayType); ok {
			maps, ok := w.narrowMaps(f.Of, t.Of)
			return ".into_iter()" + maps + ".collect::<" + w.rtype(to) + ">()", ok
		}
	}
	return "", false
}

func (w *wiringBody) narrowMaps(from, to ir.Type) (string, bool) {
	chain := w.scalarChain(to)
	for i, t := range chain {
		if w.rtype(t) != w.rtype(from) {
			continue
		}
		maps := ""
		for j := i - 1; j >= 0; j-- {
			maps += ".map(" + w.e.typePath(chain[j].(ir.RefType).Target, w.o.Name) + ")"
		}
		return maps, true
	}
	name, _ := w.temp()
	suffix, ok := w.narrowSuffix(from, to)
	return ".map(|" + name + "| " + name + suffix + ")", ok
}
