package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、配線の本体の値（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ8 の「値」）: Atom を Rust の式にする規則、型をそろえる式、
// union に入れる値、リテラルの型のフィールド、省略可能を通るパス。式は、どの位置に置いても同じ形になる（決定 RUST_ADR24）。

// value は、書いている途中の式一つ。
type value struct {
	code string
	typ  ir.Type // 仕様の型
	// place は、名前かパス（写さずに `&` で渡せる。値を置く位置では、写す）。
	place bool
	// boxed は、型の輪の中の、省略可能なフィールド（Rust の型が Option<Box<T>>）。
	boxed bool
	// coalesce は、`match … { … }` の式（メソッドの受け手にするとき、丸かっこで囲む）。
	coalesce bool
	// detached は、頭の名前を読まない式（リテラルの型のフィールドを読む式は、そのリテラルの式）。
	detached bool
	// boxref は、Box の中の値を束ねた名前（`&Box<T>`。同「絞り込んだ値」）: match の対象と、.as_ref() の受け手では、Box を外して書く。
	boxref bool
	// through は、省略可能を通るパスの式（値を作る式。同「省略可能を通るパス」）: match の対象にするときは、先に、名前に受ける。
	through bool
}

// receiver は、式 v を、メソッドの受け手にする書き方。
func (v value) receiver() string {
	if v.coalesce {
		return "(" + v.code + ")"
	}
	return v.code
}

// unboxed は、式 v を、`.as_ref()` の受け手にする書き方: Box の中の値を束ねた名前は `(**v<n>)`。
func (v value) unboxed() string {
	if v.boxref {
		return "(**" + v.code + ")"
	}
	return v.receiver()
}

// subject は、式 v を、match の対象にする書き方（`&` から）: Box の中の値を束ねた名前は `&**v<n>`。
func (v value) subject() string {
	if v.boxref {
		return "&**" + v.code
	}
	return "&" + v.code
}

// literalType は、リテラル l の、対応する核の型。
func literalType(l ir.Literal) ir.Type {
	switch l.(type) {
	case ir.StringLiteral:
		return ir.CoreType{Name: ir.CoreString}
	case ir.IntLiteral:
		return ir.CoreType{Name: ir.CoreInt}
	case ir.FloatLiteral:
		return ir.CoreType{Name: ir.CoreFloat}
	case ir.BooleanLiteral:
		return ir.CoreType{Name: ir.CoreBoolean}
	}
	return ir.CoreType{Name: ir.CoreDuration}
}

// rtype は、配線の本体の中の、型 t の Rust の型: リテラルの型は、対応する核の型（Requirement.RUST_REQ8 の「リテラルの型のフィールド」）。
// ほかは、型の表のまま（rustType）。
func (w *wiringBody) rtype(t ir.Type) string {
	switch x := t.(type) {
	case ir.LiteralType:
		return w.rtype(literalType(x.Literal))
	case ir.OptionalType:
		return "Option<" + w.rtype(x.Of) + ">"
	case ir.ArrayType:
		return "Vec<" + w.rtype(x.Of) + ">"
	case ir.CaseType:
		return w.rtype(x.Of)
	}
	return w.e.rustType(t, w.o.Name)
}

// position は、型 t の位置の Rust の型。boxed は、その位置が、型の輪の中の、省略可能なフィールド。
func (w *wiringBody) position(t ir.Type, boxed bool) string {
	if o, optional := stripCase(t).(ir.OptionalType); optional && boxed {
		return "Option<Box<" + w.rtype(o.Of) + ">>"
	}
	return w.rtype(t)
}

// own は、式 v を、値を置く位置に書く式（同「写す」）: 名前とパスは `<<型>>::clone(&<式>)`。ほかは、もう、値。
func (w *wiringBody) own(v value) string {
	if v.place {
		return "<" + w.position(v.typ, v.boxed) + ">::clone(&" + v.code + ")"
	}
	return v.code
}

