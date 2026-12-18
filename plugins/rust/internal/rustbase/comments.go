package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func comment(mark, text, indent string) string {
	if text == "" {
		return ""
	}
	var b strings.Builder
	for _, line := range strings.Split(strings.TrimRight(text, "\n"), "\n") {
		line = strings.TrimRight(line, " \t")
		if line == "" {
			b.WriteString(indent + mark + "\n")
		} else {
			b.WriteString(indent + mark + " " + line + "\n")
		}
	}
	return b.String()
}

func doc(text, indent string) string { return comment("///", text, indent) }

func body(d *ir.Doc) string {
	if d == nil {
		return ""
	}
	return strings.TrimSpace(d.Body)
}

// wa は「<name> は<description>」を作る（description が ASCII 開始なら空白を挟む）。
func wa(name, description string) string {
	if description != "" && description[0] < 0x80 && description[0] != ' ' {
		return name + " は " + description
	}
	return name + " は" + description
}

func describe(name string, d *ir.Doc, fallback string) string {
	if b := body(d); b != "" {
		return wa(name, b)
	}
	return wa(name, fallback)
}

// opComment は op の doc コメント（説明・引数・Throws / Reads / Effects）を組み立てる（RUST_REQ14）。
func opComment(o *ir.Op) string {
	sections := []string{describe(rustlang.Ident(short(o.Name)), o.Description, "op "+o.Name+"。")}
	if o.Description != nil && len(o.Description.Params) > 0 {
		lines := []string{"引数:"}
		for _, p := range o.Description.Params {
			lines = append(lines, "  - "+rustlang.Ident(p.Name)+": "+strings.ReplaceAll(strings.TrimSpace(p.Text), "\n", " "))
		}
		sections = append(sections, strings.Join(lines, "\n"))
	}
	sig := &o.Signature
	var facts []string
	if len(sig.Exceptions) > 0 {
		facts = append(facts, "Throws: "+strings.Join(sig.Exceptions, ", "))
	}
	if len(sig.Reads) > 0 {
		facts = append(facts, "Reads: "+strings.Join(sig.Reads, ", "))
	}
	if len(sig.Effects) > 0 {
		effects := make([]string, len(sig.Effects))
		for i, fx := range sig.Effects {
			effects[i] = ir.Text(fx) // 宣言は FQN、直に書いた効果は <状態の FQN>.<操作>
		}
		facts = append(facts, "Effects: "+strings.Join(effects, ", "))
	}
	if len(facts) > 0 {
		sections = append(sections, strings.Join(facts, "\n"))
	}
	return strings.Join(sections, "\n\n")
}

func typeDisplay(t ir.Type) string {
	switch x := t.(type) {
	case ir.CoreType:
		return ir.Text(x.Name)
	case ir.RefType:
		return x.Target
	case ir.OptionalType:
		return typeDisplay(x.Of) + "?"
	case ir.ArrayType:
		return typeDisplay(x.Of) + "[]"
	case ir.CaseType:
		return typeDisplay(x.Of)
	case ir.LiteralType:
		return ir.LiteralString(x.Literal)
	case ir.NeverType:
		return "never"
	}
	return ""
}

func narrowedParams(x *ir.Effect) string {
	var parts []string
	for _, p := range x.Params {
		c, ok := p.Type.(ir.CaseType)
		if !ok {
			continue
		}
		cases := make([]string, len(c.Cases))
		for i, name := range c.Cases {
			cases[i] = c.Classify + "." + name
		}
		parts = append(parts, p.Name+" on "+strings.Join(cases, " | "))
	}
	return strings.Join(parts, "、")
}

func joinJa(names []string) string { return strings.Join(names, "、") }
