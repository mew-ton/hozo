package ir

import "strings"

func (v *View) Entry(fqn string) *Entry {
	for i := range v.Entries {
		if v.Entries[i].Op == fqn {
			return &v.Entries[i]
		}
	}
	return nil
}

// Signature は viewer から見た op の ViewedSignature の写しを返す。なければ nil。
func (v *View) Signature(op string) *ViewedSignature {
	if v == nil {
		return nil
	}
	if sig, ok := v.Ops[op]; ok {
		return &sig
	}
	return nil
}

// InUnit は fqn が viewer 名前空間に属し、かつ Files に含まれる宣言か返す。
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

// Split は View を出力非依存の Spec と出力固有の OutputView（合成 model 群）に分ける（v.Program は変更しない）。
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
			// ops の params が合成した model は名前に `$` を持つ（インライン model は `$` を持たず仕様の一部）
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

// View は Spec と OutputView を結合した View を返す（s.Program は変更しない）。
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

func (s ViewedSignature) Signature() Signature {
	return Signature{Exceptions: s.Exceptions, Effects: s.Effects, Relations: s.Relations, SuccessEffects: s.SuccessEffects, Reads: s.Reads, Pure: s.Pure}
}

func Viewed(sig Signature, params []OpParam, bound []BoundPosition) ViewedSignature {
	return ViewedSignature{Exceptions: sig.Exceptions, Effects: sig.Effects, Relations: sig.Relations, SuccessEffects: sig.SuccessEffects,
		Reads: sig.Reads, Pure: sig.Pure, Params: params, Bound: bound}
}
