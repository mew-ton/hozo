package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"slices"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
)

// このファイルは types.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ4、Requirement.RUST_REQ5）: model、scalar、union、exception、
// effect を、宣言の順に一つずつ。model、scalar、union は、すぐ後ろに、JSON の読み書きの impl。フィールドのない model は、まだ実装して
// いない（checkUnimplemented が断る）。

// rustType は型 t の、基底のファイルでの Rust の型（Requirement.RUST_REQ4 の表。書き方の持ち主は rustlang.Types）。N の型は、修飾なし。
// 別の名前空間の型は、完全なパス（typePath）。リテラルの型は、型の位置に出ない（先に、checkLiteralTypes が断る）。never は、op の戻り値に
// だけ出て、opReturn が書く。at は診断の位置。
func (e *emitter) rustType(t ir.Type, at string) string {
	switch x := t.(type) {
	case ir.CoreType:
		if s := rustlang.CoreType(x.Name); s != "" {
			return s
		}
	case ir.RefType:
		return e.typePath(x.Target, at)
	case ir.OptionalType:
		return "Option<" + e.rustType(x.Of, at) + ">"
	case ir.ArrayType:
		return "Vec<" + e.rustType(x.Of, at) + ">"
	case ir.CaseType:
		return e.rustType(x.Of, at)
	}
	e.errorf(codeInternal, at, "%s の型 %s に、Rust の型がない（生成器の不具合）", at, typeDisplay(t))
	return "()"
}

// typePath は、宣言 fqn の型の書き方（rustlang.Types の Ref）: N の型は、修飾なしの名前（`use super::*;` で引く）。別の名前空間 M の型は、
// M の型の置き場の出力のパスで、完全なパス（`crate::type_::User`。別のクレートなら `hozo_common::type_::User`。Requirement.RUST_REQ2 の
// 「モジュールとパス」）。
func (e *emitter) typePath(fqn, at string) string {
	if _, known := e.declNS[fqn]; !known {
		e.errorf(codeInternal, at, "%s が使う型 %s の宣言がない（検査を通った IR には来ないはずの形）", at, fqn)
		return rustlang.TypeName(fqn, "")
	}
	ref, err := e.types.Ref(fqn)
	e.pathError(err, at)
	if err == nil {
		e.checkHidden(ref)
	}
	return ref
}

// declHome は、宣言 fqn の、型の置き場の出力のパス（`crate::type_`。rustlang.Types の ModuleOf）: 別の名前空間の宣言か、別の
// プロジェクトから読んだ宣言。パスを書けない設定は RUST_REQ20（rustlang の誤り）。
func (e *emitter) declHome(fqn, at string) string {
	path, err := e.types.ModuleOf(fqn)
	e.pathError(err, at)
	if err != nil {
		return "crate"
	}
	e.checkHidden(path)
	return path
}

// homePath は、名前空間 m の、型の置き場の出力のパス（`crate::type_`。rustlang.Types の Module）。置き場の source_dir が、この出力の
// ものと違えば RUST_REQ20（rustlang の誤り）。
func (e *emitter) homePath(m, at string) string {
	path, err := e.types.Module(m)
	e.pathError(err, at)
	if err != nil {
		return "crate"
	}
	e.checkHidden(path)
	return path
}

// checkHidden は RUST_REQ20 の最後の行: 完全なパス p が、別のクレートの名前で始まり、mod.rs が、同じ名前のモジュール（相乗りのモジュール、
// 子孫の名前空間の、最初のディレクトリ）を宣言すれば、断る（基底のファイルは `use super::*;` で、そのモジュールを引き、クレートが隠れる）。
// 基底のファイルの名前は、オプション crate にできない（rustlang.CrateNameProblem）。位置なし。
func (e *emitter) checkHidden(p string) {
	first, _, qualified := strings.Cut(p, "::")
	if !qualified || first == "crate" {
		return
	}
	if slices.Contains(e.piggybacks, first) || (e.children != nil && e.children.kids[first] != nil) {
		e.errorf(codeSourceDir, "", "名前空間 %s の mod.rs が宣言するモジュール %s が、型を指す別のクレート %s を隠す（基底のファイルは use super::*; で、そのモジュールを引く）。型の置き場の単位のオプション crate か、子孫の名前空間の出力先か、相乗りのトランスパイラを直す",
			e.view.Viewer, first, first)
	}
}

