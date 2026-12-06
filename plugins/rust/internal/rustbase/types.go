package rustbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
)

// このファイルは types.rs（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ4、Requirement.RUST_REQ5）: model、scalar、union、exception、
// effect を、宣言の順に一つずつ。model、scalar、union は、すぐ後ろに、JSON の読み書きの impl。フィールドのない model は、まだ実装して
// いない（checkUnimplemented が断る）。

// coreTypes は、核の型の Rust の型（Requirement.RUST_REQ4 の表）。
var coreTypes = map[ir.CoreName]string{
	ir.CoreString:   "String",
	ir.CoreBoolean:  "bool",
	ir.CoreInt:      "i64",
	ir.CoreFloat:    "f64",
	ir.CoreDatetime: "hozo_runtime::DateTime",
	ir.CoreDuration: "hozo_runtime::Duration",
	ir.CoreDate:     "hozo_runtime::Date",
	ir.CoreTime:     "hozo_runtime::TimeOfDay",
	ir.CoreUnknown:  "serde_json::Value",
}

// rustType は型 t の、基底のファイルでの Rust の型（Requirement.RUST_REQ4 の表）。N の型は、修飾なし。別の名前空間の型は、完全なパス
// （typePath）。リテラルの型は、型の位置に出ない（先に、checkLiteralTypes が断る）。never は、op の戻り値にだけ出て、opReturn が書く。at は診断の位置。
func (e *emitter) rustType(t ir.Type, at string) string {
	switch x := t.(type) {
	case ir.CoreType:
		return coreTypes[x.Name]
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

// typePath は、宣言 fqn の型の書き方: N の型は、修飾なしの名前（`use super::*;` で引く）。別の名前空間 M の型は、M の型の置き場の出力の
// パスで、完全なパス（`crate::type_::User`。Requirement.RUST_REQ2 の「モジュールとパス」）。
func (e *emitter) typePath(fqn, at string) string {
	m, known := e.declNS[fqn]
	if !known {
		e.errorf(codeInternal, at, "%s が使う型 %s の宣言がない（検査を通った IR には来ないはずの形）", at, fqn)
		return typeNameOf(fqn, "")
	}
	if m == e.view.Viewer {
		return typeNameOf(fqn, m)
	}
	return e.homePath(m, at) + "::" + typeNameOf(fqn, m)
}

// homePath は、別の名前空間 m の、型の置き場の出力のパス（`crate::type_`）: この単位自身が m を出力するならその出力、そうでなければ、
// 基底が同じで、m を出力する最初の単位の出力（main/docs/config.md「型の置き場」）。置き場の source_dir が、この出力のものと違えば
// RUST_REQ20（別のクレートの型は、crate:: で指せない）。
func (e *emitter) homePath(m, at string) string {
	var home *ir.NamespaceConfig
	list := e.view.Namespaces[m]
	for i := range list {
		if int(list[i].Index) == int(e.view.Config.Index) {
			home = &list[i]
			break
		}
	}
	for i := range list {
		if home == nil && list[i].Base == e.view.Config.Base {
			home = &list[i]
		}
	}
	if home == nil {
		e.errorf(codeInternal, at, "%s が使う名前空間 %s の、型の置き場がない（CFG_REQ15 が通したはずのもの）", at, m)
		return "crate"
	}
	sourceDir, raw, ok := sourceDirOf(*home, home.Base)
	if !ok || sourceDir != e.sourceDir {
		e.errorf(codeSourceDir, "", "名前空間 %s が型を使う名前空間 %s の、型の置き場（%d 番目の [[emit]]）のオプション %s（%v）が、この出力（%d 番目の [[emit]]）の %s と違う（別のクレートの型は、crate:: で指せない）",
			e.view.Viewer, m, int(home.Index), optionSourceDir, raw, int(e.view.Config.Index), e.sourceDir)
		return "crate"
	}
	mods, ok := modulesOf(sourceDir, home.Dir)
	if !ok {
		e.errorf(codeSourceDir, "", "名前空間 %s が型を使う名前空間 %s の出力先 %s が、オプション %s のディレクトリ %s の下にない", e.view.Viewer, m, home.Dir, optionSourceDir, sourceDir)
		return "crate"
	}
	return "crate::" + strings.Join(mods, "::")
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
		b.WriteString("    pub " + ident(name) + ": " + types[i] + ",\n")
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
		return rustString(languagevocab.LiteralJSON(lit))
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
	return rustString(b.String())
}

// genTypes は types.rs の本体。出す宣言がなければ ""。
func (e *emitter) genTypes() string {
	var blocks []string
	for _, d := range e.ns.Decls {
		if !e.typeDecl(d) {
			continue
		}
		switch x := d.(type) {
		case ir.Model:
			blocks = append(blocks, e.genModel(&x)...)
		case ir.Scalar:
			blocks = append(blocks, e.genScalar(&x)...)
		case ir.Union:
			blocks = append(blocks, e.genUnion(&x)...)
		case ir.Exception:
			blocks = append(blocks, e.genException(&x)...)
		case ir.Effect:
			name := effectConst(x.Name)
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
				"pub const "+name+": hozo_runtime::Effect = hozo_runtime::Effect("+rustString(x.Name)+");\n")
		}
	}
	return strings.Join(blocks, "\n")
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
		key, field, v := rustString(f.Name), ident(f.Name), "f"+strconv.Itoa(i)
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
	// フィールドのない model は、変数も match も持たない: キーがある間、値を読み飛ばす（決定 RUST_ADR65）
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
		"    const NAME: &'static str = " + rustString(m.Name) + ";\n\n" +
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
	fqn := rustString(u.Name)
	const rt = "hozo_runtime::json::"
	var def, write, reads strings.Builder
	def.WriteString(doc(describe(name, u.Description, "union "+u.Name+"。"), ""))
	def.WriteString("#[derive(Debug, Clone, PartialEq)]\npub enum " + name + " {\n")
	for i := range u.Arms {
		a := &u.Arms[i]
		variant := typeForm(a.Name)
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
				arms.WriteString("            " + rt + "Arm::Tag(" + rustString(readable.Tag) + ", " + literalJSON(a.TagValue) + "),\n")
			default:
				keys := make([]string, len(a.Keys))
				for i, k := range a.Keys {
					keys[i] = rustString(k)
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
		"        " + rustString(x.Name) + "\n" +
		"    }\n}\n"
	return []string{def.String(), impl}
}