// literal は、リテラル l の式（同「値」の literal）。float は、当てはめる型が float（整数のリテラルを、小数の形で書く）。
func literal(l ir.Literal, float bool) string {
	switch x := l.(type) {
	case ir.StringLiteral:
		return "String::from(" + rustlang.RustString(x.Value) + ")"
	case ir.IntLiteral:
		if float {
			return strconv.FormatInt(x.Value, 10) + ".0_f64"
		}
		return strconv.FormatInt(x.Value, 10) + "_i64"
	case ir.FloatLiteral:
		s := strconv.FormatFloat(x.Value, 'g', -1, 64)
		if !strings.ContainsAny(s, ".e") {
			s += ".0"
		}
		return s + "_f64"
	case ir.BooleanLiteral:
		return strconv.FormatBool(x.Value)
	case ir.DurationLiteral:
		return "hozo_runtime::Duration(" + strconv.FormatInt(x.Value, 10) + "_i64)"
	}
	return "()"
}

// innermost は、型 t から、case と optional を外した型。
func innermost(t ir.Type) ir.Type {
	for {
		t = stripCase(t)
		o, optional := t.(ir.OptionalType)
		if !optional {
			return t
		}
		t = o.Of
	}
}

// isInt は、型 t が、int か、整数のリテラルの型か。
func isInt(t ir.Type) bool {
	switch x := t.(type) {
	case ir.CoreType:
		return x.Name == ir.CoreInt
	case ir.LiteralType:
		_, isInt := x.Literal.(ir.IntLiteral)
		return isInt
	}
	return false
}

func isFloat(t ir.Type) bool {
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreFloat
}

// value は、値 a を、型 to の位置に置く式（その位置の Rust の型の、値）。boxed は、その位置が、型の輪の中の、省略可能なフィールド。
// arm は、その位置が、union に入れる位置なら、そのアーム（同「union に入れる」）。
func (w *wiringBody) value(a ir.Atom, to ir.Type, boxed bool, arm *ir.ArmRef) string {
	if arm != nil {
		return w.inArm(arm, to, boxed, func(armType ir.Type) string { return w.value(a, armType, false, nil) })
	}
	if _, none := a.(ir.NoneAtom); none {
		return "None"
	}
	return w.align(w.atom(a, to), to, boxed)
}

// from は、式 v を、型 to の位置に置く式。boxed と arm は、value と同じ。
func (w *wiringBody) from(v value, to ir.Type, boxed bool, arm *ir.ArmRef) string {
	if arm != nil {
		return w.inArm(arm, to, boxed, func(armType ir.Type) string { return w.align(v, armType, false) })
	}
	return w.align(v, to, boxed)
}

// argument は、値 a を、型 to の引数に渡す式（`&` から。同「写す」: `&` のすぐ後ろが、名前かパスなら、写さない）。
func (w *wiringBody) argument(a ir.Atom, to ir.Type, arm *ir.ArmRef) string {
	if arm != nil {
		return "&" + w.value(a, to, false, arm)
	}
	if _, none := a.(ir.NoneAtom); none {
		return "&None"
	}
	v := w.atom(a, to)
	if alignsToUnknown(v.typ, to) {
		w.noForm(v.typ, to)
		return "&()"
	}
	// 名前かパスが、そのまま（scalar は、.0 を付けて）、引数の型になるなら、写さない
	for cur := v; cur.place; {
		if w.position(cur.typ, cur.boxed) == w.rtype(to) {
			return "&" + cur.code
		}
		sc := w.scalar(cur.typ)
		if sc == nil || isAmbient(sc) {
			break
		}
		cur = value{code: cur.code + ".0", typ: sc.Base, place: true}
	}
	return "&" + w.align(v, to, false)
}

// scalar は、型 t が scalar なら、その宣言。
func (w *wiringBody) scalar(t ir.Type) *ir.Scalar {
	ref, isRef := stripCase(t).(ir.RefType)
	if !isRef {
		return nil
	}
	sc, _ := ir.As[ir.Scalar](w.e.lookup(ref.Target))
	return sc
}

