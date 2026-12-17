package gobase

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
)

// このファイルは types.go（plugins/go/spec/go.hozo の Requirement.GO_REQ4）: model、scalar、union、exception、effect を、宣言の順に一つずつ。
// 定義のパッケージのもの（genTypes）と、分けた出力の入口の再公開（genEntryTypes）。

// typeDecl は、types.go に出す宣言か: N の model（見る側のために合成したものを除く）、scalar、union（arms）、exception、effect。
func (e *emitter) typeDecl(d ir.Decl) bool {
	switch x := d.(type) {
	case ir.Model:
		// View が見る側のために合成した model（synthesizedFrom が op の FQN）は出さない（plugins/go/spec/go.hozo の Requirement.GO_REQ1）
		return x.SynthesizedFrom == nil || e.op(ir.Val(x.SynthesizedFrom)) == nil
	case ir.Union:
		return x.Variant == ir.UnionArms
	case ir.Scalar, ir.Exception:
		return true
	case ir.Effect:
		return !x.Implicit // implicit effect fn は、何も出さない（plugins/go/spec/go.hozo の Requirement.GO_REQ1）
	}
	return false
}

// modelComment は model のコメント: 「<型名> は<説明>」と、継承した model なら、継承の一行（plugins/go/spec/go.hozo の Requirement.GO_REQ14）。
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
	return comment(text)
}

func (e *emitter) scalarComment(s *ir.Scalar) string {
	return comment(describe(e.typeName(s.Name), s.Description, "scalar "+s.Name+"。"))
}

func (e *emitter) unionComment(u *ir.Union) string {
	return comment(describe(e.typeName(u.Name), u.Description, "union "+u.Name+"。"))
}

// exceptionComment は「<型名>: <説明>」。説明がなければ「<型名> は exception <FQN>。」。
func (e *emitter) exceptionComment(x *ir.Exception) string {
	if b := body(x.Description); b != "" {
		return comment(e.typeName(x.Name) + ": " + b)
	}
	return comment(e.typeName(x.Name) + " は exception " + x.Name + "。")
}

// effectComment は「<定数名> は<説明>」。宛先が分類の遷移なら、末尾に `effects <宛先の FQN> as <前> -> <後>` の一行を足す。
// 行の遷移を持つ効果（Effect.row）なら、末尾に `[<絞り込んだ引数の表示>、]effects <状態の FQN>.<操作> <行の遷移の表示>` の一行を足す。
func (e *emitter) effectComment(x *ir.Effect) string {
	text := describe(golang.EffectConst(x.Name), x.Description, "effect "+x.Name+"。")
	if _, ok := x.Target.(ir.TransitionTarget); ok || x.Row != nil {
		narrowed := ""
		if n := golang.NarrowedParamsDisplay(x); n != "" && x.Row != nil {
			narrowed = n + "、"
		}
		text += "\n" + narrowed + "effects " + effectTarget(x)
	}
	return comment(text)
}

// arm は union のアーム一つの、Go での型。
type armType struct {
	name    string  // アーム名
	typ     ir.Type // アームの型
	goName  string  // 修飾なしの Go の型の名前（N の model の構造体か、包む型）
	wrapped bool    // 包む型（`type <Union><アーム名> struct{ Value <型> }`）か
	// literal は、アームの型が、リテラルの型そのものなら、そのリテラル（包む型は、値を持たない: `type <Union><アーム名> struct{}`）。
	// そうでなければ nil。
	literal ir.Literal
}

// armTypes は union u のアームの Go の型（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「union」）: アームの型が、u を宣言した名前空間の model への ref なら、
// その構造体。それ以外（別の名前空間の model、scalar、核の型、optional、array、union）は、包む型 `<Union><アーム名>`。
// リテラルの型のアームは、値を持たない、包む型（armType.literal）。
func (e *emitter) armTypes(u *ir.Union) []armType {
	ns := e.declNS[u.Name]
	var out []armType
	for _, a := range u.Arms {
		at := armType{name: a.Name, typ: a.Type}
		if r, ok := a.Type.(ir.RefType); ok {
			if m, isModel := ir.As[ir.Model](e.lookup(r.Target)); isModel && e.declNS[m.Name] == ns {
				at.goName = e.typeName(m.Name)
				out = append(out, at)
				continue
			}
		}
		at.goName, at.wrapped = e.typeName(u.Name)+golang.Capitalize(a.Name), true
		if lt, ok := a.Type.(ir.LiteralType); ok {
			at.literal = lt.Literal
		}
		out = append(out, at)
	}
	return out
}

