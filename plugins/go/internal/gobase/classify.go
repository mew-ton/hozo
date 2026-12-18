package gobase

import (
	"strconv"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (e *emitter) predicateClassifies() []*ir.Classify {
	var out []*ir.Classify
	for _, d := range e.ns.Decls {
		if c, ok := ir.As[ir.Classify](d); ok && c.DecidedBy == ir.DecidedPredicate {
			out = append(out, c)
		}
	}
	return out
}

func (e *emitter) classifyComment(c *ir.Classify) string {
	return comment(describe(e.typeName(c.Name), c.Description, "classify "+c.Name+"。"))
}

func casesComment(name, fqn string) string {
	return comment(name + "Cases は分類 " + fqn + " のケースごとの述語。人が実装し、この分類を match に使う名前空間の New に渡す。")
}

func classifyFuncComment(name, fqn string, state bool) string {
	if state {
		return comment("Classify" + name + " は、状態の分類 " + fqn + " の今のケースを返す。すべての述語を呼び、真になった数を数える。")
	}
	return comment("Classify" + name + " は v を " + fqn + " で分類する。すべての述語を呼び、真になった数を数える。")
}

func (e *emitter) caseConsts(c *ir.Classify) (names, comments []string) {
	name := e.typeName(c.Name)
	for _, cs := range c.Cases {
		names = append(names, golang.CaseConst(name, cs.Name))
		comments = append(comments, comment(body(cs.Description)))
	}
	return names, comments
}

// variantArm は型 t に一致する union u のアームを返す（2 件以上一致すれば GO_REQ20）。
func (e *emitter) variantArm(u *ir.Union, t ir.Type, at string) (armType, bool) {
	var found []armType
	for _, a := range e.armTypes(u) {
		if ir.TypeEqual(a.typ, t) {
			found = append(found, a)
		}
	}
	switch len(found) {
	case 1:
		return found[0], true
	case 0:
		e.errorf(codeInternal, at, "分類 %s の variant の絞り込みの型 %s と等しい型のアームが、union %s にない（検査を通った IR には来ないはずの形）", at, golang.TypeDisplay(t), u.Name)
	default:
		e.errorf(codeVariant, at, "分類 %s の絞り込みの型 %s と等しい型のアームが、union %s に二つ以上ある（%s と %s）。どのアームかを、型で分けられない",
			at, golang.TypeDisplay(t), u.Name, found[0].name, found[1].name)
	}
	return armType{}, false
}

// remainingArms は variant 分類で他ケースに現れないアームを宣言順・Go 型重複なしで返す。
func (e *emitter) remainingArms(u *ir.Union, c *ir.Classify) []armType {
	var out []armType
	seen := map[string]bool{}
	for _, a := range e.armTypes(u) {
		named := false
		for _, cs := range c.Cases {
			for _, as := range cs.As {
				if as.By != ir.NarrowElse && ir.TypeEqual(as.Type, a.typ) {
					named = true
				}
			}
		}
		if named || seen[a.goName] {
			continue
		}
		seen[a.goName] = true
		out = append(out, a)
	}
	return out
}

func (e *emitter) unionOf(t ir.Type) *ir.Union {
	for {
		switch x := t.(type) {
		case ir.CaseType:
			t = x.Of
			continue
		case ir.OptionalType:
			t = x.Of
			continue
		case ir.RefType:
			u, _ := ir.As[ir.Union](e.lookup(x.Target))
			return u
		}
		return nil
	}
}

func (e *emitter) armGoType(f *fileGen, u *ir.Union, a armType) string {
	return f.im.Qualifier(e.declNS[u.Name]) + a.goName
}

type classifyPart int

const (
	classifyAll classifyPart = iota
	classifyTypes
	classifyDef
)

// genClassify は述語分類の classify.go を生成する（part で全体・types パッケージ分・定義パッケージ分を切り替える: GO_REQ2 / GO_REQ8）。
func (e *emitter) genClassify(part classifyPart) *fileGen {
	var cs []*ir.Classify
	for _, c := range e.predicateClassifies() {
		if _, isState := c.SubjectStates(); part == classifyTypes && isState {
			continue
		}
		cs = append(cs, c)
	}
	if len(cs) == 0 {
		return nil
	}
	f := e.newFile(fileClassify, true)
	if part == classifyTypes {
		f = e.newTypesFile(fileClassify)
	}
	rt := func() string { return f.im.Add(runtimePath, "runtime") }
	for _, c := range cs {
		name := e.typeName(c.Name)
		if _, isState := c.SubjectStates(); part == classifyDef && !isState {
			e.reexportClassify(f, c, f.im.Add(e.layout.TypesPath, e.layout.TypesName))
			continue
		}
		f.print(e.classifyComment(c))
		f.printf("type %s int\n\nconst (\n", name)
		names, comments := e.caseConsts(c)
		for i, n := range names {
			f.print(indent(comments[i]))
			if i == 0 {
				f.printf("\t%s %s = iota\n", n, name)
			} else {
				f.printf("\t%s\n", n)
			}
		}
		f.print(")\n\n")
		ctx := f.im.Add("context", "context")
		_, isState := c.SubjectStates()
		if !isState {
			subject := c.SubjectType()
			f.print(casesComment(name, c.Name))
			f.printf("type %sCases interface {\n", name)
			for _, cs := range c.Cases {
				if cs.Name == ir.Val(c.Absent) {
					continue // ない側のケースは、述語を持たない（GO_REQ8）
				}
				f.printf("\t// %s はケース %s の述語。\n\t%s(ctx %s.Context, v %s) (bool, error)\n", golang.Capitalize(cs.Name), cs.Name, golang.Capitalize(cs.Name), ctx, f.goType(subject))
			}
			f.print("}\n\n")
			f.print(classifyFuncComment(name, c.Name, false))
			f.printf("func Classify%s(ctx %s.Context, c %sCases, v %s) (%s, error) {\n\tvar hits []string\n\tvar kind %s\n\tvar first error\n",
				name, ctx, name, f.goType(subject), name, name)
			for _, cs := range c.Cases {
				if cs.Name == ir.Val(c.Absent) {
					f.print("if v == nil {\nhits = append(hits, " + strconv.Quote(cs.Name) + ")\nkind = " + golang.CaseConst(name, cs.Name) + "\n}\n")
					continue
				}
				call := classifyCase("c."+golang.Capitalize(cs.Name)+"(ctx, v)", cs.Name, golang.CaseConst(name, cs.Name))
				// 型ベースの絞り込み as を持つケースは型不一致なら述語を呼ばずに偽とする
				guard := ""
				if len(cs.As) > 0 {
					switch cs.As[0].By {
					case ir.NarrowPresence:
						guard = "v != nil"
					case ir.NarrowLiteral:
						has := ""
						if _, optional := strip(subject).(ir.OptionalType); optional {
							has = "v != nil && "
						}
						star := ""
						if has != "" {
							star = "*"
						}
						if lit := literalOf(cs); lit != nil && *lit {
							guard = has + star + "v"
						} else if lit != nil {
							guard = has + "!" + star + "v"
						}
					case ir.NarrowVariant:
						if u := e.unionOf(subject); u != nil {
							if a, ok := e.variantArm(u, cs.As[0].Type, c.Name); ok {
								guard = "_, is := v.(" + e.armGoType(f, u, a) + "); is"
							}
						}
					}
				}
				if guard != "" {
					call = "if " + guard + " {\n" + call + "}\n"
				}
				f.print(call)
			}
			e.classifyTail(f, c, rt())
			continue
		}
		f.print(classifyFuncComment(name, c.Name, true))
		f.printf("func Classify%s(ctx %s.Context, s %s) (%s, error) {\n\tvar hits []string\n\tvar kind %s\n\tvar first error\n",
			name, ctx, golang.StateUnitName(c.Name), name, name)
		for _, cs := range c.Cases {
			f.print(classifyCase("s."+golang.Capitalize(cs.Name)+"(ctx)", cs.Name, golang.CaseConst(name, cs.Name)))
		}
		e.classifyTail(f, c, rt())
	}
	return f
}

// classifyCase は述語 1 件を呼び、最初の error を first に保持したまま残りの述語も評価する。
func classifyCase(call, caseName, caseConst string) string {
	return "if ok, err := " + call + "; err != nil {\nif first == nil {\nfirst = err\n}\n} else if ok {\n" +
		"hits = append(hits, " + strconv.Quote(caseName) + ")\nkind = " + caseConst + "\n}\n"
}

// classifyTail は判定関数の末尾を出力する（0 件または 2 件以上真なら *runtime.ClassificationError: GO_REQ8）。
func (e *emitter) classifyTail(f *fileGen, c *ir.Classify, rt string) {
	f.print("\tif first != nil {\n\t\treturn kind, first\n\t}\n")
	f.print("\tswitch len(hits) {\n\tcase 1:\n\t\treturn kind, nil\n")
	f.printf("\t}\n\treturn kind, &%s.ClassificationError{Classify: %s, Hits: hits}\n}\n\n", rt, strconv.Quote(c.Name))
}

// genEntryClassify は分割出力の入口パッケージ用 classify.go（再公開）を生成する。
func (e *emitter) genEntryClassify() *fileGen {
	cs := e.predicateClassifies()
	if len(cs) == 0 {
		return nil
	}
	f := e.newFile(fileClassify, false)
	inner := f.im.Add(e.layout.DefPath, e.layout.DefName)
	for _, c := range cs {
		e.reexportClassify(f, c, inner)
	}
	return f
}

func (e *emitter) reexportClassify(f *fileGen, c *ir.Classify, inner string) {
	{
		name := e.typeName(c.Name)
		f.print(e.classifyComment(c))
		f.printf("type %s = %s.%s\n\nconst (\n", name, inner, name)
		names, comments := e.caseConsts(c)
		for i, n := range names {
			f.print(indent(comments[i]))
			f.printf("\t%s = %s.%s\n", n, inner, n)
		}
		f.print(")\n\n")
		if _, isState := c.SubjectStates(); isState {
			f.print(classifyFuncComment(name, c.Name, true))
			f.printf("func Classify%s(ctx %s.Context, s %s) (%s, error) {\n\treturn %s.Classify%s(ctx, s)\n}\n\n",
				name, f.im.Add("context", "context"), golang.StateUnitName(c.Name), name, inner, name)
			return
		}
		f.print(casesComment(name, c.Name))
		f.printf("type %sCases = %s.%sCases\n\n", name, inner, name)
		f.print(classifyFuncComment(name, c.Name, false))
		f.printf("func Classify%s(ctx %s.Context, c %sCases, v %s) (%s, error) {\n\treturn %s.Classify%s(ctx, c, v)\n}\n\n",
			name, f.im.Add("context", "context"), name, f.goType(c.SubjectType()), name, inner, name)
	}
}
