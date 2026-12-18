package golang

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 定義パッケージ・テストパッケージに生成される公開識別子一覧（衝突検査 GO_REQ16 用）。

// PublicKind は定義パッケージの公開識別子の種類。
type PublicKind int

const (
	PublicType PublicKind = iota
	PublicArm
	PublicEffect
	PublicClassify
	PublicCase
	PublicClassifyFunc
	PublicCases
	PublicStateUnit
	PublicOps
	PublicNew
	PublicLeaves
	PublicSeams
	PublicDep
	PublicExceptionNew
	// PublicAmbient は ambient.go に人が書く公開名（GO_REQ4）。
	PublicAmbient
	// PublicCalls は calls op の口 `<Op>Calls`（GO_REQ7）。
	PublicCalls
)

// PublicName は定義パッケージの公開識別子 1 件。
type PublicName struct {
	Name string
	Kind PublicKind
	// Decl は診断位置用の元宣言 FQN（Ops / New / Leaves / Seams・他名前空間口は ""）。
	Decl   string
	Detail string
	What   string
}

// PublicNames は定義パッケージの全公開識別子を返す（衝突検出は呼び出し側で行う: GO_REQ16）。
func PublicNames(view *ir.View) []PublicName {
	p := &view.Program
	if p == nil {
		return nil
	}
	ns := p.Namespace(view.Viewer)
	if ns == nil {
		return nil
	}
	declNS := map[string]string{}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := declNS[ir.Base(d).Name]; !dup {
				declNS[ir.Base(d).Name] = p.Namespaces[i].Name
			}
		}
	}
	typeName := func(fqn string) string { return TypeName(fqn, declNS[fqn]) }
	var out []PublicName
	add := func(name string, kind PublicKind, decl, detail, what string) {
		out = append(out, PublicName{Name: name, Kind: kind, Decl: decl, Detail: detail, What: what})
	}
	for _, d := range ns.Decls {
		if d == nil {
			continue
		}
		name := ir.Base(d).Name
		switch x := d.(type) {
		case ir.Model:
			if x.SynthesizedFrom != nil {
				if _, fromOp := ir.As[ir.Op](p.Lookup(ir.Val(x.SynthesizedFrom))); fromOp {
					continue // View が見る側のために合成した model は、基底が出さない（GO_REQ1）
				}
			}
			// model は構造体のみ生成しコンストラクタは作らない（GO_REQ4）
			add(typeName(name), PublicType, name, "", "model "+name)
		case ir.Scalar:
			add(typeName(name), PublicType, name, "", ir.KindOf(d)+" "+name)
		case ir.Exception:
			add(typeName(name), PublicType, name, "", ir.KindOf(d)+" "+name)
			if x.Shape != nil && x.Body != nil {
				add("New"+typeName(name), PublicExceptionNew, name, "", "exception "+name+" の作る関数")
			}
		case ir.Ambient:
			add(FieldName(name[strings.LastIndex(name, ".")+1:]), PublicAmbient, name, "", "ambient "+name+"（人が ambient.go に書く名前）")
		case ir.Union:
			if x.Variant != ir.UnionArms {
				continue
			}
			add(typeName(name), PublicType, name, "", "union "+name)
			for _, a := range x.Arms {
				// union と同名前空間の model ref 以外のアームにはラッパー型 <Union><Arm> を生成する
				if r, ok := a.Type.(ir.RefType); ok {
					if m, isModel := ir.As[ir.Model](p.Lookup(r.Target)); isModel && declNS[m.Name] == declNS[name] {
						continue
					}
				}
				add(typeName(name)+Capitalize(a.Name), PublicArm, name, a.Name, "union "+name+" のアーム "+a.Name+" を包む型")
			}
		case ir.Effect:
			if x.Implicit {
				continue // implicit effect fn は、何も出さない（GO_REQ1）
			}
			add(EffectConst(name), PublicEffect, name, "", "effect "+name)
		case ir.Classify:
			if x.DecidedBy != ir.DecidedPredicate {
				continue
			}
			typ := typeName(name)
			add(typ, PublicClassify, name, "", "classify "+name)
			for _, c := range x.Cases {
				k := CaseConst(typ, c.Name)
				add(k, PublicCase, name, c.Name, "classify "+name+" のケースの定数 "+k)
			}
			add("Classify"+typ, PublicClassifyFunc, name, "", "classify "+name+" の判定関数")
			if _, isState := x.SubjectStates(); !isState {
				add(typ+"Cases", PublicCases, name, "", "classify "+name+" の述語のインターフェース")
			}
		}
	}
	s := ShapeOf(view)
	for _, u := range s.States {
		add(u.TypeName, PublicStateUnit, u.FQN, "", "状態の単位 "+u.FQN)
	}
	if len(s.Ops) > 0 {
		add("Ops", PublicOps, "", "", "インターフェース Ops")
		add("New", PublicNew, "", "", "関数 New")
	}
	if len(s.Leaves) > 0 {
		add("Leaves", PublicLeaves, "", "", "インターフェース Leaves")
	}
	for _, o := range s.Ops {
		if o.Calls {
			add(CallsTypeName(o.FQN), PublicCalls, o.FQN, "", "op "+o.FQN+" の calls の口 "+CallsTypeName(o.FQN))
		}
	}
	if len(s.Seams) > 0 {
		add("Seams", PublicSeams, "", "", "インターフェース Seams")
	}
	for _, d := range s.Deps {
		add(d.TypeName, PublicDep, "", d.Namespace, "別の名前空間 "+d.Namespace+" の口")
	}
	return out
}

