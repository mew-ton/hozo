package gobase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func (b *bodyGen) fresh(base string) string {
	name := golang.LocalName(base, b.e.reserved)
	for b.taken[name] {
		name += "_"
	}
	b.taken[name] = true
	return name
}

// temp / kind は既存変数や import 名を避けて一時変数 v<n> / k<n> を採番する。
func (b *bodyGen) temp() string {
	for {
		name := "v" + strconv.Itoa(b.vn)
		b.vn++
		if !b.taken[name] && !b.e.reserved[name] {
			b.taken[name] = true
			return name
		}
	}
}

func (b *bodyGen) kind() string {
	for {
		name := "k" + strconv.Itoa(b.kn)
		b.kn++
		if !b.taken[name] && !b.e.reserved[name] {
			b.taken[name] = true
			return name
		}
	}
}

func (b *bodyGen) lookupVar(name string) (local, bool) {
	for i := len(b.scopes) - 1; i >= 0; i-- {
		if l, ok := b.scopes[i].vars[name]; ok {
			return l, true
		}
	}
	return local{}, false
}

func (b *bodyGen) stateVar(fqn string) (string, bool) {
	for i := len(b.scopes) - 1; i >= 0; i-- {
		if v, ok := b.scopes[i].states[fqn]; ok {
			return v, true
		}
	}
	return "", false
}

func (b *bodyGen) zeroPrefix() string {
	if b.ret == nil {
		return ""
	}
	return b.f.zero(b.ret) + ", "
}

func (b *bodyGen) returnErr(errExpr string) {
	b.line("return " + b.zeroPrefix() + errExpr)
	b.terminated = true
}

func (b *bodyGen) fail() {
	b.line("if err != nil {")
	b.depth++
	b.returnErr("err")
	b.depth--
	b.line("}")
}

func (b *bodyGen) gen() {
	e, o := b.e, b.op
	b.owner = b.os.Method
	if b.os.Body != "" {
		b.owner = b.os.Body
	}
	b.block(o.Body.Statements)
	if !b.terminated && b.ret == nil {
		b.line("return nil") // 本体の終わり（戻り値のない配線）
	}
	name := b.os.Method
	if b.os.Body != "" {
		// 継ぎ目付き配線は `<op>Body` として出し、op コメントは Ops 側にのみ書く
		name = b.os.Body
		b.f.print(comment(name + " は op " + o.Name + " の中身（配線の本体）。外側の " + b.os.Method + " が、" + through(b.os) + "を通して呼ぶ。"))
	} else {
		b.f.print(opComment(o))
	}
	params, results := golang.Signature(o, b.f.im, e.reserved)
	b.f.printf("func (o *ops) %s {\n%s}\n\n", method(name, params, results), b.buf.String())
	e.genCallWraps(b.f, b)
}

func strip(t ir.Type) ir.Type {
	for {
		c, ok := t.(ir.CaseType)
		if !ok {
			return t
		}
		t = c.Of
	}
}

func (e *emitter) modelOf(t ir.Type) *ir.Model {
	if r, ok := strip(t).(ir.RefType); ok {
		m, _ := ir.As[ir.Model](e.lookup(r.Target))
		return m
	}
	return nil
}

func fieldOf(m *ir.Model, name string) *ir.Field {
	for i := range m.Fields {
		if m.Fields[i].Name == name {
			return &m.Fields[i]
		}
	}
	return nil
}

func (e *emitter) optionalModel(t ir.Type) (ir.Type, bool) {
	if o, ok := strip(t).(ir.OptionalType); ok && e.modelOf(o.Of) != nil {
		return o.Of, true
	}
	return nil, false
}

func (e *emitter) isPointer(t ir.Type) bool {
	o, ok := strip(t).(ir.OptionalType)
	return ok && !golang.IsNillable(o.Of, e.p)
}

func (e *emitter) nilable(t ir.Type) bool {
	if _, ok := strip(t).(ir.OptionalType); ok {
		return true
	}
	return golang.IsNillable(t, e.p)
}

func (b *bodyGen) sameGo(s, t ir.Type) bool { return b.e.goKey(s) == b.e.goKey(t) }

func (b *bodyGen) fits(s, t ir.Type) bool { return b.sameGo(s, t) && b.e.present(s, t) == "" }