// genTypes は定義のパッケージの types.go。中身がなければ nil。
func (e *emitter) genTypes() *fileGen {
	f := e.newTypesFile(fileTypes)
	any := false
	for _, d := range e.ns.Decls {
		if !e.typeDecl(d) {
			continue
		}
		any = true
		switch x := d.(type) {
		case ir.Model:
			e.genModel(f, &x)
		case ir.Scalar:
			f.print(e.scalarComment(&x))
			base := "any" // 元のない ambient の型（plugins/go/spec/go.hozo の Requirement.GO_REQ4）
			if x.Base != nil {
				base = f.goType(x.Base)
			}
			f.printf("type %s %s\n\n", e.typeName(x.Name), base)
		case ir.Union:
			e.genUnion(f, &x)
		case ir.Exception:
			name := e.typeName(x.Name)
			f.print(e.exceptionComment(&x))
			if x.Shape != nil && x.Body != nil {
				e.genShapedException(f, &x)
				break
			}
			// 引数ごとにフィールド一つ（Exception.params の順）。名前とタグは model のフィールドと同じ。引数のない例外は struct{}
			if len(x.Params) == 0 {
				f.printf("type %s struct{}\n\n", name)
			} else {
				f.printf("type %s struct {\n", name)
				for _, p := range x.Params {
					f.printf("\t%s\n", f.structField(p.Name, p.Type))
				}
				f.print("}\n\n")
			}
			f.printf("func (%s) Error() string { return %s }\n", name, strconv.Quote(x.Name))
			f.printf("func (%s) HozoException() string { return %s }\n\n", name, strconv.Quote(x.Name))
			f.printf("var _ %s.Exception = %s{}\n\n", f.im.Add(runtimePath, "runtime"), name)
		case ir.Effect:
			f.print(e.effectComment(&x))
			f.printf("const %s %s.Effect = %s\n\n", golang.EffectConst(x.Name), f.im.Add(runtimePath, "runtime"), strconv.Quote(x.Name))
		}
	}
	if !any {
		return nil
	}
	e.genJSONTables(f)
	return f
}

// genShapedException は、形と本体を持つ例外（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」。決定 GO_ADR20）: 形の model の
// Go の型を元にした、定義した型と、二つのメソッドと、本体を訳した作る関数 New<例外>（外側）と new<例外>（内側。戻り値の型が形の op の、
// 配線の訳）。コメントは、呼ぶ側が書いている。
func (e *emitter) genShapedException(f *fileGen, x *ir.Exception) {
	name := e.typeName(x.Name)
	shape := ir.Ref(*x.Shape)
	shapeGo := f.goType(shape)
	f.printf("type %s %s\n\n", name, shapeGo)
	f.printf("func (%s) Error() string { return %s }\n", name, strconv.Quote(x.Name))
	f.printf("func (%s) HozoException() string { return %s }\n\n", name, strconv.Quote(x.Name))
	f.printf("var _ %s.Exception = %s{}\n\n", f.im.Add(runtimePath, "runtime"), name)
	var params, args []string
	for _, p := range x.Params {
		local := golang.LocalName(p.Name, e.reserved)
		params = append(params, local+" "+f.goType(p.Type))
		args = append(args, local)
	}
	inner := "new" + name
	f.print(comment("New" + name + " は、例外 " + x.Name + " を作る。"))
	f.printf("func New%s(%s) %s {\n\tv, _ := %s(%s)\n\treturn %s(v)\n}\n\n", name, strings.Join(params, ", "), name, inner, strings.Join(args, ", "), name)
	o := &ir.Op{Name: x.Name, Params: x.Params, Returns: shape, Body: x.Body, Span: x.Span}
	b := newBodyOf(e, f, golang.OpShape{FQN: x.Name, Method: inner}, o)
	b.block(o.Body.Statements)
	f.printf("func %s(%s) (%s, error) {\n%s}\n\n", inner, strings.Join(params, ", "), shapeGo, b.buf.String())
}