// pathError は、型の置き場の出力のパスを書けなかった誤り err を、診断にする: rustlang の *Error は、そのコードで（位置なし）、置き場が
// ないことは、生成器の不具合（CFG_REQ15 が通したはずのもの）。
func (e *emitter) pathError(err error, at string) {
	if err == nil {
		return
	}
	if les := rustlang.Errors(err); len(les) > 0 {
		for _, le := range les {
			e.errorf(le.Code, "", "%s", le.Message)
		}
		return
	}
	e.errorf(codeInternal, at, "%s が使う型の置き場を求められない: %v（CFG_REQ15 が通したはずのもの）", at, err)
}

// scalarCore は、scalar s の extends を、核の型までたどった先。たどれなければ ok は偽。
func (e *emitter) scalarCore(s *ir.Scalar) (ir.CoreName, bool) {
	base := s.Base
	for i := 0; i < 64; i++ {
		switch x := base.(type) {
		case ir.CoreType:
			return x.Name, true
		case ir.RefType:
			next, ok := ir.As[ir.Scalar](e.lookup(x.Target))
			if !ok {
				return nil, false
			}
			base = next.Base
		default:
			return nil, false
		}
	}
	return nil, false
}

// structFields は、構造体のフィールドの並び（`    pub <名前>: <型>,`）。types は、フィールドの Rust の型。説明があれば、フィールドの前の行の
// コメント。
func structFields(b *strings.Builder, names, types []string, docs []*ir.Doc) {
	for i, name := range names {
		b.WriteString(doc(body(docs[i]), "    "))
		b.WriteString("    pub " + rustlang.Ident(name) + ": " + types[i] + ",\n")
	}
}

// fieldType は、model m のフィールド f の Rust の型（Requirement.RUST_REQ4 の「型の輪」）: 省略可能なフィールドの中身から、辿る辺だけで、
// m に戻れるなら、`Option<Box<T>>`。ほかは、型の表のまま。
func (e *emitter) fieldType(m *ir.Model, f *ir.Field) string {
	if o, optional := stripCase(f.Type).(ir.OptionalType); optional && e.reaches(o.Of, m.Name, map[string]bool{}) {
		return "Option<Box<" + e.rustType(o.Of, m.Name) + ">>"
	}
	return e.rustType(f.Type, m.Name)
}

// armType は、union u のアーム a のヴァリアントが持つ値の Rust の型（同「union」「型の輪」）: アームの型から、辿る辺だけで、u に戻れるなら、
// `Box<T>`。リテラルの型のアームは、値を持たない（呼ぶ側が、先に分ける）。
func (e *emitter) armType(u *ir.Union, a *ir.UnionArm) string {
	if e.reaches(a.Type, u.Name, map[string]bool{}) {
		return "Box<" + e.rustType(a.Type, u.Name) + ">"
	}
	return e.rustType(a.Type, u.Name)
}

// literalJSON は、リテラル lit の JSON を、Rust の文字列リテラルで書いたもの（Requirement.RUST_REQ5 の「リテラルの JSON」）: `"core"` は
// `"\"core\""`、`2` は `"2"`。文字列のリテラルは、先に、JSON の文字列にする（`"`、`\`、制御文字を、JSON の逃がし方で）。
func literalJSON(lit ir.Literal) string {
	s, isString := lit.(ir.StringLiteral)
	if !isString {
		return rustlang.RustString(languagevocab.LiteralJSON(lit))
	}
	var b strings.Builder
	b.WriteByte('"')
	for _, r := range s.Value {
		switch {
		case r == '"':
			b.WriteString(`\"`)
		case r == '\\':
			b.WriteString(`\\`)
		case r == '\n':
			b.WriteString(`\n`)
		case r == '\r':
			b.WriteString(`\r`)
		case r == '\t':
			b.WriteString(`\t`)
		case r < 0x20:
			b.WriteString(`\u00` + string("0123456789abcdef"[r>>4]) + string("0123456789abcdef"[r&0xf]))
		default:
			b.WriteRune(r)
		}
	}
	b.WriteByte('"')
	return rustlang.RustString(b.String())
}