// present は非 optional の array / インデックス model を optional 位置へ置く際の runtime ラッパー関数名を返す（nil を「なし」と誤認させないため: GO_REQ8）。
func (e *emitter) present(from, to ir.Type) string {
	if from == nil || to == nil {
		return ""
	}
	topt, ok := strip(to).(ir.OptionalType)
	if !ok {
		return ""
	}
	if _, fromOpt := strip(from).(ir.OptionalType); fromOpt {
		return ""
	}
	return e.presentOf(topt.Of)
}

func (e *emitter) presentOf(t ir.Type) string {
	switch x := strip(t).(type) {
	case ir.ArrayType:
		return "PresentList"
	case ir.RefType:
		if e.p.IndexOf(x) != nil {
			return "PresentIndex"
		}
	}
	return ""
}

// wrapPresent は複合リテラル（非 nil 確定）を除き runtime.Present* で包む。
func (b *bodyGen) wrapPresent(fn, expr string, t ir.Type) string {
	if fn == "" || strings.HasPrefix(expr, b.f.goType(t)+"{") {
		return expr
	}
	return b.f.im.Add(runtimePath, "runtime") + "." + fn + "(" + expr + ")"
}

// goKey は import を追加せずに Go 型の同値比較キーを返す。
func (e *emitter) goKey(t ir.Type) string {
	switch x := t.(type) {
	case nil, ir.NeverType:
		return ""
	case ir.CoreType:
		return ir.Text(x.Name)
	case ir.RefType:
		return x.Target
	case ir.OptionalType:
		if golang.IsNillable(x.Of, e.p) {
			return e.goKey(x.Of)
		}
		return "*" + e.goKey(x.Of)
	case ir.ArrayType:
		return "[]" + e.goKey(x.Of)
	case ir.CaseType:
		return e.goKey(x.Of)
	case ir.LiteralType:
		return e.goKey(ir.LiteralCore(x.Literal)) // Go の型は、対応する核の型
	}
	return ""
}

// assignable は型 s が型 t へ代入可能か判定する（match 型決定用）。
func (e *emitter) assignable(s, t ir.Type) bool {
	if s == nil || t == nil {
		return false
	}
	if ir.TypeEqual(s, t) {
		return true
	}
	if c, ok := s.(ir.CaseType); ok {
		if tc, ok := t.(ir.CaseType); ok {
			if tc.Classify != c.Classify || !ir.TypeEqual(tc.Of, c.Of) {
				return false
			}
			for _, k := range c.Cases {
				found := false
				for _, tk := range tc.Cases {
					found = found || tk == k
				}
				if !found {
					return false
				}
			}
			return true
		}
		return e.assignable(c.Of, t)
	}
	switch tt := t.(type) {
	case ir.OptionalType:
		if so, ok := s.(ir.OptionalType); ok {
			return e.assignable(so.Of, tt.Of)
		}
		return e.assignable(s, tt.Of)
	case ir.ArrayType:
		if sa, ok := s.(ir.ArrayType); ok {
			return e.assignable(sa.Of, tt.Of)
		}
	}
	if r, ok := s.(ir.RefType); ok {
		if sc, isScalar := ir.As[ir.Scalar](e.lookup(r.Target)); isScalar {
			return e.assignable(sc.Base, t)
		}
	}
	return false
}

func (ov *override) matches(name, state string, path []string) bool {
	if ov.name != name || ov.state != state || len(ov.path) > len(path) {
		return false
	}
	for i, seg := range ov.path {
		if path[i] != seg {
			return false
		}
	}
	return true
}

func (b *bodyGen) narrowedFor(name, state string, path []string) *override {
	var best *override
	for i := range b.overrides {
		ov := &b.overrides[i]
		if ov.matches(name, state, path) && (best == nil || len(ov.path) >= len(best.path)) {
			best = ov
		}
	}
	return best
}

// ref は名前・状態とパスを Go 式と型に変換する（途中に optional model があれば一時変数を前置する: GO_REQ8）。
func (b *bodyGen) ref(name, state string, path []string, emit bool) (string, ir.Type) {
	expr, typ, _ := b.refLiteral(name, state, path, emit)
	return expr, typ
}
