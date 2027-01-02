package golang

import (
	"reflect"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// AmbientRead は、Ambient のメソッド一つ: 配線が読む ambient の値（GO_REQ7）。
type AmbientRead struct {
	FQN, Method string
	Type        ir.Type
}

// AmbientMethod は、ambient の値 fqn の、Ambient のメソッドの名前: FQN のセグメントを、それぞれ頭の字を大文字にしてつないだもの。
func AmbientMethod(fqn string) string {
	var b strings.Builder
	for _, s := range strings.Split(fqn, ".") {
		b.WriteString(FieldName(s))
	}
	return b.String()
}

// ambientReads は、配線 bodies が読む ambient の値（FQN の辞書順）。投げる例外の本体が読む値も、例外を作る関数へ渡すために読む。
func ambientReads(p *ir.Program, bodies []*ir.Wiring) []AmbientRead {
	found, thrown := map[string]bool{}, map[string]bool{}
	for _, w := range bodies {
		collectAmbients(reflect.ValueOf(w), found, thrown)
	}
	for fqn := range thrown {
		if x, ok := ir.As[ir.Exception](p.Lookup(fqn)); ok && x.Body != nil {
			collectAmbients(reflect.ValueOf(x.Body), found, map[string]bool{})
		}
	}
	return sortedReads(p, found)
}

// ExceptionAmbients は、例外 x の本体が読む ambient の値（FQN の辞書順）。例外を作る関数は、これを引数で受け取る。
func ExceptionAmbients(p *ir.Program, x *ir.Exception) []AmbientRead {
	found := map[string]bool{}
	if x.Body != nil {
		collectAmbients(reflect.ValueOf(x.Body), found, map[string]bool{})
	}
	return sortedReads(p, found)
}

func sortedReads(p *ir.Program, found map[string]bool) []AmbientRead {
	names := make([]string, 0, len(found))
	for fqn := range found {
		names = append(names, fqn)
	}
	sort.Strings(names)
	var out []AmbientRead
	for _, fqn := range names {
		if a, ok := ir.As[ir.Ambient](p.Lookup(fqn)); ok {
			out = append(out, AmbientRead{FQN: fqn, Method: AmbientMethod(fqn), Type: a.Type})
		}
	}
	return out
}

// collectAmbients は、v の中の ambient の参照（ir.AmbientAtom）の FQN を found に、throw で作る例外の FQN を thrown に足す。配線の式の形を問わずに拾うため、値をたどる。
func collectAmbients(v reflect.Value, found, thrown map[string]bool) {
	switch v.Kind() {
	case reflect.Pointer, reflect.Interface:
		if !v.IsNil() {
			collectAmbients(v.Elem(), found, thrown)
		}
	case reflect.Struct:
		switch x := v.Interface().(type) {
		case ir.AmbientAtom:
			found[x.Ambient] = true
		case ir.ThrowBody:
			if x.Exception != "" {
				thrown[x.Exception] = true
			}
		}
		for i := range v.NumField() {
			if v.Type().Field(i).IsExported() {
				collectAmbients(v.Field(i), found, thrown)
			}
		}
	case reflect.Slice, reflect.Array:
		for i := range v.Len() {
			collectAmbients(v.Index(i), found, thrown)
		}
	case reflect.Map:
		it := v.MapRange()
		for it.Next() {
			collectAmbients(it.Value(), found, thrown)
		}
	}
}