// genTypes は types.rs の本体。出す宣言がなければ ""。
func (e *emitter) genTypes() string {
	var blocks []string
	for _, d := range e.ns.Decls {
		if !e.typeDecl(d) {
			continue
		}
		switch x := d.(type) {
		// model、scalar、union は、JSON の読み書きの impl の後ろに、確かめる口の impl（Requirement.RUST_REQ4 の「確かめる口」）。
		// model は、その後ろに、下書きと、仕上げる関数（同「下書きと仕上げ」）
		case ir.Model:
			blocks = append(blocks, e.genModel(&x)...)
			blocks = append(blocks, validateImpl(e.typeName(x.Name), e.fillers))
			blocks = append(blocks, e.genDraft(&x)...)
		case ir.Scalar:
			if isAmbient(&x) {
				// ambient の型は、JSON の読み書きも、確かめる口も、持たない（Requirement.RUST_REQ4 の「ambient の型」）
				blocks = append(blocks, e.genAmbient(&x)...)
				continue
			}
			blocks = append(blocks, e.genScalar(&x)...)
			blocks = append(blocks, validateImpl(e.typeName(x.Name), e.fillers))
		case ir.Union:
			blocks = append(blocks, e.genUnion(&x)...)
			blocks = append(blocks, validateImpl(e.typeName(x.Name), e.fillers))
		case ir.Exception:
			blocks = append(blocks, e.genException(&x)...)
		case ir.Effect:
			name := rustlang.EffectConst(x.Name)
			text := describe(name, x.Description, "effect "+x.Name+"。")
			// 宛先が分類の遷移の効果と、行の遷移を持つ効果は、末尾に一行（Requirement.RUST_REQ14 の表の「effect」）
			if _, transition := x.Target.(ir.TransitionTarget); transition {
				text += "\neffects " + effectTarget(&x)
			} else if x.Row != nil {
				if n := narrowedParams(&x); n != "" {
					text += "\n" + n + "、effects " + effectTarget(&x)
				} else {
					text += "\neffects " + effectTarget(&x)
				}
			}
			blocks = append(blocks, doc(text, "")+
				"pub const "+name+": hozo_runtime::Effect = hozo_runtime::Effect("+rustlang.RustString(x.Name)+");\n")
		}
	}
	return strings.Join(blocks, "\n")
}

// genDraft は、model の下書きの構造体と、下書きから値を仕上げる関数 build（Requirement.RUST_REQ4 の「下書きと仕上げ」）。インデックスの
// model は、持たない。下書きのフィールドは、model の構造体のフィールド（リテラルの型のフィールドを除く）と、同じ名前、型、並び。
func (e *emitter) genDraft(m *ir.Model) []string {
	if m.Index != nil {
		return nil
	}
	name := e.typeName(m.Name)
	draft := rustlang.DraftName(name)
	var def, moved strings.Builder
	for i := range m.Fields {
		f := &m.Fields[i]
		if _, literal := f.Type.(ir.LiteralType); literal {
			continue
		}
		field := rustlang.Ident(f.Name)
		def.WriteString("    pub " + field + ": " + e.fieldType(m, f) + ",\n")
		moved.WriteString("            " + field + ": draft." + field + ",\n")
	}
	head := doc(name+" の下書き。値を入れてから、"+name+"::build で仕上げる。", "") + "pub struct " + draft
	value, param := "        let value = "+name+" {};\n", "_draft" // 使わない引数（draft だと、Rust のコンパイラが warning を出す）
	if def.Len() == 0 {
		head += " {}\n"
	} else {
		param = "draft"
		head += " {\n" + def.String() + "}\n"
		value = "        let value = " + name + " {\n" + moved.String() + "        };\n"
	}
	build := "impl " + name + " {\n" +
		doc("下書きから "+name+" を仕上げる。", "    ") +
		"    pub fn build(" + param + ": " + draft + ") -> Result<" + name + ", hozo_runtime::ValidationError> {\n" +
		value +
		"        hozo_runtime::Validate::validate(&value)?;\n" +
		"        Ok(value)\n" +
		"    }\n}\n"
	return []string{head, build}
}

// modelComment は model のコメントのテキスト: 「<型名> は<説明>」と、継承した model なら、継承の一行（Requirement.RUST_REQ14）。
func (e *emitter) modelComment(m *ir.Model) string {
	text := describe(e.typeName(m.Name), m.Description, "model "+m.Name+"。")
	if x := m.Extends; x != nil {
		var clauses []string
		if len(x.Removed) > 0 {
			clauses = append(clauses, joinJa(x.Removed)+" をなくした")
		}
		if len(x.Overridden) > 0 {
			clauses = append(clauses, joinJa(x.Overridden)+" を変えた")
		}
		var added []string
		if b, ok := ir.As[ir.Model](e.lookup(x.Base)); ok {
			inherited := map[string]bool{}
			for _, f := range b.Fields {
				inherited[f.Name] = true
			}
			for _, f := range m.Fields {
				if !inherited[f.Name] {
					added = append(added, f.Name)
				}
			}
		}
		if len(added) > 0 {
			clauses = append(clauses, joinJa(added)+" を足した")
		}
		clause := "何も変えていない"
		if len(clauses) > 0 {
			clause = strings.Join(clauses, "、")
		}
		text += "\n" + x.Base + " を継承し（extends）、" + clause + "もの。" + x.Base + " とは別の型で、暗黙には渡せない。"
	}
	return text
}

