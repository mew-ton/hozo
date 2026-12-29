package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (b *bodyGen) caught(x *ir.CaughtAtom, t ir.Type) string {
	cv, ok := b.catchOf(x.Name)
	if !ok {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、受けた例外 %s の値が、catch のブロックの外にある（検査を通った IR には来ないはずの形）", b.op.Name, x.Name)
		return "nil"
	}
	v := b.temp()
	b.line("var " + v + " " + b.f.goType(t))
	xv := b.fresh("x")
	path := ""
	for _, p := range x.Path {
		path += "." + golang.FieldName(p)
	}
	b.line("switch " + xv + " := " + cv.exc + ".(type) {")
	for _, exc := range x.Exceptions {
		b.line("case " + b.f.goType(ir.Ref(exc)) + ":")
		b.depth++
		b.line(v + " = " + xv + path)
		b.depth--
	}
	b.line("}")
	delete(b.taken, xv)
	return v
}

func (b *bodyGen) armOf(ref *ir.ArmRef) (*ir.Union, armType, bool) {
	if u, ok := ir.As[ir.Union](b.e.lookup(ref.Union)); ok {
		for _, a := range b.e.armTypes(u) {
			if a.name == ref.Arm {
				return u, a, true
			}
		}
	}
	b.e.errorf(codeInternal, b.op.Name, "op %s の配線が、値を入れる union %s のアーム %s が Program にない（検査を通った IR には来ないはずの形）", b.op.Name, ref.Union, ref.Arm)
	return nil, armType{}, false
}

// enter はアーム型の式を union 値へ包む（同名前空間 model はそのまま、他は `<Union><Arm>{Value: ...}`、リテラルは `struct{}{}`: GO_REQ8）。
func (b *bodyGen) enter(u *ir.Union, a armType, expr string) string {
	if !a.wrapped {
		return expr
	}
	if a.literal != nil {
		return b.e.armGoType(b.f, u, a) + "{}"
	}
	return b.e.armGoType(b.f, u, a) + "{Value: " + expr + "}"
}

func (b *bodyGen) placed(a ir.Atom, target ir.Type, arm *ir.ArmRef, path []string, bounds []boundValue) string {
	value := func(t ir.Type) string {
		if r, ok := a.(ir.RecordAtom); ok {
			return b.record(&r, t, path, bounds)
		}
		expr, _ := b.atom(a, t)
		return expr
	}
	if arm == nil {
		return value(target)
	}
	u, at, ok := b.armOf(arm)
	if !ok {
		return "nil"
	}
	if at.literal != nil {
		return b.enter(u, at, "") // アームの型の式は、書かない
	}
	return b.enter(u, at, value(at.typ))
}

func (b *bodyGen) entered(ex ir.Expr, arm *ir.ArmRef) string {
	u, at, ok := b.armOf(arm)
	if !ok {
		return "nil"
	}
	switch ex := ex.(type) {
	case ir.CallExpr:
		var states []string
		statesOfCall(&ex.Call, &states)
		b.read(states, nil)
		ci := b.call(&ex.Call)
		v := b.temp()
		b.line(v + ", err := " + ci.expr)
		b.fail()
		if at.literal != nil {
			b.line("_ = " + v) // 受けた値は、使わない
			return b.enter(u, at, "")
		}
		return b.enter(u, at, b.convert(v, ci.ret, at.typ))
	case ir.AtomExpr:
		var states []string
		statesOfAtom(ex.Atom, &states)
		b.read(states, nil)
		return b.placed(ex.Atom, nil, arm, nil, nil)
	case ir.MatchExpr:
		v := b.temp()
		b.matchInto(&ex.Match, v, at.typ)
		if at.literal != nil {
			b.line("_ = " + v) // 受けた値は、使わない
		}
		return b.enter(u, at, v)
	}
	return "nil"
}

