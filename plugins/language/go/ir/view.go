package ir

import "strings"

// このファイルは、その名前空間から見た IR（View）を、引く関数と、まとめた形（Spec と OutputView）への分け方、合わせ方。

// Entry は、op fqn の Entry。なければ nil。
func (v *View) Entry(fqn string) *Entry {
	for i := range v.Entries {
		if v.Entries[i].Op == fqn {
			return &v.Entries[i]
		}
	}
	return nil
}

// Signature は op の FQN から viewer から見た関数の型を引く（plugins/language/docs/packages.md「`plugins/language/go/ir`（外へ出す）」）。なければ nil。戻り値は、写しを指す。
func (v *View) Signature(op string) *ViewedSignature {
	if v == nil {
		return nil
	}
	if sig, ok := v.Ops[op]; ok {
		return &sig
	}
	return nil
}

// InUnit は、FQN fqn が viewer の名前空間の宣言で、この View の単位の対象か（main/docs/config.md「in」）:
// 宣言の Span.File が Files にある。viewer の宣言でなければ false。
func (v *View) InUnit(fqn string) bool {
	if v == nil {
		return false
	}
	ns := v.Program.Namespace(v.Viewer)
	if ns == nil {
		return false
	}
	for _, d := range ns.Decls {
		if d == nil || NameOf(d) != fqn {
			continue
		}
		file := Base(d).Span.File
		for _, f := range v.Files {
			if f == file {
				return true
			}
		}
		return false
	}
	return false
}

// Split は、View v を、出力に依らない部分と、出力ごとの部分に分ける（plugins/language/docs/ir.md「まとめた形」）。Synthesized は、viewer の
// Namespace.Decls の末尾に並ぶ、ops の params が合成した model（FQN が `<viewer>.<op 名>$<パス>`）で、Spec の Program は、それを除いたもの
// （v.Program は、変えない）。同じ仕様の View の Spec は、どれも、同じ中身になる。
func (v *View) Split() (*Spec, *OutputView) {
	spec := &Spec{Version: v.Version, Namespaces: v.Namespaces, Program: v.Program}
	out := &OutputView{Viewer: v.Viewer, Config: v.Config, Files: v.Files, Synthesized: []Decl{}, Entries: v.Entries, Ops: v.Ops}
	for i := range v.Program.Namespaces {
		ns := &v.Program.Namespaces[i]
		if ns.Name != v.Viewer {
			continue
		}
		n := len(ns.Decls)
		for n > 0 {
			// ops の params が合成した model の FQN は、`<viewer>.<op 名>$<パス>`（plugins/language/docs/ir.md「その名前空間から見た IR」）。
			// その場で書いた model（SynthesizedFrom を持つが、名前に `$` がない）は、仕様のもの
			m, isModel := ns.Decls[n-1].(Model)
			if !isModel || m.SynthesizedFrom == nil || !strings.Contains(m.Name, "$") {
				break
			}
			n--
		}
		if n == len(ns.Decls) {
			break
		}
		out.Synthesized = append(out.Synthesized, ns.Decls[n:]...)
		spec.Program.Namespaces = append([]Namespace(nil), v.Program.Namespaces...)
		spec.Program.Namespaces[i].Decls = ns.Decls[:n:n]
		break
	}
	return spec, out
}

// View は、Spec s と、出力ごとの部分 o を合わせた View（plugins/language/docs/ir.md「まとめた形」の「合わせ方」）: Program は、s.Program の、
// viewer の Namespace.Decls の末尾に、o.Synthesized を足したもの。s.Program は、変えない（名前空間の並びを写して、viewer の
// ものだけを差し替える）。
func (s *Spec) View(o *OutputView) *View {
	v := &View{Version: s.Version, Viewer: o.Viewer, Config: o.Config, Files: o.Files, Namespaces: s.Namespaces,
		Program: s.Program, Entries: o.Entries, Ops: o.Ops}
	if len(o.Synthesized) == 0 {
		return v
	}
	v.Program.Namespaces = append([]Namespace(nil), s.Program.Namespaces...)
	for i := range v.Program.Namespaces {
		if v.Program.Namespaces[i].Name == o.Viewer {
			v.Program.Namespaces[i].Decls = append(append([]Decl(nil), v.Program.Namespaces[i].Decls...), o.Synthesized...)
		}
	}
	return v
}

// Signature は、viewer から見た関数の型 s の、Signature の部分（params と bound を除いたもの）。
func (s ViewedSignature) Signature() Signature {
	return Signature{Exceptions: s.Exceptions, Effects: s.Effects, Relations: s.Relations, SuccessEffects: s.SuccessEffects, Reads: s.Reads, Pure: s.Pure}
}

// Viewed は、関数の型 sig に、viewer から見た引数 params と、取り除いた位置 bound を足した ViewedSignature。
func Viewed(sig Signature, params []OpParam, bound []BoundPosition) ViewedSignature {
	return ViewedSignature{Exceptions: sig.Exceptions, Effects: sig.Effects, Relations: sig.Relations, SuccessEffects: sig.SuccessEffects,
		Reads: sig.Reads, Pure: sig.Pure, Params: params, Bound: bound}
}
