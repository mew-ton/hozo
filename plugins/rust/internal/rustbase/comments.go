package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、コメントのテキスト（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ14）。文は、Go の基底 go のコメントと同じで、
// 名前だけが、Rust の名前。

// comment は text の行ごとに、字下げ indent と、印 mark（`///`、`//!`）と、空白を付ける（空の行は、印だけ）。末尾に改行を一つ付ける。
// text が空なら ""。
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

// doc は、宣言のコメント（`///`）。
func doc(text, indent string) string { return comment("///", text, indent) }

// body は説明の全文（description.body）。なければ ""。
func body(d *ir.Doc) string {
	if d == nil {
		return ""
	}
	return strings.TrimSpace(d.Body)
}

// wa は「<名前> は<説明>」の形にする。説明が ASCII の文字で始まるなら、「は」の後ろに空白を一つ置く
// （`/// find_user は email からユーザーを引く`）。
func wa(name, description string) string {
	if description != "" && description[0] < 0x80 && description[0] != ' ' {
		return name + " は " + description
	}
	return name + " は" + description
}

// describe は「<名前> は<説明>」。説明がなければ「<名前> は<fallback>」（fallback は `model type.User。` のような、説明がないときの文）。
func describe(name string, d *ir.Doc, fallback string) string {
	if b := body(d); b != "" {
		return wa(name, b)
	}
	return wa(name, fallback)
}

// opComment は、op のコメントのテキスト（Requirement.RUST_REQ14 の「op のコメント」）: 一行目は「<メソッド名> は<説明>」。説明がなければ
// 「<メソッド名> は op <FQN>。」。`引数:` の段は、@param があるときだけ。Throws / Reads / Effects の行は、Op.signature の、それぞれが
// 空でないときだけ。説明の段と次の段の間は、空の行で空ける。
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

// typeDisplay は、コメントの中の型の書き方（Requirement.RUST_REQ14 の「型の表示」）: 核の型は名前、ref は FQN、optional(T) は `T?`、
// array(T) は `T[]`、case はその of。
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

// narrowedParams は、コメントの中の、絞り込んだ引数の書き方（Requirement.RUST_REQ14 の「絞り込んだ引数の表示」）: 効果の引数のうち、
// 型が case のものを、宣言の順に、「、」でつなぐ。一つは `<仕様の引数名> on <分類の FQN>.<ケース名>`（いくつかのケースは " | " でつなぐ）。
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

// joinJa は名前を「、」でつなぐ。
func joinJa(names []string) string { return strings.Join(names, "、") }