// wrapperJSON は、値を一つ包む構造体 name（scalar と、インデックスの model）の、JSON の読み書きの impl: 包んでいる値を、そのまま、
// 読み書きする（Requirement.RUST_REQ5 の「scalar と、インデックスの model」）。
func wrapperJSON(name string) string {
	return "impl hozo_runtime::Json for " + name + " {\n" +
		"    fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {\n" +
		"        hozo_runtime::Json::write(&self.0, s)\n" +
		"    }\n\n" +
		"    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {\n" +
		"        Ok(Self(hozo_runtime::Json::read(d)?))\n" +
		"    }\n}\n"
}

// genModel は、model の構造体と、JSON の読み書きの impl 二つ（hozo_runtime::Json と hozo_runtime::json::Object。Requirement.RUST_REQ5 の
// 「model」）。並びは、どこも、Model.fields の順（リテラルの型のフィールドを含む）。読むときの変数は、その順の通し番号で f0、f1、…。
// リテラルの型のフィールドは、構造体に、フィールドを持たない（代わりの、コメントの行）。インデックスの model は、表を一つ包む構造体と、
// 包んでいる値を、そのまま読み書きする impl 一つ。
func (e *emitter) genModel(m *ir.Model) []string {
	name := e.typeName(m.Name)
	head := doc(e.modelComment(m), "") + "#[derive(Debug, Clone, PartialEq)]\npub struct " + name
	if x := m.Index; x != nil {
		def := head + "(pub std::collections::BTreeMap<" + e.rustType(x.Key, m.Name) + ", " + e.rustType(x.Value, m.Name) + ">);\n"
		return []string{def, wrapperJSON(name)}
	}

	const rt = "hozo_runtime::json::"
	var def, write, vars, arms, literals, fields strings.Builder
	def.WriteString(head + " {")
	if len(m.Fields) > 0 { // フィールドのない model は、`{}` を一行に書く（フィールドのない例外の構造体と同じ形）
		def.WriteString("\n")
	}
	for i := range m.Fields {
		f := &m.Fields[i]
		key, field, v := rustlang.RustString(f.Name), rustlang.Ident(f.Name), "f"+strconv.Itoa(i)
		if lt, literal := f.Type.(ir.LiteralType); literal {
			def.WriteString(comment("//", body(f.Description), "    "))
			def.WriteString("    // " + f.Name + " は、いつも " + typeDisplay(f.Type) + "（Rust のフィールドは、ない）\n")
			json := literalJSON(lt.Literal)
			write.WriteString("        " + rt + "write_literal(&mut m, " + key + ", " + json + ")?;\n")
			vars.WriteString("        let mut " + v + " = false;\n")
			arms.WriteString("                " + key + " => " + v + " = " + rt + "read_literal(&mut a, " + key + ", " + json + ")?,\n")
			literals.WriteString("        " + rt + "required_literal(" + v + ", " + key + ")?;\n")
			continue
		}
		def.WriteString(doc(body(f.Description), "    "))
		def.WriteString("    pub " + field + ": " + e.fieldType(m, f) + ",\n")
		vars.WriteString("        let mut " + v + " = None;\n")
		if _, optional := stripCase(f.Type).(ir.OptionalType); optional {
			write.WriteString("        " + rt + "write_optional(&mut m, " + key + ", &self." + field + ")?;\n")
			arms.WriteString("                " + key + " => " + v + " = " + rt + "read_field(&mut a)?,\n")
			fields.WriteString("            " + field + ": " + v + ",\n")
			continue
		}
		write.WriteString("        " + rt + "write_field(&mut m, " + key + ", &self." + field + ")?;\n")
		arms.WriteString("                " + key + " => " + v + " = Some(" + rt + "read_field(&mut a)?),\n")
		fields.WriteString("            " + field + ": " + rt + "required(" + v + ", " + key + ")?,\n")
	}
	def.WriteString("}\n")
	made := "        Ok(Self {})\n"
	if fields.Len() > 0 {
		made = "        Ok(Self {\n" + fields.String() + "        })\n"
	}
	mut := "mut "
	if len(m.Fields) == 0 {
		mut = "" // フィールドのない model: 何も書かないので、mut は要らない（付けると、Rust のコンパイラが warning を出す）
	}
	json := "impl hozo_runtime::Json for " + name + " {\n" +
		"    fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {\n" +
		"        let " + mut + "m = " + rt + "begin_object(s)?;\n" +
		write.String() +
		"        " + rt + "end_object(m)\n" +
		"    }\n\n" +
		"    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {\n" +
		"        " + rt + "read_object(d)\n" +
		"    }\n}\n"
	// フィールドのない model は、変数も match も持たない: キーがある間、値を読み飛ばす（決定 RUST_ADR14）
	loop := "        while " + rt + "next_key(&mut a)?.is_some() {\n" +
		"            " + rt + "skip(&mut a)?;\n" +
		"        }\n"
	if len(m.Fields) > 0 {
		loop = "        while let Some(key) = " + rt + "next_key(&mut a)? {\n" +
			"            match key.as_str() {\n" +
			arms.String() +
			"                _ => " + rt + "skip(&mut a)?,\n" +
			"            }\n" +
			"        }\n"
	}
	object := "impl " + rt + "Object for " + name + " {\n" +
		"    const NAME: &'static str = " + rustlang.RustString(m.Name) + ";\n\n" +
		"    fn read_fields<'de, A: serde::de::MapAccess<'de>>(mut a: A) -> Result<Self, A::Error> {\n" +
		vars.String() +
		loop +
		literals.String() +
		made +
		"    }\n}\n"
	return []string{def.String(), json, object}
}

