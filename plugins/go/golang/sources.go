package golang

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// View.entries の差し替え手順（ir.EntryStep）を Go テスト用フェイク（TestKit）の操作列へ変換する（GO_REQ13 / GOHTTP_REQ4）。

// StepVerb はフェイクへの指示の種類。
type StepVerb int

const (
	StepThrows StepVerb = iota + 1
	StepReturnsNone
	StepReturnsBool
	StepIs
)

// FakeStep は正常ケース用意後にフェイクへ与える設定 1 件。
type FakeStep struct {
	// Path は入口 Fakes から対象フェイクまでのフィールド経路。
	Path           []string
	Verb           StepVerb
	Exception      string
	Bool           bool
	Classify, Case string
}

// ThrowSource は入口 op の例外発生元または捕捉経路を Go フェイク手順へ変換した結果。
type ThrowSource struct {
	Exception string
	Kind      ir.EntrySourceKind
	Label     string
	Ident     string
	// Made は全差し替え手順を Go フェイクで表現できたか（不可時は Why に理由）。
	Made  bool
	Steps []FakeStep
	Why   string
}

// ThrowSources は入口 entry の例外発生元一覧を Go フェイク手順付きで返す。
func ThrowSources(view *ir.View, kit *TestKit, entry string) []ThrowSource {
	e := entryOf(view, kit, entry)
	if e == nil {
		return nil
	}
	return mapSources(&view.Program, kit, e.Sources)
}

// CaughtSources は入口 entry の捕捉経路一覧を Go フェイク手順付きで返す。
func CaughtSources(view *ir.View, kit *TestKit, entry string) []ThrowSource {
	e := entryOf(view, kit, entry)
	if e == nil {
		return nil
	}
	return mapSources(&view.Program, kit, e.Caught)
}

func entryOf(view *ir.View, kit *TestKit, entry string) *ir.Entry {
	if view == nil || kit == nil {
		return nil
	}
	return view.Entry(entry)
}

func mapSources(p *ir.Program, kit *TestKit, list []ir.EntrySource) []ThrowSource {
	out := make([]ThrowSource, 0, len(list))
	for _, s := range list {
		t := ThrowSource{Exception: s.Exception, Kind: s.Kind, Label: s.Label, Ident: sourceIdent(s), Why: s.Why}
		if s.Why == "" {
			t.Steps, t.Why = fakeSteps(p, kit, s.Steps)
			t.Made = t.Why == ""
			if !t.Made {
				t.Steps = nil
			}
		}
		out = append(out, t)
	}
	return out
}

// sourceIdent は出どころに対応するテスト口メソッド名部分を返す。
func sourceIdent(s ir.EntrySource) string {
	switch s.Kind {
	case ir.SourceUnknown:
		return ""
	case ir.SourceBoundary, ir.SourceDecorator:
		return SeamMethod(s.Name, s.Decorator)
	case ir.SourceArm:
		id := MethodName(s.Name)
		if s.Decorator != "" {
			id = SeamMethod(s.Name, s.Decorator)
		}
		if s.Catch {
			id += "Catch"
		}
		for _, k := range s.Cases {
			id += Capitalize(k)
		}
		return id
	}
	return MethodName(s.Name)
}

