package check

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// shown は、export の宣言が見せている宣言一つの、見せ方（NS_REQ6 のメッセージに使う）。
type shown struct {
	by  string // 見せている export の宣言（種類と FQN）
	how string // 見せ方（「引数の型」など）
}

// checkExports は NS_REQ6（main/docs/check.md「op の宣言と本体」の「export」）: export の宣言が見せる宣言に、export がない。
// 診断は、export のない宣言ごとに一つで、位置は、その宣言。メッセージには、最初に見つけた見せ方を示す。
func checkExports(ix *index, comp *computer, r *reporter) {
	need := map[string]shown{}
	add := func(fqn, by, how string) {
		if _, ok := need[fqn]; !ok && fqn != "" {
			need[fqn] = shown{by: by, how: how}
		}
	}
	var addType func(t ir.Type, by, how string)
	addType = func(t ir.Type, by, how string) {
		switch x := t.(type) {
		case ir.RefType:
			// その場で書いた model は、持ち主の宣言の一部: そのフィールドの型を、持ち主が見せる宣言に数える
			if m := ix.model(x.Target); m != nil && m.SynthesizedFrom != nil {
				for _, f := range m.Fields {
					addType(f.Type, by, how+"の、フィールド "+f.Name+" の型")
				}
				return
			}
			add(x.Target, by, how)
		case ir.OptionalType:
			addType(x.Of, by, how)
		case ir.ArrayType:
			addType(x.Of, by, how)
		case ir.CaseType:
			addType(x.Of, by, how)
			add(x.Classify, by, how+"を絞り込む分類")
		}
	}
	addState := func(fqn, by, how string) {
		if s := ix.state(fqn); s != nil {
			addType(s.Type, by, how)
		}
	}
	// addEffects は、効果の並びが書き込む状態の型と、遷移の分類（行の遷移の分類と、行の引数の型を含む）を数える
	addEffects := func(effects []ir.EffectRef, by string) {
		for _, e := range effects {
			for _, s := range ix.effectWrites(e) {
				addState(s, by, "効果が書き込む状態 "+s+" の型")
			}
			n, ok := e.(ir.NamedEffect)
			if !ok {
				continue
			}
			eff := ix.effect(n.Effect)
			if eff == nil {
				continue
			}
			if t, ok := eff.Target.(ir.TransitionTarget); ok {
				add(t.Of, by, "効果 "+n.Effect+" の遷移の分類")
			}
			if eff.Row != nil {
				if eff.Row.Classify != nil {
					add(*eff.Row.Classify, by, "効果 "+n.Effect+" の行の遷移の分類")
				}
				for _, prm := range eff.Params {
					if prm.Name == eff.Row.Param {
						addType(prm.Type, by, "効果 "+n.Effect+" の行の引数の型")
					}
				}
			}
		}
	}
	for _, ns := range ix.p.Namespaces {
		for _, d := range ns.Decls {
			switch x := d.(type) {
			case ir.Op:
				// 宣言の写し x ではなく、計算した Signature を持つ op（index が持つ）を見る
				if o := ix.op(x.Name); o != nil && o.Exported {
					by := "op " + o.Name
					for _, p := range o.Params {
						addType(p.Type, by, "引数の型")
					}
					addType(o.Returns, by, "戻り値の型")
					for _, e := range o.Signature.Exceptions {
						add(e, by, "例外")
					}
					// op の名前空間の外から見た署名が足す例外（デコレータの outer throws。main/docs/check.md「Sig(O, v)」）
					for _, e := range comp.signature(o, ix.namespaceOf(o.Name)+"\x00").Exceptions {
						add(e, by, "外から見た例外")
					}
					addEffects(o.Signature.Effects, by)
					for _, s := range o.Signature.Reads {
						addState(s, by, "読む状態 "+s+" の型")
					}
				}
			case ir.Model:
				if x.Exported {
					by := "model " + x.Name
					for _, f := range x.Fields {
						addType(f.Type, by, "フィールド "+f.Name+" の型")
					}
					if x.Index != nil {
						addType(x.Index.Key, by, "インデックスのキーの型")
						addType(x.Index.Value, by, "インデックスの値の型")
					}
					if x.Extends != nil {
						add(x.Extends.Base, by, "元の model")
					}
				}
			case ir.Scalar:
				if x.Exported {
					addType(x.Base, "scalar "+x.Name, "元の型")
				}
			case ir.Union:
				if x.Exported {
					by := "union " + x.Name
					for _, a := range x.Arms {
						addType(a.Type, by, "アーム "+a.Name+" の型")
					}
					for _, m := range x.Members {
						add(m.Target, by, "要素")
					}
				}
			case ir.Exception:
				if x.Exported {
					for _, p := range x.Params {
						addType(p.Type, "exception "+x.Name, "引数 "+p.Name+" の型")
					}
					if x.Shape != nil {
						addType(ir.RefType{Target: *x.Shape}, "exception "+x.Name, "形の型")
					}
				}
			case ir.Classify:
				if x.Exported {
					by := "classify " + x.Name
					switch s := x.Subject.(type) {
					case ir.TypeSubject:
						addType(s.Type, by, "対象の型")
					case ir.OpSubject:
						add(s.Op, by, "対象の op")
					case ir.StatesSubject:
						for _, st := range s.States {
							addState(st, by, "対象の状態 "+st+" の型")
						}
					}
					for _, c := range x.Cases {
						for _, as := range c.As {
							addType(as.Type, by, "ケース "+c.Name+" の as の型")
						}
					}
				}
			case ir.Decorator:
				if x.Exported {
					by := "decorator " + x.Name
					addCase := func(c *ir.CaseKind, how string) {
						if c == nil {
							return
						}
						if c.Classify != nil {
							add(*c.Classify, by, how+"の分類")
						}
						if c.Subject != nil {
							addType(c.Subject, by, how+"の型")
						}
					}
					for _, p := range x.Params {
						switch pt := p.Type.(type) {
						case ir.TypeParam:
							for _, t := range pt.Types {
								addType(t, by, "引数 "+p.Name+" の型")
							}
						case ir.AnyParam:
							addCase(pt.Case, "引数 "+p.Name+" の case of ")
						}
					}
					for i := range x.CaseTargets {
						addCase(&x.CaseTargets[i], "付ける先の case of ")
					}
					for _, cs := range [][]ir.ThrowsClause{x.Throws, x.OuterThrows} {
						for _, c := range cs {
							for _, e := range c.Exceptions {
								add(e, by, "throws の例外")
							}
						}
					}
					for _, c := range x.Catches {
						for _, e := range c.Exceptions {
							add(e, by, "catches の例外")
						}
					}
					// effects と reads の節（本体が呼ぶものは、数えない: 未決 #606）
					addEffects(x.Effects, by)
					for _, s := range ix.readStates(x.Reads) {
						addState(s, by, "読む状態 "+s+" の型")
					}
					if x.Alias != nil {
						add(x.Alias.Target, by, "別名が指すデコレータ")
					}
				}
			}
		}
	}
	for _, ns := range ix.p.Namespaces {
		for _, d := range ns.Decls {
			name := ir.NameOf(d)
			s, ok := need[name]
			if !ok {
				continue
			}
			kind, span, exported, counted := exportState(d)
			// 語彙の宣言（Span.file が hozo: で始まる）は、数えない
			if !counted || exported || strings.HasPrefix(span.File, "hozo:") {
				continue
			}
			delete(need, name) // 同じ FQN の宣言が二つあっても（RES_REQ6）、診断は一つ
			r.errorAt("NS_REQ6", span, sprintf("%s %s に export がない: export の %s が、別のプロジェクトに見せている（%s）。%s %s に export を付ける", kind, name, s.by, s.how, kind, name))
		}
	}
}

// exportState は、宣言の種類の語、位置、export の有無を返す。counted が偽なら、NS_REQ6 が数えない宣言
// （export を付けられない宣言と、その場で書いた model: 持ち主の宣言の一部）。
func exportState(d ir.Decl) (kind string, span ir.Span, exported, counted bool) {
	switch x := d.(type) {
	case ir.Op:
		return "op", x.Span, x.Exported, true
	case ir.Model:
		return "model", x.Span, x.Exported, x.SynthesizedFrom == nil
	case ir.Scalar:
		return "scalar", x.Span, x.Exported, true
	case ir.Union:
		return "union", x.Span, x.Exported, true
	case ir.Exception:
		return "exception", x.Span, x.Exported, true
	case ir.Classify:
		return "classify", x.Span, x.Exported, true
	case ir.Decorator:
		return "decorator", x.Span, x.Exported, true
	}
	return "", ir.Span{}, false, false
}
