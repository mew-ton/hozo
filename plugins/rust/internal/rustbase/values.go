package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 配線本体の Atom・型揃え・union ラップ・リテラルフィールド・optional パスの式生成（RUST_REQ8）。

type value struct {
	code string
	typ  ir.Type // 仕様の型
	// place は `&` で参照渡し可能な左辺値（値位置では clone する）。
	place bool
	// boxed は型循環で `Option<Box<T>>` となるフィールドか。
	boxed bool
	// coalesce はメソッドレシーバ時に括弧が必要な match 式か。
	coalesce bool
	// detached は先頭変数を評価しない式（リテラル型フィールド参照）か。
	detached bool
	// boxref は `&Box<T>` を束縛した変数か（match 対象や `.as_ref()` で外す）。
	boxref bool
	// through は optional 経由パスで生成した一時値か（match 対象時は先に束縛する）。
	through bool
}

func (v value) receiver() string {
	if v.coalesce {
		return "(" + v.code + ")"
	}
	return v.code
}

func (v value) unboxed() string {
	if v.boxref {
		return "(**" + v.code + ")"
	}
	return v.receiver()
}

func (v value) subject() string {
	if v.boxref {
		return "&**" + v.code
	}
	return "&" + v.code
}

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

// rtype は配線本体内での Rust 型表記を返す（リテラル型は対応核型: RUST_REQ8）。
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

func (w *wiringBody) position(t ir.Type, boxed bool) string {
	if o, optional := stripCase(t).(ir.OptionalType); optional && boxed {
		return "Option<Box<" + w.rtype(o.Of) + ">>"
	}
	return w.rtype(t)
}

func (w *wiringBody) own(v value) string {
	if v.place {
		return "<" + w.position(v.typ, v.boxed) + ">::clone(&" + v.code + ")"
	}
	return v.code
}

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

func (w *wiringBody) value(a ir.Atom, to ir.Type, boxed bool, arm *ir.ArmRef) string {
	if arm != nil {
		return w.inArm(arm, to, boxed, func(armType ir.Type) string { return w.value(a, armType, false, nil) })
	}
	if _, none := a.(ir.NoneAtom); none {
		return "None"
	}
	return w.align(w.atom(a, to), to, boxed)
}

func (w *wiringBody) from(v value, to ir.Type, boxed bool, arm *ir.ArmRef) string {
	if arm != nil {
		return w.inArm(arm, to, boxed, func(armType ir.Type) string { return w.align(v, armType, false) })
	}
	return w.align(v, to, boxed)
}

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
	// 名前やパスが（scalar の `.0` 経由を含め）そのまま引数型に合うなら clone せず参照渡しする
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

func (w *wiringBody) scalar(t ir.Type) *ir.Scalar {
	ref, isRef := stripCase(t).(ir.RefType)
	if !isRef {
		return nil
	}
	sc, _ := ir.As[ir.Scalar](w.e.lookup(ref.Target))
	return sc
}

// inArm は式を union ヴァリアントで包む（循環アームは `Box::new`、リテラルアームは値なし、optional は `Some`）。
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
		// 整数リテラル型から float への変換
		if v.place {
			return w.own(v) + " as f64"
		}
		return v.receiver() + " as f64"
	}
	if sc := w.scalar(from); sc != nil && isAmbient(sc) && sc.Base != nil {
		// ambient 型から基底型への変換は手書き From を使う
		return w.align(value{code: "<" + w.rtype(sc.Base) + ">::from(" + w.own(v) + ")", typ: sc.Base}, to, boxed)
	}
	if sc := w.scalar(from); sc != nil && !isAmbient(sc) {
		return w.align(value{code: v.receiver() + ".0", typ: sc.Base, place: v.place}, to, boxed)
	}
	w.internal("%s: %s を %s にそろえる Rust の形がない", w.where, typeDisplay(v.typ), typeDisplay(to))
	return "()"
}

// atom は Atom の式と型を返す（none は value / argument で先行処理済み）。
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
			// リテラル型フィールド参照は状態値を使わないため状態読み出し不要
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

// path はフィールドパス参照式を組み立てる（detached は先頭変数を読まないリテラル参照に到達したか）。
func (w *wiringBody) path(v value, path []string, float bool) value {
	if len(path) == 0 {
		v.detached = false
		return v
	}
	t := stripCase(v.typ)
	if o, optional := t.(ir.OptionalType); optional {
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

// record はレコードリテラルを model 構造体リテラルへ展開する（未指定は None、リテラル型フィールドは省略）。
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

// detachedPath は optional を通らずリテラル型フィールドに到達し元値を使わないパスか返す（RUST_REQ8）。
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