func fakeSteps(p *ir.Program, kit *TestKit, steps []ir.EntryStep) ([]FakeStep, string) {
	var out []FakeStep
	for _, st := range steps {
		k, prefix, why := kitAt(kit, st.Via)
		if why != "" {
			return nil, why
		}
		at := func(names ...string) []string { return append(append([]string(nil), prefix...), names...) }
		verb := StepThrows
		if st.Verb == ir.StepNone {
			verb = StepReturnsNone
		}
		switch st.Kind {
		case ir.StepLeaf:
			leaves, ok := kitParam(k, KitLeaves, "")
			if !ok {
				return nil, "op " + st.Name + " の葉が、通す出力にない"
			}
			out = append(out, FakeStep{Path: at(leaves.Field, MethodName(st.Name)), Verb: verb, Exception: st.Exception})
		case ir.StepEffect, ir.StepRead:
			unit, ok := kitUnitOf(k, st.Name)
			if !ok {
				return nil, st.Name + " を持つ状態の単位が、通す出力にない"
			}
			out = append(out, FakeStep{Path: at(unit.Field, MethodName(st.Name)), Verb: verb, Exception: st.Exception})
		case ir.StepState:
			unit, ok := kitParam(k, KitState, st.Name)
			if !ok {
				return nil, "状態 " + st.Name + " の単位が、通す出力にない"
			}
			out = append(out, FakeStep{Path: at(unit.Field, "Get"), Verb: verb})
		case ir.StepOp:
			ns := st.Name
			if i := strings.LastIndex(ns, "."); i >= 0 {
				ns = ns[:i]
			}
			dep, ok := kitParam(k, KitExternal, ns)
			if !ok {
				return nil, "名前空間 " + ns + " を、本物で通しているので、op " + st.Name + " を、にせものにできない"
			}
			out = append(out, FakeStep{Path: at(dep.Field, MethodName(st.Name)), Verb: verb, Exception: st.Exception})
		case ir.StepDecorator:
			seams, ok := kitParam(k, KitSeams, "")
			if !ok || !hasSeam(k, st.Name, st.Decorator) {
				return nil, "デコレータ " + st.Decorator + " の継ぎ目が、この単位にない"
			}
			out = append(out, FakeStep{Path: at(seams.Field, SeamMethod(st.Name, st.Decorator)), Verb: verb, Exception: st.Exception})
		case ir.StepClassify:
			cl, _ := ir.As[ir.Classify](p.Lookup(st.Name))
			if cl == nil {
				return nil, "分類 " + st.Name + " が、見つからない"
			}
			if _, isState := cl.SubjectStates(); isState {
				unit, ok := kitParam(k, KitState, st.Name)
				if !ok {
					return nil, "分類 " + st.Name + " の単位が、この出力にない"
				}
				for _, c := range cl.Cases {
					if c.Name == ir.Val(cl.Absent) {
						continue
					}
					out = append(out, FakeStep{Path: at(unit.Field, Capitalize(c.Name)), Verb: StepReturnsBool, Bool: c.Name == st.Case})
				}
				continue
			}
			pred, ok := kitParam(k, KitClassify, st.Name)
			if !ok {
				return nil, "分類 " + st.Name + " の述語が、この出力にない"
			}
			out = append(out, FakeStep{Path: at(pred.Field), Verb: StepIs, Classify: st.Name, Case: st.Case})
		default:
			return nil, "差し替える相手の種類 " + ir.Text(st.Kind) + " を、知らない"
		}
	}
	return out, ""
}

func kitAt(kit *TestKit, via []string) (k *TestKit, prefix []string, why string) {
	k = kit
	for _, ns := range via {
		var dep KitParam
		found := false
		for _, p := range k.Params {
			if p.Kind == KitUnit && p.FQN == ns {
				dep, found = p, true
			}
		}
		if !found {
			return nil, nil, "名前空間 " + ns + " を、本物で通していない"
		}
		if dep.Field == "" {
			return nil, nil, "にせものを持たない出力の中にある"
		}
		prefix = append(prefix, dep.Field)
		k = dep.Unit
	}
	return k, prefix, ""
}

func kitParam(k *TestKit, kind KitKind, fqn string) (KitParam, bool) {
	for _, p := range k.Params {
		if p.Kind == kind && p.FQN == fqn {
			return p, true
		}
	}
	return KitParam{}, false
}

func kitUnitOf(kit *TestKit, fqn string) (KitParam, bool) {
	for _, u := range kit.Shape.States {
		if contains(u.Reads, fqn) || contains(u.Effects, fqn) {
			return kitParam(kit, KitState, u.FQN)
		}
	}
	return KitParam{}, false
}

func hasSeam(kit *TestKit, op, decorator string) bool {
	for i := range kit.Shape.Ops {
		if kit.Shape.Ops[i].FQN != op {
			continue
		}
		for _, l := range kit.Shape.Ops[i].Layers {
			if l.Decorator == decorator && !l.Bodied {
				return true
			}
		}
	}
	return false
}
