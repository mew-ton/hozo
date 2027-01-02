package tslang

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Refs は、アドオンが出すファイルから、名前空間の宣言の型を、その名前空間の types.ts で引く名前と import（TS_REQ2 の引き方）。
type Refs struct {
	view    *ir.View
	from    string
	declNS  map[string]string
	imports map[string]string // 名前空間 → types.js への相対パス
	rt      bool
	Err     error // 型の置き場を求められなかったとき、最初の誤り
}

// NewRefs は、ディレクトリ from に置くファイルの Refs。
func NewRefs(view *ir.View, from string) *Refs {
	r := &Refs{view: view, from: from, declNS: map[string]string{}, imports: map[string]string{}}
	for _, ns := range view.Program.Namespaces {
		for _, d := range ns.Decls {
			r.declNS[ir.NameOf(d)] = ns.Name
		}
	}
	return r
}

// Ref は、宣言 fqn を引く名前（`$<名前空間の別名>.<名前>`）。
func (r *Refs) Ref(fqn string) string {
	ns := r.declNS[fqn]
	r.Use(ns)
	return Alias(ns) + "." + DeclName(fqn, ns)
}

// Use は、名前空間 ns の types.ts を引く。
func (r *Refs) Use(ns string) {
	if _, done := r.imports[ns]; !done {
		home, err := HomeOf(r.view, ns)
		if err != nil {
			if r.Err == nil {
				r.Err = err
			}
			return
		}
		r.imports[ns] = Import(r.from, home.Dir)
	}
}

// Type は、t の TypeScript の型。書き方のない型なら、ok は false。
func (r *Refs) Type(t ir.Type, target Target) (string, bool) {
	s, ok := Type(t, target, r.Ref)
	r.rt = r.rt || strings.Contains(s, "$rt.")
	return s, ok
}

// Result は、op の戻り値の型 t の TypeScript の型。
func (r *Refs) Result(t ir.Type, target Target) (string, bool) {
	s, ok := Result(t, target, r.Ref)
	r.rt = r.rt || strings.Contains(s, "$rt.")
	return s, ok
}

// Runtime は、引いた型が @hozo/runtime を使うか。
func (r *Refs) Runtime() bool { return r.rt }

// Imports は、引いた名前空間の import の行（名前空間の FQN の辞書順）。typeOnly なら `import type`。
func (r *Refs) Imports(typeOnly bool) []string {
	kw := "import * as "
	if typeOnly {
		kw = "import type * as "
	}
	names := make([]string, 0, len(r.imports))
	for ns := range r.imports {
		names = append(names, ns)
	}
	slices.Sort(names)
	out := make([]string, len(names))
	for i, ns := range names {
		out[i] = kw + Alias(ns) + " from " + String(r.imports[ns]) + ";"
	}
	return out
}