// genUnion は、union（arms）の enum と、JSON の読み書きの impl（Requirement.RUST_REQ4 の「union」、Requirement.RUST_REQ5 の「union」）。
// アームは、どこも、宣言の順。アームの見分け方（印か、決め手）は、languagevocab.Analyze が求めたものを、並びに書くだけ。JSON から
// 読めない union（Base.UnionJSON の条件を満たさない）は、read の本体が、hozo_runtime::json::unreadable の一行。
func (e *emitter) genUnion(u *ir.Union) []string {
	name := e.typeName(u.Name)
	fqn := rustlang.RustString(u.Name)
	const rt = "hozo_runtime::json::"
	var def, write, reads strings.Builder
	def.WriteString(doc(describe(name, u.Description, "union "+u.Name+"。"), ""))
	def.WriteString("#[derive(Debug, Clone, PartialEq)]\npub enum " + name + " {\n")
	for i := range u.Arms {
		a := &u.Arms[i]
		variant := rustlang.TypeForm(a.Name)
		def.WriteString(doc(body(a.Description), "    "))
		if lt, literal := a.Type.(ir.LiteralType); literal {
			def.WriteString("    " + variant + ",\n")
			write.WriteString("            Self::" + variant + " => " + rt + "write_literal_value(s, " + literalJSON(lt.Literal) + "),\n")
			reads.WriteString("            " + strconv.Itoa(i) + " => Ok(Self::" + variant + "),\n")
			continue
		}
		def.WriteString("    " + variant + "(" + e.armType(u, a) + "),\n")
		write.WriteString("            Self::" + variant + "(v) => hozo_runtime::Json::write(v, s),\n")
		reads.WriteString("            " + strconv.Itoa(i) + " => Ok(Self::" + variant + "(v.read()?)),\n")
	}
	def.WriteString("}\n")

	read := "        " + rt + "unreadable(d, " + fqn + ")\n"
	if readable, _ := languagevocab.Analyze(e.p, u); readable != nil {
		var arms strings.Builder
		for _, a := range readable.Arms {
			switch {
			case a.Literal != nil:
				arms.WriteString("            " + rt + "Arm::Literal(" + literalJSON(a.Literal) + "),\n")
			case readable.Tag != "":
				arms.WriteString("            " + rt + "Arm::Tag(" + rustlang.RustString(readable.Tag) + ", " + literalJSON(a.TagValue) + "),\n")
			default:
				keys := make([]string, len(a.Keys))
				for i, k := range a.Keys {
					keys[i] = rustlang.RustString(k)
				}
				arms.WriteString("            " + rt + "Arm::Keys(&[" + strings.Join(keys, ", ") + "]),\n")
			}
		}
		read = "        let v = " + rt + "buffer(d)?;\n" +
			"        let arm = v.arm(" + fqn + ", &[\n" + arms.String() + "        ])?;\n" +
			"        match arm {\n" + reads.String() +
			"            _ => Err(v.unreadable(" + fqn + ")),\n" +
			"        }\n"
	}
	json := "impl hozo_runtime::Json for " + name + " {\n" +
		"    fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {\n" +
		"        match self {\n" + write.String() + "        }\n" +
		"    }\n\n" +
		"    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {\n" +
		read +
		"    }\n}\n"
	return []string{def.String(), json}
}

