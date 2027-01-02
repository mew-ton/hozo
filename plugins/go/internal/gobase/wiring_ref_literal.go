package gobase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// refLiteral は ref に加え、リテラル型フィールドまたはリテラルアーム絞り込み時にリテラル値を返す。
func (b *bodyGen) refLiteral(name, state string, path []string, emit bool) (string, ir.Type, ir.Literal) {
	var expr string
	var typ ir.Type
	var lit ir.Literal
	rest := path
	if ov := b.narrowedFor(name, state, path); ov != nil {
		if emit && ov.used != nil {
			*ov.used = true
		}
		rest = path[len(ov.path):]
		typ = ov.typ
		value, base, vlit := ov.value, ov.base, ov.lit
		if ov.late != nil && emit {
			subject := ov.subject
			if subject == "" {
				subject, _ = b.stateVar(state)
			}
			value, base, vlit = ov.late(subject)
		}
		expr = base
		if len(rest) == 0 {
			expr, lit = value, vlit
		}
	} else if state != "" {
		v, _ := b.stateVar(state)
		expr = v
		if st, ok := ir.As[ir.State](b.e.lookup(state)); ok {
			typ = st.Type
		}
	} else {
		l, ok := b.lookupVar(name)
		if !ok {
			l = local{expr: golang.LocalName(name, b.e.reserved)}
		}
		expr, typ = l.expr, l.typ
	}
	for i, seg := range rest {
		if inner, ok := b.e.optionalModel(typ); ok {
			expr, typ = b.optionalPath(expr, inner, rest[i:], emit)
			return expr, typ, nil
		}
		m := b.e.modelOf(typ)
		if m == nil {
			return expr, nil, nil
		}
		fd := fieldOf(m, seg)
		if fd == nil {
			return expr, nil, nil
		}
		typ = fd.Type
		if lt, ok := fd.Type.(ir.LiteralType); ok {
			// リテラル型フィールドは構造体に存在しないためリテラル値を直接出す
			expr, lit = b.f.literal(lt.Literal, nil), lt.Literal
			continue
		}
		expr += "." + golang.FieldName(seg)
	}
	return expr, typ, lit
}

// optionalPath は optional model を経由するフィールド参照を nil チェック付き一時変数に展開する。
func (b *bodyGen) optionalPath(x string, inner ir.Type, rest []string, emit bool) (string, ir.Type) {
	conds := []string{x + " != nil"}
	expr, typ := x, inner
	for i, seg := range rest {
		m := b.e.modelOf(typ)
		if m == nil {
			return expr, nil
		}
		fd := fieldOf(m, seg)
		if fd == nil {
			return expr, nil
		}
		typ = fd.Type
		if lt, ok := fd.Type.(ir.LiteralType); ok {
			expr = b.f.literal(lt.Literal, nil) // リテラルの型のフィールド: 項目がない。値は、型が言う
		} else {
			expr += "." + golang.FieldName(seg)
		}
		if i < len(rest)-1 {
			if in, ok := b.e.optionalModel(typ); ok {
				conds = append(conds, expr+" != nil")
				typ = in
			}
		}
	}
	result := ir.Optional(strip(typ))
	if !emit {
		return "", result
	}
	v := b.temp()
	b.line("var " + v + " " + b.f.goType(result))
	for _, c := range conds {
		b.line("if " + c + " {")
		b.depth++
	}
	if fn := b.e.presentOf(typ); fn != "" {
		// 非 optional の array / インデックス model が空でも「なし」にならないよう包む
		b.line(v + " = " + b.wrapPresent(fn, expr, typ))
	} else if b.e.nilable(typ) {
		b.line(v + " = " + expr)
	} else {
		b.line(v + " = " + b.f.ptr(expr))
	}
	for range conds {
		b.depth--
		b.line("}")
	}
	return v, result
}

// literal はリテラルを target 型に適合する Go 式にする（GO_REQ8）。
func (f *fileGen) literal(lit ir.Literal, target ir.Type) string {
	if opt, ok := target.(ir.OptionalType); ok {
		inner := f.literal(lit, opt.Of)
		if golang.IsNillable(opt.Of, f.e.p) {
			return inner
		}
		if _, isDuration := lit.(ir.DurationLiteral); isDuration {
			return f.ptr(inner) // すでに型の付いた式
		}
		return f.ptr(f.goType(opt.Of) + "(" + inner + ")")
	}
	if c, ok := target.(ir.CaseType); ok {
		return f.literal(lit, c.Of)
	}
	if isUnknown(target) {
		return f.literal(lit, nil) // any に入れる値は、型の付いた式（整数は int64）
	}
	switch x := lit.(type) {
	case ir.StringLiteral:
		return strconv.Quote(x.Value)
	case ir.IntLiteral:
		if target == nil {
			return "int64(" + strconv.FormatInt(x.Value, 10) + ")"
		}
		return strconv.FormatInt(x.Value, 10)
	case ir.FloatLiteral:
		s := strconv.FormatFloat(x.Value, 'g', -1, 64)
		if !strings.ContainsAny(s, ".e") {
			s += ".0"
		}
		return s
	case ir.BooleanLiteral:
		return strconv.FormatBool(x.Value)
	case ir.DurationLiteral:
		typ := ""
		if _, isRef := target.(ir.RefType); isRef {
			typ = f.goType(target) // Duration が元の scalar
		} else {
			typ = f.goType(ir.Duration())
		}
		return typ + "(" + strconv.FormatInt(int64(x.Duration()), 10) + ")"
	}
	return "nil"
}