// inArm は、アーム arm の型の式（inner が、アームの型を当てはめる型にして書く）を、ヴァリアントで包んだ式（同「union に入れる」）:
// `<Union>::<アーム>(<式>)`。型の輪の中のアームは Box::new で包み、リテラルの型のアームは、式を書かない。位置の型 to が、省略可能なら、
// さらに Some で包む。
func (w *wiringBody) inArm(arm *ir.ArmRef, to ir.Type, boxed bool, inner func(armType ir.Type) string) string {
	u, isUnion := ir.As[ir.Union](w.e.lookup(arm.Union))
	if !isUnion {
		w.internal("%s の union %s の宣言がない", w.where, arm.Union)
		return "()"
	}
	var a *ir.UnionArm
	for i := range u.Arms {
		if u.Arms[i].Name == arm.Arm {
			a = &u.Arms[i]
		}
	}
	if a == nil {
		w.internal("%s の union %s に、アーム %s がない", w.where, arm.Union, arm.Arm)
		return "()"
	}
	code := w.e.typePath(u.Name, w.o.Name) + "::" + rustlang.TypeForm(a.Name)
	if !isLiteralType(a.Type) {
		x := inner(a.Type)
		if w.e.reaches(a.Type, u.Name, map[string]bool{}) {
			x = "Box::new(" + x + ")"
		}
		code += "(" + x + ")"
	}
	if _, optional := stripCase(to).(ir.OptionalType); optional {
		if boxed {
			code = "Box::new(" + code + ")"
		}
		code = "Some(" + code + ")"
	}
	return code
}

// align は、式 v を、型 to の位置の値にする式（同「型をそろえる」の表）。Rust の型が同じなら、写すだけ。
func (w *wiringBody) align(v value, to ir.Type, boxed bool) string {
	if alignsToUnknown(v.typ, to) {
		w.noForm(v.typ, to)
		return "()"
	}
	if v.typ == nil {
		w.internal("%s の値の型が、決まらない", w.where)
		return "()"
	}
	if w.position(v.typ, v.boxed) == w.position(to, boxed) {
		return w.own(v)
	}
	from, target := stripCase(v.typ), stripCase(to)
	if t, optional := target.(ir.OptionalType); optional {
		if f, fromOptional := from.(ir.OptionalType); fromOptional {
			// 省略可能どうしで、中身をそろえるか、片方だけが、型の輪の中の位置
			name, _ := w.temp()
			inner := w.align(value{code: name, typ: f.Of, place: true}, t.Of, false)
			if boxed {
				inner = "Box::new(" + inner + ")"
			}
			return v.unboxed() + ".as_ref().map(|" + name + "| " + inner + ")"
		}
		inner := w.align(v, t.Of, false)
		if boxed {
			inner = "Box::new(" + inner + ")"
		}
		return "Some(" + inner + ")"
	}
	if t, isArray := target.(ir.ArrayType); isArray {
		if f, fromArray := from.(ir.ArrayType); fromArray {
			name, _ := w.temp()
			inner := w.align(value{code: name, typ: f.Of, place: true}, t.Of, false)
			return v.receiver() + ".iter().map(|" + name + "| " + inner + ").collect::<" + w.rtype(to) + ">()"
		}
	}
	if isFloat(target) && isInt(from) {
		// 整数のリテラルの型の値を、float に（規則 10。リテラルの型のフィールドを読む式は、path が、小数の形のリテラルで書く）
		if v.place {
			return w.own(v) + " as f64"
		}
		return v.receiver() + " as f64"
	}
	if sc := w.scalar(from); sc != nil && isAmbient(sc) && sc.Base != nil {
		// ambient の型を、その元の型に（規則 11）: 写した値を、人が書いた From で包む
		return w.align(value{code: "<" + w.rtype(sc.Base) + ">::from(" + w.own(v) + ")", typ: sc.Base}, to, boxed)
	}
	if sc := w.scalar(from); sc != nil && !isAmbient(sc) {
		// scalar を、その元の型に（規則 11）
		return w.align(value{code: v.receiver() + ".0", typ: sc.Base, place: v.place}, to, boxed)
	}
	w.internal("%s: %s を %s にそろえる Rust の形がない", w.where, typeDisplay(v.typ), typeDisplay(to))
	return "()"
}