// genJSONTables は、types.go の末尾の init（plugins/go/spec/go.hozo の Requirement.GO_REQ5）: N が宣言した union（arms）、リテラルの型の
// フィールドを持つ model、元が日時の核の型の scalar を、パッケージ runtime に登録する。一つもなければ、何も出さない。
func (e *emitter) genJSONTables(f *fileGen) {
	var b strings.Builder
	rt := func() string { return f.im.Add(runtimePath, "runtime") }
	typeFor := func(goName string) string { return f.im.Add("reflect", "reflect") + ".TypeFor[" + goName + "]()" }
	for _, d := range e.ns.Decls {
		u, ok := ir.As[ir.Union](d)
		if !ok || !e.typeDecl(d) || u.Variant != ir.UnionArms {
			continue
		}
		readable, _ := languagevocab.Analyze(e.p, u)
		fmt.Fprintf(&b, "\t%s.RegisterJSONUnion(%s, []%s.JSONArm{\n", rt(), typeFor(e.typeName(u.Name)), rt())
		for i, a := range e.armTypes(u) {
			parts := []string{"Type: " + typeFor(a.goName)}
			switch {
			case a.literal != nil:
				parts = append(parts, "Value: "+rawString(languagevocab.LiteralJSON(a.literal)))
			case readable != nil && readable.Tag != "":
				parts = append(parts, "Tag: "+strconv.Quote(readable.Tag), "Value: "+rawString(languagevocab.LiteralJSON(readable.Arms[i].TagValue)))
			case readable != nil:
				keys := make([]string, len(readable.Arms[i].Keys))
				for k, key := range readable.Arms[i].Keys {
					keys[k] = strconv.Quote(key)
				}
				parts = append(parts, "Keys: []string{"+strings.Join(keys, ", ")+"}")
			}
			if a.wrapped && a.literal == nil {
				parts = append(parts, "Wrap: true")
			}
			fmt.Fprintf(&b, "\t\t{%s},\n", strings.Join(parts, ", "))
		}
		b.WriteString("\t})\n")
	}
	for _, d := range e.ns.Decls {
		m, ok := ir.As[ir.Model](d)
		if !ok || !e.typeDecl(d) || m.Index != nil {
			continue
		}
		var consts []string
		at := 0
		for _, fd := range m.Fields {
			if lt, isLiteral := fd.Type.(ir.LiteralType); isLiteral {
				consts = append(consts, fmt.Sprintf("\t\t{At: %d, Key: %s, Value: %s},\n", at, strconv.Quote(fd.Name), rawString(languagevocab.LiteralJSON(lt.Literal))))
				continue
			}
			at++
		}
		if len(consts) > 0 {
			fmt.Fprintf(&b, "\t%s.RegisterJSONConsts(%s, []%s.JSONConst{\n%s\t})\n", rt(), typeFor(e.typeName(m.Name)), rt(), strings.Join(consts, ""))
		}
	}
	for _, d := range e.ns.Decls {
		sc, ok := ir.As[ir.Scalar](d)
		if !ok || !e.typeDecl(d) {
			continue
		}
		if core, isTime := e.timeCore(sc); isTime {
			fmt.Fprintf(&b, "\t%s.RegisterJSONScalar(%s, %s)\n", rt(), typeFor(e.typeName(sc.Name)), typeFor(f.goType(ir.CoreType{Name: core})))
		}
	}
	if b.Len() == 0 {
		return
	}
	f.print("// 値の JSON の読み書き（runtime.MarshalJSON、runtime.UnmarshalJSON）のための表を、登録する。\n")
	f.print("func init() {\n" + b.String() + "}\n\n")
}

// rawString は、s を、Go の文字列のリテラルにする: バッククォートを含まなければ、バッククォートの文字列（JSON の値を、そのまま読める）。
func rawString(s string) string {
	if strings.Contains(s, "`") {
		return strconv.Quote(s)
	}
	return "`" + s + "`"
}

// timeCore は、scalar s の元の核の型（scalar の並びを辿った先）が、日時の核の型（datetime、date、time）なら、それ。
func (e *emitter) timeCore(s *ir.Scalar) (ir.CoreName, bool) {
	seen := map[string]bool{}
	for base := s.Base; ; {
		switch x := base.(type) {
		case ir.CoreType:
			switch x.Name {
			case ir.CoreDatetime, ir.CoreDate, ir.CoreTime:
				return x.Name, true
			}
			return nil, false
		case ir.RefType:
			next, ok := ir.As[ir.Scalar](e.lookup(x.Target))
			if !ok || seen[x.Target] {
				return nil, false
			}
			seen[x.Target] = true
			base = next.Base
		default:
			return nil, false
		}
	}
}

// genModel は model 一つ: 構造体だけ（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「model」: 値を作る関数は出さない。フィールドの既定値は、言語にない）。
// インデックスの model は、名前付きのマップの型。リテラルの型のフィールドは、項目を持たず、コメントの行になる（同「model」）。
func (e *emitter) genModel(f *fileGen, m *ir.Model) {
	name := e.typeName(m.Name)
	f.print(e.modelComment(m))
	if m.Index != nil {
		f.printf("type %s map[%s]%s\n\n", name, f.goType(m.Index.Key), f.goType(m.Index.Value))
		return
	}
	stored := 0
	for _, fd := range m.Fields {
		if !isLiteralType(fd.Type) {
			stored++
		}
	}
	if stored == 0 {
		// フィールドが、リテラルの型のものだけなら、型の前の行に、同じコメント
		for _, fd := range m.Fields {
			f.print(comment(body(fd.Description)))
			f.print(literalFieldComment(fd))
		}
		f.printf("type %s struct{}\n\n", name)
		return
	}
	f.printf("type %s struct {\n", name)
	for _, fd := range m.Fields {
		f.print(indent(comment(body(fd.Description))))
		if isLiteralType(fd.Type) {
			f.print(indent(literalFieldComment(fd)))
			continue
		}
		f.printf("\t%s\n", f.structField(fd.Name, fd.Type))
	}
	f.print("}\n\n")
}

