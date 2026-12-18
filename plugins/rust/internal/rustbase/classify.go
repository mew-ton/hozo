package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// classify.rs の生成（述語分類ごとの enum / name / `<C>Cases` / `classify_<c>`: RUST_REQ7）。

func (e *emitter) predicateClassifies() []*ir.Classify {
	var out []*ir.Classify
	for _, d := range e.ns.Decls {
		if c, ok := ir.As[ir.Classify](d); ok && c.DecidedBy == ir.DecidedPredicate {
			out = append(out, c)
		}
	}
	return out
}

func absentCase(c *ir.Classify) string { return ir.Val(c.Absent) }

func (e *emitter) genClassify() string {
	var blocks []string
	for _, c := range e.predicateClassifies() {
		name := e.typeName(c.Name)
		fqn := rustlang.RustString(c.Name)
		_, ofStates := c.SubjectStates()

		var def, names strings.Builder
		def.WriteString(doc(describe(name, c.Description, "classify "+c.Name+"。"), ""))
		def.WriteString("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum " + name + " {\n")
		for i := range c.Cases {
			cs := &c.Cases[i]
			def.WriteString(doc(body(cs.Description), "    ") + "    " + rustlang.TypeForm(cs.Name) + ",\n")
			names.WriteString("            " + name + "::" + rustlang.TypeForm(cs.Name) + " => " + rustlang.RustString(cs.Name) + ",\n")
		}
		def.WriteString("}\n")
		blocks = append(blocks, def.String(), "impl "+name+" {\n    /// name は、ケースの、仕様での名前。\n    pub fn name(self) -> &'static str {\n        match self {\n"+
			names.String()+"        }\n    }\n}\n")

		fn := rustlang.ClassifyFunc(c.Name)
		var head string
		var results []string
		if ofStates {
			head = doc(fn+" は状態を "+c.Name+" で分類する。すべての述語を呼び、真になった数を数える。", "") +
				"pub fn " + fn + "(s: &dyn " + rustlang.StateUnitName(c.Name) + ") -> " + result(name) + " {\n"
			for i := range c.Cases {
				results = append(results, "s."+rustlang.Ident(c.Cases[i].Name)+"()")
			}
		} else {
			subject := e.rustType(c.SubjectType(), c.Name)
			var trait strings.Builder
			trait.WriteString(doc(name+"Cases は分類 "+c.Name+" のケースごとの述語。人が実装し、この分類を match に使う名前空間の Impl::new に渡す。\n"+unwrittenNote, ""))
			trait.WriteString(unwrittenAllow + "pub trait " + name + "Cases {\n")
			for i := range c.Cases {
				cs := &c.Cases[i]
				if cs.Name == absentCase(c) {
					results = append(results, "Ok(v.is_none())") // ない側のケースは、述語を持たない
					continue
				}
				method := rustlang.Ident(cs.Name)
				trait.WriteString("    /// " + method + " はケース " + cs.Name + " の述語。\n    fn " + method + "(&self, v: &" + subject + ") -> " + result("bool") + unwrittenBody(c.Name+"."+cs.Name))
				call := "c." + method + "(v)"
				if hit := e.caseHits(c, cs); hit != "" {
					call = "if " + hit + " { " + call + " } else { Ok(false) }"
				}
				results = append(results, call)
			}
			trait.WriteString("}\n")
			blocks = append(blocks, trait.String())
			head = doc(fn+" は v を "+c.Name+" で分類する。すべての述語を呼び、真になった数を数える。", "") +
				"pub fn " + fn + "(c: &dyn " + name + "Cases, v: &" + subject + ") -> " + result(name) + " {\n"
		}
		var b strings.Builder
		b.WriteString(head + "    hozo_runtime::classify(\n        " + fqn + ",\n        [\n")
		for i := range c.Cases {
			b.WriteString("            (" + rustlang.RustString(c.Cases[i].Name) + ", " + name + "::" + rustlang.TypeForm(c.Cases[i].Name) + ", " + results[i] + "),\n")
		}
		b.WriteString("        ],\n    )\n}\n")
		blocks = append(blocks, b.String())
	}
	return strings.Join(blocks, "\n")
}

// caseHits は型ベースの絞り込み as を持つケースの事前判定式を返す（述語絞り込み・as なしは "": RUST_REQ7）。
func (e *emitter) caseHits(c *ir.Classify, cs *ir.ClassifyCase) string {
	if len(cs.As) == 0 {
		return ""
	}
	as := cs.As[0]
	switch as.By {
	case ir.NarrowPresence:
		return "v.is_some()"
	case ir.NarrowVariant:
		ref, isRef := c.SubjectType().(ir.RefType)
		u, isUnion := ir.As[ir.Union](e.lookup(ref.Target))
		if !isRef || !isUnion {
			break
		}
		enum := e.typePath(u.Name, c.Name)
		var patterns []string
		for _, a := range u.Arms {
			if !ir.TypeEqual(stripCase(a.Type), stripCase(as.Type)) {
				continue
			}
			pattern := enum + "::" + rustlang.TypeForm(a.Name)
			if !isLiteralType(a.Type) {
				pattern += "(_)"
			}
			patterns = append(patterns, pattern)
		}
		if len(patterns) > 0 {
			return "matches!(v, " + strings.Join(patterns, " | ") + ")"
		}
	case ir.NarrowLiteral:
		lt, isLiteral := as.Type.(ir.LiteralType)
		value, isBool := lt.Literal.(ir.BooleanLiteral)
		if !isLiteral || !isBool {
			break
		}
		_, optional := c.SubjectType().(ir.OptionalType)
		switch {
		case optional && value.Value:
			return "*v == Some(true)"
		case optional:
			return "*v == Some(false)"
		case value.Value:
			return "*v"
		}
		return "!*v"
	default:
		return "" // 述語の要る絞り込み
	}
	e.errorf(codeInternal, c.Name, "classify %s のケース %s の絞り込み（%s）から、当たるかの式を作れない（検査を通った IR には来ないはずの形）", c.Name, cs.Name, ir.Text(as.By))
	return ""
}