// atom は、値 a の式と、その型（同「値」の表）。hint は、当てはめる型（リテラル、レコード、並びが、読む）。none は、ここに来ない
// （value と argument が、先に書く）。
func (w *wiringBody) atom(a ir.Atom, hint ir.Type) value {
	switch x := a.(type) {
	case ir.NameAtom:
		if v, narrowed := w.narrowed(x.Path[0], "", x.Path[1:], hint); narrowed {
			return v
		}
		l := w.lookupLocal(x.Path[0])
		if l == nil {
			return value{code: "()"}
		}
		v := w.path(value{code: l.rust, typ: l.typ, place: true, detached: true}, x.Path[1:], isFloat(innermost(hint)))
		if !v.detached || len(x.Path) == 1 {
			w.use(l.id)
		}
		v.detached = false
		return v
	case ir.StateAtom:
		if v, narrowed := w.narrowed("", x.State, x.Path, hint); narrowed {
			return v
		}
		name, read := w.states[x.State]
		st, isState := ir.As[ir.State](w.e.lookup(x.State))
		if isState && !read && w.e.detachedPath(st.Type, x.Path) {
			// リテラルの型のフィールドだけを読む式は、状態の値を使わない（その状態は、読んでいない）
			v := w.path(value{typ: st.Type}, x.Path, isFloat(innermost(hint)))
			v.detached = false
			return v
		}
		if !read || !isState {
			w.internal("%s の状態 %s を、文の前で読んでいない", w.where, x.State)
			return value{code: "()"}
		}
		v := w.path(value{code: name, typ: st.Type, place: true}, x.Path, isFloat(innermost(hint)))
		v.detached = false
		return v
	case ir.LiteralAtom:
		float := isFloat(innermost(hint))
		if _, isInt := x.Literal.(ir.IntLiteral); isInt && float {
			return value{code: literal(x.Literal, true), typ: ir.CoreType{Name: ir.CoreFloat}}
		}
		return value{code: literal(x.Literal, false), typ: literalType(x.Literal)}
	case ir.NoneAtom:
		return value{code: "None", typ: hint}
	case ir.RecordAtom:
		return w.record(x, hint)
	case ir.ListAtom:
		of := x.Type
		if hinted, isArray := innermost(hint).(ir.ArrayType); isArray {
			of = hinted
		}
		array, isArray := stripCase(of).(ir.ArrayType)
		if !isArray {
			w.internal("%s の並びのリテラルの型 %s が、並びでない", w.where, displayOrVoid(of))
			return value{code: "()"}
		}
		if len(x.Items) == 0 {
			return value{code: "Vec::new()", typ: array}
		}
		items := make([]string, len(x.Items))
		for i, it := range x.Items {
			items[i] = w.value(it.Value, array.Of, false, it.Arm)
		}
		return value{code: "vec![" + strings.Join(items, ", ") + "]", typ: array}
	case ir.CaughtAtom:
		return w.caughtValue(x, hint)
	case ir.CoalesceAtom:
		left := w.atom(x.Value, nil)
		of, optional := stripCase(left.typ).(ir.OptionalType)
		if !optional {
			w.internal("%s の ?? の左の型 %s が、省略可能でない", w.where, displayOrVoid(left.typ))
			return value{code: "()"}
		}
		name, _ := w.temp()
		some := value{code: name, typ: of.Of, place: true}
		var hit string
		if t, typeOptional := stripCase(x.Type).(ir.OptionalType); typeOptional {
			hit = "Some(" + w.align(some, t.Of, false) + ")"
		} else {
			hit = w.align(some, x.Type, false)
		}
		fallback := w.value(x.Fallback, x.Type, false, x.Arm)
		return value{code: "match " + left.subject() + " { Some(" + name + ") => " + hit + ", None => " + fallback + " }", typ: x.Type, coalesce: true}
	}
	w.internal("%s の値 %T", w.where, a)
	return value{code: "()"}
}