// TestName はテストパッケージの公開識別子 1 件（GO_REQ12）。
type TestName struct {
	Name string
	Decl string
	What string
}

// PublicTestNames はテストパッケージの全公開識別子を返す（GO_REQ12 / GO_REQ16）。
func PublicTestNames(view *ir.View) []TestName {
	p := &view.Program
	if p == nil {
		return nil
	}
	ns := p.Namespace(view.Viewer)
	if ns == nil {
		return nil
	}
	var out []TestName
	leaves := ShapeOf(view).Leaves
	if len(leaves) > 0 {
		out = append(out,
			TestName{Name: "LeafCases", What: "葉のケースのまとめ LeafCases"},
			TestName{Name: "RunLeaves", What: "葉のケースを走らせる RunLeaves"})
	}
	for _, fqn := range leaves {
		m := MethodName(fqn)
		out = append(out,
			TestName{Name: m + "Cases", Decl: fqn, What: "op " + fqn + " のケースの口 " + m + "Cases"},
			TestName{Name: m + "Case", Decl: fqn, What: "op " + fqn + " のケース " + m + "Case"})
	}
	for _, d := range ns.Decls {
		c, ok := ir.As[ir.Classify](d)
		if !ok || c.DecidedBy != ir.DecidedPredicate {
			continue
		}
		if _, isState := c.SubjectStates(); isState {
			continue
		}
		name := TypeName(c.Name, view.Viewer)
		out = append(out,
			TestName{Name: name + "Examples", Decl: c.Name, What: "分類 " + c.Name + " の例の口 " + name + "Examples"},
			TestName{Name: "Run" + name, Decl: c.Name, What: "分類 " + c.Name + " の例を走らせる Run" + name})
	}
	if decorators := SeamDecorators(ShapeOf(view)); len(decorators) > 0 {
		out = append(out,
			TestName{Name: "SeamCases", What: "デコレータのケースのまとめ SeamCases"},
			TestName{Name: "RunSeams", What: "デコレータのケースを走らせる RunSeams"})
		for _, fqn := range decorators {
			name := SeamCasesName(fqn)
			out = append(out,
				TestName{Name: name + "Cases", Decl: fqn, What: "デコレータ " + fqn + " のケースの口 " + name + "Cases"},
				TestName{Name: name + "Case", Decl: fqn, What: "デコレータ " + fqn + " のケース " + name + "Case"})
		}
	}
	return append(out, TestFakeNames(view)...)
}