func literalType(l ir.Literal) ir.Type {
	switch l.(type) {
	case ir.StringLiteral:
		return ir.String()
	case ir.IntLiteral:
		return ir.Int()
	case ir.FloatLiteral:
		return ir.Float()
	case ir.BooleanLiteral:
		return ir.Boolean()
	case ir.DurationLiteral:
		return ir.Duration()
	}
	return nil
}

func (b *bodyGen) atomType(a ir.Atom) ir.Type {
	switch x := a.(type) {
	case ir.NameAtom:
		if len(x.Path) == 0 {
			return nil
		}
		_, t := b.ref(x.Path[0], "", x.Path[1:], false)
		return t
	case ir.StateAtom:
		_, t := b.ref("", x.State, x.Path, false)
		return t
	case ir.LiteralAtom:
		return literalType(x.Literal)
	case ir.ListAtom:
		return x.Type
	case ir.CoalesceAtom:
		return x.Type
	case ir.AmbientAtom:
		return b.e.ambientType(x.Ambient, x.Path)
	case ir.CaughtAtom:
		return b.e.caughtType(x)
	}
	return nil
}

// atom は Atom を target 型向けの Go 式に変換する（GO_REQ8）。
func (b *bodyGen) atom(a ir.Atom, target ir.Type) (string, ir.Type) {
	switch x := a.(type) {
	case ir.NameAtom:
		if len(x.Path) == 0 {
			return "nil", nil
		}
		expr, t, lit := b.refLiteral(x.Path[0], "", x.Path[1:], true)
		if lit != nil {
			return b.f.literal(lit, target), t
		}
		return b.convert(expr, t, target), t
	case ir.StateAtom:
		expr, t, lit := b.refLiteral("", x.State, x.Path, true)
		if lit != nil {
			return b.f.literal(lit, target), t
		}
		return b.convert(expr, t, target), t
	case ir.LiteralAtom:
		return b.f.literal(x.Literal, target), literalType(x.Literal)
	case ir.NoneAtom:
		return "nil", target
	case ir.RecordAtom:
		return b.record(&x, target, nil, nil), target
	case ir.ListAtom:
		return b.list(&x), x.Type
	case ir.CoalesceAtom:
		return b.convert(b.coalesce(&x), x.Type, target), x.Type
	case ir.AmbientAtom:
		t := b.e.ambientType(x.Ambient, x.Path)
		return b.convert(b.ambient(&x, t), t, target), t
	case ir.CaughtAtom:
		t := b.e.caughtType(x)
		return b.convert(b.caught(&x, t), t, target), t
	}
	return "nil", nil
}

func (b *bodyGen) list(x *ir.ListAtom) string {
	var elem ir.Type
	if arr, ok := strip(x.Type).(ir.ArrayType); ok {
		elem = arr.Of
	}
	items := make([]string, len(x.Items))
	for i := range x.Items {
		items[i] = b.placed(x.Items[i].Value, elem, x.Items[i].Arm, nil, nil)
	}
	return b.f.goType(x.Type) + "{" + strings.Join(items, ", ") + "}"
}

func (b *bodyGen) coalesce(x *ir.CoalesceAtom) string {
	value, vt := b.atom(x.Value, nil)
	value = b.simple(value)
	v := b.temp()
	b.line("var " + v + " " + b.f.goType(x.Type))
	b.line("if " + value + " != nil {")
	b.depth++
	inner := x.Type
	if o, ok := strip(vt).(ir.OptionalType); ok {
		inner = o.Of
	}
	if _, resultOptional := strip(x.Type).(ir.OptionalType); !resultOptional && !golang.IsNillable(inner, b.e.p) {
		b.line(v + " = *" + value)
	} else {
		b.line(v + " = " + value)
	}
	b.depth--
	b.line("} else {")
	b.depth++
	b.line(v + " = " + b.placed(x.Fallback, x.Type, x.Arm, nil, nil))
	b.depth--
	b.line("}")
	return v
}

// ambient は、ambient の値を、文の前で New の引数 ambient から読んだ変数（GO_REQ7 の Ambient、GO_REQ6 の形）と、パス。例外の本体では、例外を作る関数の引数（GO_REQ4）。
func (b *bodyGen) ambient(x *ir.AmbientAtom, _ ir.Type) string {
	name, ok := b.ambients[x.Ambient]
	if !ok {
		name = b.fresh(short(x.Ambient))
		b.line(name + ", err := o." + b.e.fields.ambient + "." + golang.AmbientMethod(x.Ambient) + "(ctx)")
		b.fail()
	}
	for _, p := range x.Path {
		name += "." + golang.FieldName(p)
	}
	return name
}