// path は、式 v から、フィールドのパス path を辿った式（同「値」の name のパス、「リテラルの型のフィールド」、「省略可能を通るパス」）。
// v.detached は、ここまでの式が、頭の名前を読んでいないこと（呼ぶ側が、真で渡す）: 戻り値の detached は、辿った先が、頭の名前を
// 読まない式（リテラルの型のフィールド）になったこと。float は、当てはめる型が float（整数のリテラルの型のフィールドを、小数の形で書く）。
func (w *wiringBody) path(v value, path []string, float bool) value {
	if len(path) == 0 {
		v.detached = false
		return v
	}
	t := stripCase(v.typ)
	if o, optional := t.(ir.OptionalType); optional {
		// 省略可能な model を通る: クロージャの中で、残りのパスを辿る
		name, release := w.temp()
		inner := w.path(value{code: name, typ: o.Of, place: true, detached: true}, path, float)
		method := "map"
		typ := ir.Type(ir.OptionalType{Of: inner.typ})
		if _, already := stripCase(inner.typ).(ir.OptionalType); already {
			method, typ = "and_then", inner.typ
		}
		if inner.detached {
			release()
			name = "_"
		}
		return value{code: v.unboxed() + ".as_ref()." + method + "(|" + name + "| " + w.own(inner) + ")", typ: typ, boxed: inner.boxed, through: true}
	}
	ref, isRef := t.(ir.RefType)
	m, isModel := ir.As[ir.Model](w.e.lookup(ref.Target))
	if !isRef || !isModel {
		w.internal("%s のパスの途中の型 %s が、model でない（フィールド %s）", w.where, displayOrVoid(v.typ), path[0])
		return value{code: "()"}
	}
	for i := range m.Fields {
		f := &m.Fields[i]
		if f.Name != path[0] {
			continue
		}
		if lt, isLiteral := stripCase(f.Type).(ir.LiteralType); isLiteral {
			// リテラルの型のフィールドを読む式は、そのリテラルの式
			if _, isInt := lt.Literal.(ir.IntLiteral); isInt && float {
				return value{code: literal(lt.Literal, true), typ: ir.CoreType{Name: ir.CoreFloat}, detached: true}
			}
			return value{code: literal(lt.Literal, false), typ: literalType(lt.Literal), detached: true}
		}
		boxed := strings.HasPrefix(w.e.fieldType(m, f), "Option<Box<")
		return w.path(value{code: v.code + "." + rustlang.Ident(f.Name), typ: f.Type, place: true, boxed: boxed}, path[1:], float)
	}
	w.internal("%s のパスのフィールド %s が、model %s にない", w.where, path[0], m.Name)
	return value{code: "()"}
}

// record は、レコードのリテラル r の式（同「値」の record）: 当てはめる model の構造体のリテラル。並びは model のフィールドの順で、
// フィールドごとに、行を分ける。書かれていないフィールドは None。リテラルの型のフィールドは、書かない。
func (w *wiringBody) record(r ir.RecordAtom, hint ir.Type) value {
	t := innermost(hint)
	if isUnknown(t) {
		w.e.errorf(codeNoForm, w.o.Name, "op %s の配線の本体が、型を unknown にそろえる式を持つ（%s: レコードのリテラルを %s に）。トランスパイラ rust は、まだ、その Rust の形を持たない", w.o.Name, w.where, displayOrVoid(hint))
		return value{code: "()"}
	}
	ref, isRef := t.(ir.RefType)
	m, isModel := ir.As[ir.Model](w.e.lookup(ref.Target))
	if !isRef || !isModel {
		w.internal("%s のレコードのリテラルを当てはめる型 %s が、model でない", w.where, displayOrVoid(hint))
		return value{code: "()"}
	}
	name := w.e.typePath(m.Name, w.o.Name)
	if m.Index != nil {
		return value{code: name + "(std::collections::BTreeMap::new())", typ: ref}
	}
	var b strings.Builder
	b.WriteString(name + " {\n")
	for i := range m.Fields {
		f := &m.Fields[i]
		if isLiteralType(f.Type) {
			continue
		}
		code := "None"
		for _, written := range r.Fields {
			if written.Name == f.Name {
				boxed := strings.HasPrefix(w.e.fieldType(m, f), "Option<Box<")
				code = w.value(written.Value, f.Type, boxed, written.Arm)
			}
		}
		b.WriteString("    " + rustlang.Ident(f.Name) + ": " + strings.ReplaceAll(code, "\n", "\n    ") + ",\n")
	}
	b.WriteString("}")
	return value{code: b.String(), typ: ref}
}

// detachedPath は、型 t の値から、フィールドのパス path を辿る式が、その値を使わない式（省略可能を通らずに、リテラルの型の
// フィールドに着くパス。Requirement.RUST_REQ8 の「リテラルの型のフィールド」）か。
func (e *emitter) detachedPath(t ir.Type, path []string) bool {
	for _, name := range path {
		ref, isRef := stripCase(t).(ir.RefType)
		m, isModel := ir.As[ir.Model](e.lookup(ref.Target))
		if !isRef || !isModel {
			return false
		}
		found := false
		for _, f := range m.Fields {
			if f.Name == name {
				if isLiteralType(stripCase(f.Type)) {
					return true
				}
				t, found = f.Type, true
			}
		}
		if !found {
			return false
		}
	}
	return false
}