// stripCase は、絞り込んだ型 `T on C.K` の、絞り込まれる前の型（Rust では、同じ型）。ほかは、そのまま。
func stripCase(t ir.Type) ir.Type {
	for {
		c, ok := t.(ir.CaseType)
		if !ok {
			return t
		}
		t = c.Of
	}
}

// genScalar は、scalar の構造体（元の型を一つ包む）と、JSON の読み書きの impl（包んでいる値を、そのまま、読み書きする）。derive は、
// extends を、核の型までたどった先が、float でも unknown でもなければ、Eq、PartialOrd、Ord、Hash も。
func (e *emitter) genScalar(s *ir.Scalar) []string {
	name := e.typeName(s.Name)
	derive := "Debug, Clone, PartialEq"
	if core, ok := e.scalarCore(s); ok && core != ir.CoreFloat && core != ir.CoreUnknown {
		derive += ", Eq, PartialOrd, Ord, Hash"
	}
	def := doc(describe(name, s.Description, "scalar "+s.Name+"。"), "") +
		"#[derive(" + derive + ")]\npub struct " + name + "(pub " + e.rustType(s.Base, s.Name) + ");\n"
	return []string{def, wrapperJSON(name)}
}

// isAmbient は、s が ambient の型か（plugins/language/spec/ir-spec.hozo「model / scalar / union」の Scalar.ambient）。
func isAmbient(s *ir.Scalar) bool { return s.Ambient != nil && *s.Ambient }

// genAmbient は、ambient の型の出し直し（人が書く置き場の型を pub use する）と、その型が満たすことを、コンパイルの時に確かめる
// const _（Requirement.RUST_REQ4 の「ambient の型」）: Clone と、extends で元を書いた型なら、元の型への From。
func (e *emitter) genAmbient(s *ir.Scalar) []string {
	name := e.typeName(s.Name)
	def := doc(describe(name, s.Description, "ambient scalar "+s.Name+"。"), "") +
		"pub use " + rustlang.AmbientPath(e.declNS[s.Name], name) + ";\n"
	var check strings.Builder
	check.WriteString("const _: fn() = || {\n    fn ambient<T: Clone>() {}\n")
	if s.Base != nil {
		check.WriteString("    fn extends<B: From<T>, T>() {}\n")
	}
	check.WriteString("    ambient::<" + name + ">();\n")
	if s.Base != nil {
		check.WriteString("    extends::<" + e.rustType(s.Base, s.Name) + ", " + name + ">();\n")
	}
	check.WriteString("};\n")
	return []string{def, check.String()}
}

// genException は、例外の構造体（引数ごとに、フィールド一つ）と、impl hozo_runtime::Exception（fqn が、例外の FQN を返す）。
func (e *emitter) genException(x *ir.Exception) []string {
	name := e.typeName(x.Name)
	first := name + " は exception " + x.Name + "。"
	if b := body(x.Description); b != "" {
		first = name + ": " + b
	}
	var def strings.Builder
	def.WriteString(doc(first, ""))
	def.WriteString("#[derive(Debug, Clone, PartialEq)]\npub struct " + name + " {")
	if len(x.Params) > 0 {
		def.WriteString("\n")
		names, types := make([]string, len(x.Params)), make([]string, len(x.Params))
		for i, p := range x.Params {
			names[i], types[i] = p.Name, e.rustType(p.Type, x.Name)
		}
		structFields(&def, names, types, make([]*ir.Doc, len(x.Params)))
	}
	def.WriteString("}\n")
	impl := "impl hozo_runtime::Exception for " + name + " {\n" +
		"    fn fqn(&self) -> &'static str {\n" +
		"        " + rustlang.RustString(x.Name) + "\n" +
		"    }\n}\n"
	return []string{def.String(), impl}
}