// convert は型 from の式を型 to の位置へ適合させる（配列要素変換が必要ならループを前置: GO_REQ8）。
func (b *bodyGen) convert(expr string, from, to ir.Type) string {
	if fn := b.e.present(from, to); fn != "" {
		inner := strip(to).(ir.OptionalType).Of
		return b.wrapPresent(fn, b.convert(expr, from, inner), inner)
	}
	if from == nil || to == nil || b.sameGo(from, to) {
		return expr
	}
	from, to = strip(from), strip(to)
	if lt, ok := from.(ir.LiteralType); ok {
		from = ir.LiteralCore(lt.Literal) // リテラルの型の値の Go の型は、対応する核の型
	}
	if topt, ok := to.(ir.OptionalType); ok {
		if fopt, fromOpt := from.(ir.OptionalType); fromOpt {
			if isUnknown(topt.Of) && !golang.IsNillable(fopt.Of, b.e.p) {
				// *T → any で型付き nil インターフェースになるのを防ぐ（「なし」は nil any）
				src, dst := b.simple(expr), b.temp()
				b.line("var " + dst + " any")
				b.line("if " + src + " != nil {")
				b.depth++
				b.line(dst + " = *" + src)
				b.depth--
				b.line("}")
				return dst
			}
			if golang.IsNillable(fopt.Of, b.e.p) {
				return b.convert(expr, fopt.Of, topt.Of)
			}
			return "(" + b.f.goType(to) + ")(" + expr + ")"
		}
		inner := b.convert(expr, from, topt.Of)
		if golang.IsNillable(topt.Of, b.e.p) {
			return inner
		}
		return b.f.ptr(inner)
	}
	if isUnknown(to) {
		return expr
	}
	switch tt := to.(type) {
	case ir.ArrayType:
		if fa, ok := from.(ir.ArrayType); ok {
			src := b.simple(expr)
			return b.convertEach(src, to, "len("+src+")", func(dst, src, idx, el string) {
				b.line(dst + "[" + idx + "] = " + b.convert(el, fa.Of, tt.Of))
			})
		}
	case ir.CoreType:
		if fc, ok := from.(ir.CoreType); ok && fc.Name == ir.CoreInt && tt.Name == ir.CoreFloat {
			return "float64(" + expr + ")"
		}
	}
	if r, ok := from.(ir.RefType); ok {
		if _, isScalar := ir.As[ir.Scalar](b.e.lookup(r.Target)); isScalar {
			return b.f.goType(to) + "(" + expr + ")"
		}
	}
	return expr
}

func isUnknown(t ir.Type) bool {
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreUnknown
}

func (b *bodyGen) simple(expr string) string {
	if strings.ContainsAny(expr, "(&{ ") {
		v := b.temp()
		b.line(v + " := " + expr)
		return v
	}
	return expr
}

func (b *bodyGen) convertEach(src string, to ir.Type, length string, assign func(dst, src, idx, el string)) string {
	dst := b.temp()
	goTo := b.f.goType(to)
	b.line("var " + dst + " " + goTo)
	b.line("if " + src + " != nil {")
	b.depth++
	b.line(dst + " = make(" + goTo + ", " + length + ")")
	idx, el := b.fresh("i"), b.fresh("e")
	b.line("for " + idx + ", " + el + " := range " + src + " {")
	b.depth++
	assign(dst, src, idx, el)
	b.depth--
	b.line("}")
	// ループ変数はブロック局所のため解放して後続ループで再利用できる
	delete(b.taken, idx)
	delete(b.taken, el)
	b.depth--
	b.line("}")
	return dst
}

type boundValue struct {
	path []string
	expr string
	typ  ir.Type // 状態の型
}

func hasPrefix(path, prefix []string) bool {
	if len(prefix) > len(path) {
		return false
	}
	for i := range prefix {
		if path[i] != prefix[i] {
			return false
		}
	}
	return true
}

// record はレコードリテラルを構造体リテラルへ展開し、bind 位置を補完する（GO_REQ8）。
func (b *bodyGen) record(rec *ir.RecordAtom, target ir.Type, path []string, bounds []boundValue) string {
	m := b.e.modelOf(target)
	inner := strip(target)
	optional := false
	if o, ok := inner.(ir.OptionalType); ok {
		optional, inner = true, o.Of
		m = b.e.modelOf(inner)
	}
	if m == nil {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線: レコードリテラルを当てはめる model が決まらない（検査を通った IR には来ないはずの形）", b.op.Name)
		return "nil"
	}
	written := map[string]*ir.RecordField{}
	if rec != nil {
		for i := range rec.Fields {
			written[rec.Fields[i].Name] = &rec.Fields[i]
		}
	}
	var fields []string
	for i := range m.Fields {
		fd := &m.Fields[i]
		if isLiteralType(fd.Type) {
			continue // リテラルの型のフィールド: 構造体に項目がない。書いた値が合うことは、検査が確かめている
		}
		fpath := append(append([]string{}, path...), fd.Name)
		var exact *boundValue
		below := false
		for j := range bounds {
			if len(bounds[j].path) == len(fpath) && hasPrefix(bounds[j].path, fpath) {
				exact = &bounds[j]
			} else if hasPrefix(bounds[j].path, fpath) {
				below = true
			}
		}
		value := ""
		switch {
		case exact != nil: // bind で埋まる位置: 読んだ値を書く
			value = b.convert(exact.expr, exact.typ, fd.Type)
		case written[fd.Name] != nil:
			value = b.placed(written[fd.Name].Value, fd.Type, written[fd.Name].Arm, fpath, bounds)
		case below: // 書かれていないフィールドの中に、bind で埋まる位置がある
			value = b.record(nil, fd.Type, fpath, bounds)
		}
		if value != "" {
			fields = append(fields, golang.FieldName(fd.Name)+": "+value)
		}
	}
	lit := b.f.goType(inner) + "{" + strings.Join(fields, ", ") + "}"
	if optional && m.Index == nil {
		// インデックス model は optional でもマップのままのため & を付けない
		return "&" + lit
	}
	return lit
}