// isLiteralType は、型 t が、リテラルの型そのものか（optional や array の中のものは、数えない）。
func isLiteralType(t ir.Type) bool {
	_, ok := t.(ir.LiteralType)
	return ok
}

// literalFieldComment は、リテラルの型のフィールド fd の、項目の代わりの、コメントの行（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「model」）。
func literalFieldComment(fd ir.Field) string {
	return comment(fd.Name + " は、いつも " + golang.TypeDisplay(fd.Type) + "（Go の項目は、ない）")
}

// structField は、構造体のフィールド一つ（model のフィールドと、例外の引数。plugins/go/spec/go.hozo の Requirement.GO_REQ3）: 名前は先頭を大文字に、
// タグは `json:"<元の名前>"`。型が省略可能なら `,omitempty`。
func (f *fileGen) structField(name string, t ir.Type) string {
	tag := name
	if _, optional := t.(ir.OptionalType); optional {
		tag += ",omitempty"
	}
	return golang.FieldName(name) + " " + f.goType(t) + " `json:" + strconv.Quote(tag) + "`"
}

// genUnion は union（arms）一つ: インターフェース、マーカーメソッド（アームの順）、包む型（アームの順）。
func (e *emitter) genUnion(f *fileGen, u *ir.Union) {
	name := e.typeName(u.Name)
	marker := "is" + name
	f.print(e.unionComment(u))
	f.printf("type %s interface{ %s() }\n\n", name, marker)
	arms := e.armTypes(u)
	for _, a := range arms {
		f.printf("func (%s) %s() {}\n", a.goName, marker)
	}
	if len(arms) > 0 {
		f.print("\n")
	}
	for _, a := range arms {
		if a.wrapped {
			f.print(wrapperComment(a.goName, u.Name, a.name, a.typ))
			if a.literal != nil {
				// リテラルの型のアーム: 値は、型で決まっているので、持たせない
				f.printf("type %s struct{}\n\n", a.goName)
				continue
			}
			f.printf("type %s struct{ Value %s }\n\n", a.goName, f.goType(a.typ))
		}
	}
}

func wrapperComment(goName, union, arm string, t ir.Type) string {
	return comment(goName + " は union " + union + " のアーム " + arm + "（" + golang.TypeDisplay(t) + "）を包む型。")
}

// genEntryTypes は、分けた出力の入口の types.go: 内側の型の別名と、effect の定数（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「内側のフォルダと入口」の
// 再公開の表）。コメントは定義と同じ。再公開するものがなければ nil。
// toDef なら、定義のパッケージの types.go: 型のパッケージの再公開（同「型のパッケージ」。型のパッケージを分ける出力だけ）。
func (e *emitter) genReexportTypes(toDef bool) *fileGen {
	f := e.newFile(fileTypes, toDef)
	var inner string
	if toDef {
		inner = f.im.Add(e.layout.TypesPath, e.layout.TypesName)
	} else {
		inner = f.im.Add(e.layout.DefPath, e.layout.DefName)
	}
	any := false
	alias := func(c, name string) {
		f.print(c)
		f.printf("type %s = %s.%s\n\n", name, inner, name)
	}
	for _, d := range e.ns.Decls {
		if !e.typeDecl(d) {
			continue
		}
		any = true
		switch x := d.(type) {
		case ir.Model:
			alias(e.modelComment(&x), e.typeName(x.Name))
		case ir.Scalar:
			alias(e.scalarComment(&x), e.typeName(x.Name))
		case ir.Union:
			alias(e.unionComment(&x), e.typeName(x.Name))
			for _, a := range e.armTypes(&x) {
				if a.wrapped {
					alias(wrapperComment(a.goName, x.Name, a.name, a.typ), a.goName)
				}
			}
		case ir.Exception:
			alias(e.exceptionComment(&x), e.typeName(x.Name))
			if x.Shape != nil && x.Body != nil {
				ctor := "New" + e.typeName(x.Name)
				f.print(comment(ctor + " は、例外 " + x.Name + " を作る。"))
				f.printf("var %s = %s.%s\n\n", ctor, inner, ctor)
			}
		case ir.Effect:
			f.print(e.effectComment(&x))
			f.printf("const %s = %s.%s\n\n", golang.EffectConst(x.Name), inner, golang.EffectConst(x.Name))
		}
	}
	if !any {
		return nil
	}
	return f
}
