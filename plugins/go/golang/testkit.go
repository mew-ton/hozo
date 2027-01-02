package golang

import (
	"strconv"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// テスト用フェイク群（fakes.go）とテスト内配線組み立て（NewOps）の構成（GO_REQ13 / GOHTTP_REQ4）。

// KitKind は New の引数のテスト時供給種別（GO_REQ7）。
type KitKind int

const (
	KitLeaves KitKind = iota + 1
	KitState
	KitClassify
	KitExternal
	KitUnit
	KitSeams
	KitAmbient
)

// TestKit は出力 (U, N) のフェイク構成（GO_REQ13）。
type TestKit struct {
	Namespace, Dir string
	// Shape は対象出力の形（別単位では in 省略前提）。
	Shape  *Shape
	Layout *Layout
	// Blocked は組み立て不可の理由（空でなければ fakes.go を生成しない）。
	Blocked string
	Params  []KitParam
	// Reals は NewOps が f の後に受け取る実装（自出力と透過先出力の葉・分類述語・ambient の値）。
	Reals []KitReal
}

// KitParam は New の引数 1 つに NewOps が渡す対象。
type KitParam struct {
	Kind KitKind
	// Param は New 引数名、Field は Fakes フィールド名（fakes.go を持たない透過先では ""）。
	Param, Field string
	FQN          string
	Fake         string
	Unit         *TestKit
	// Entry は透過先のある名前空間でも呼び出し先がすべて @entry 境界のためフェイク化するか。
	Entry bool
}

// KitReal は NewOps が受け取る実装引数 1 件。
type KitReal struct {
	Name                string
	Kind                KitKind
	Namespace, Classify string
}

// HasFakes は fakes.go を生成すべき出力か返す。
func (k *TestKit) HasFakes() bool {
	return k != nil && k.Blocked == "" && len(k.Shape.Ops) > 0 && len(k.Shape.New) > 0
}

func (k *TestKit) Fakes() []KitParam {
	var out []KitParam
	for _, p := range k.Params {
		if p.Kind != KitUnit && p.Kind != KitAmbient {
			out = append(out, p)
		}
	}
	return out
}

// TestKitOf は view の出力に対する TestKit を構築する（module 未設定でも TestKit と ErrNoModule を返す）。
func TestKitOf(view *ir.View) (*TestKit, error) {
	if view == nil {
		return &TestKit{Shape: &Shape{}}, nil
	}
	b := &kitBuilder{view: view, building: map[string]bool{}, done: map[string]*TestKit{}}
	k := b.kit(view.Viewer, view.Config, fileSet(view.Files))
	return k, b.err
}

type kitBuilder struct {
	view     *ir.View
	building map[string]bool     // 作っている途中の出力（輪を見つける）
	done     map[string]*TestKit // 出来上がった出力
	err      error
}

func kitKey(ns string, index int) string { return ns + "\x00" + strconv.Itoa(index) }

// throughUnit は別名前空間 m の透過先出力（自単位優先、なければ同基底の単一単位）を返す。
func (b *kitBuilder) throughUnit(cfg ir.NamespaceConfig, m string) (unit *ir.NamespaceConfig, n int) {
	list := b.view.Namespaces[m]
	for i := range list {
		if int(list[i].Index) == int(cfg.Index) {
			return &list[i], 1
		}
	}
	for i := range list {
		if list[i].Base == cfg.Base {
			unit = &list[i]
			n++
		}
	}
	if n != 1 {
		return nil, n
	}
	return unit, 1
}

func (b *kitBuilder) kit(ns string, cfg ir.NamespaceConfig, inUnit func(*ir.Op) bool) *TestKit {
	key := kitKey(ns, int(cfg.Index))
	if k := b.done[key]; k != nil {
		return k
	}
	p := &b.view.Program
	s := shapeOf(p, ns, inUnit, cfg.Seams)
	k := &TestKit{Namespace: ns, Dir: cfg.Dir, Shape: s}
	hasInner := false
	for _, o := range s.Ops {
		hasInner = hasInner || !o.Exported
	}
	l, err := layout(ns, cfg, hasInner, HasFuncs(&b.view.Program, ns))
	if err != nil && b.err == nil {
		b.err = err
	}
	k.Layout = l
	b.building[key] = true
	defer func() { delete(b.building, key); b.done[key] = k }()

	used := map[string]bool{"f": true}
	real := func(name string, kind KitKind, namespace, classify string) {
		for used[name] {
			name += "_"
		}
		used[name] = true
		k.Reals = append(k.Reals, KitReal{Name: name, Kind: kind, Namespace: namespace, Classify: classify})
	}
	i := 0
	next := func() string { name := s.New[i].Name; i++; return name }
	if len(s.Leaves) > 0 {
		name := next()
		k.Params = append(k.Params, KitParam{Kind: KitLeaves, Param: name, Field: FieldName(name), Fake: "LeavesFake"})
		real(name, KitLeaves, ns, "")
	}
	for _, u := range s.States {
		name := next()
		k.Params = append(k.Params, KitParam{Kind: KitState, Param: name, Field: FieldName(name), FQN: u.FQN, Fake: u.TypeName + "Fake"})
	}
	declNS := map[string]string{}
	for j := range p.Namespaces {
		for _, d := range p.Namespaces[j].Decls {
			if d != nil {
				if _, dup := declNS[ir.Base(d).Name]; !dup {
					declNS[ir.Base(d).Name] = p.Namespaces[j].Name
				}
			}
		}
	}
	for _, fqn := range s.Classify {
		name := next()
		k.Params = append(k.Params, KitParam{Kind: KitClassify, Param: name, Field: FieldName(name), FQN: fqn, Fake: TypeName(fqn, declNS[fqn]) + "CasesFake"})
		real(name, KitClassify, ns, fqn)
	}
	type through struct {
		param string
		unit  *TestKit
	}
	var units []through
	for _, d := range s.Deps {
		name := next()
		unit, n := b.throughUnit(cfg, d.Namespace)
		// 呼び出し先がすべて @entry なら境界端として透過せずフェイク化する（GO_REQ13）
		entry := n == 1 && allEntries(p, d.Ops)
		switch {
		case n == 0 || entry:
			k.Params = append(k.Params, KitParam{Kind: KitExternal, Param: name, Field: FieldName(name), FQN: d.Namespace, Fake: d.TypeName + "Fake", Entry: entry})
		case unit == nil:
			if k.Blocked == "" {
				k.Blocked = "名前空間 " + d.Namespace + " を出力する、基底 " + cfg.Base + " の単位が、二つ以上ある"
			}
		case b.building[kitKey(d.Namespace, int(unit.Index))]:
			if k.Blocked == "" {
				k.Blocked = "名前空間 " + ns + " と " + d.Namespace + " が、輪になって呼び合う"
			}
		default:
			in := func(*ir.Op) bool { return true }
			if int(unit.Index) == int(b.view.Config.Index) {
				in = fileSet(b.view.Files)
			}
			sub := b.kit(d.Namespace, *unit, in)
			if sub.Blocked != "" {
				if k.Blocked == "" {
					k.Blocked = "名前空間 " + d.Namespace + " の出力（" + sub.Dir + "）の組み立てを、作れない: " + sub.Blocked
				}
				continue
			}
			kp := KitParam{Kind: KitUnit, Param: name, FQN: d.Namespace, Unit: sub}
			if sub.HasFakes() {
				kp.Field = FieldName(name)
			}
			k.Params = append(k.Params, kp)
			units = append(units, through{name, sub})
		}
	}
	if len(s.Ambient) > 0 {
		name := next()
		k.Params = append(k.Params, KitParam{Kind: KitAmbient, Param: name})
		real(name, KitAmbient, ns, "")
	}
	if len(s.Seams) > 0 {
		name := next()
		k.Params = append(k.Params, KitParam{Kind: KitSeams, Param: name, Field: FieldName(name), Fake: "SeamsFake"})
	}
	for _, u := range units {
		for _, r := range u.unit.Reals {
			real(u.param+Capitalize(r.Name), r.Kind, r.Namespace, r.Classify)
		}
	}
	return k
}

func allEntries(p *ir.Program, ops []string) bool {
	for _, fqn := range ops {
		o, _ := ir.As[ir.Op](p.Lookup(fqn))
		if o == nil {
			return false
		}
		entry := false
		for i := range o.Decorators {
			if dec, ok := OpDecorator(p, o.Decorators[i].Decorator); ok && dec.Entry {
				entry = true
			}
		}
		if !entry {
			return false
		}
	}
	return len(ops) > 0
}

// TestFakeNames は fakes.go の公開識別子一覧を返す（GO_REQ13）。
func TestFakeNames(view *ir.View) []TestName {
	k, _ := TestKitOf(view)
	if !k.HasFakes() {
		return nil
	}
	var out []TestName
	for _, p := range k.Fakes() {
		what, decl := "", p.FQN
		switch p.Kind {
		case KitLeaves:
			what = "葉のにせもの " + p.Fake
		case KitState:
			what = "状態の単位 " + p.FQN + " のにせもの " + p.Fake
		case KitClassify:
			what = "分類 " + p.FQN + " の述語のにせもの " + p.Fake
		case KitExternal:
			what, decl = "別の名前空間 "+p.FQN+" の口のにせもの "+p.Fake, ""
		case KitSeams:
			what = "継ぎ目のにせもの " + p.Fake
		}
		out = append(out, TestName{Name: p.Fake, Decl: decl, What: what})
	}
	out = append(out,
		TestName{Name: "Fakes", What: "にせもののまとめ Fakes"},
		TestName{Name: "NewOps", What: "テストの中の組み立て NewOps"})
	return out
}
