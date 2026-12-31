package httpvocab

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// viaPath は、checkMissing の via で、@http.path のフィールドを言う。
const viaPath = "path"

// checkMissing は @http.required / @http.default の整合と制約を検査する（HTTP_REQ17〜21）。
func (r *Reader) checkMissing(m *ir.Model, f *ir.Field, item bool, via string) (required bool, def ir.Literal) {
	var found []string
	for i := range f.Decorators {
		app := &f.Decorators[i]
		switch app.Decorator {
		case Required:
			required = true
		case Default:
			def, _ = argLiteral(app, "value")
		default:
			continue
		}
		found = append(found, "@"+app.Decorator)
	}
	if len(found) == 0 {
		return false, nil
	}
	subject := fmt.Sprintf("model %s のフィールド %s", m.Name, f.Name)
	switch {
	case via == viaPath:
		r.errorf(CodeNoItem, m.Name, "%s に %s が付いているが、@%s のフィールド（パスの値は、いつもある）", subject, strings.Join(found, " と "), PathField)
	case !item:
		why := fmt.Sprintf("項目の形（@%s / @%s / @%s）を持たない", Header, Query, Body)
		if via != "" {
			why = via
		}
		r.errorf(CodeNoItem, m.Name, "%s に %s が付いているが、%s（全体の形の中の項目は、なければ、いつも零値のまま。扱いを言いたい項目は、項目の形で書く）",
			subject, strings.Join(found, " と "), why)
	}
	if _, optional := f.Type.(ir.OptionalType); optional {
		r.errorf(CodeOptional, m.Name, "%s に %s が付いているが、型 %s が省略可能（型は「なくてよい」と言っている。なければ誤りにするか、値を入れるなら、省略可能にしない）",
			subject, strings.Join(found, " と "), display(f.Type))
	}
	if required && def != nil {
		r.errorf(CodeBoth, m.Name, "%s に、@%s と @%s の両方が付いている（項目がなければ誤りにするか、値を入れるかの、どちらか）", subject, Required, Default)
	}
	if def != nil {
		r.checkDefault(m, f, def)
	}
	return required, def
}

// checkDefault は @http.default の型適合（HTTP_REQ20）と @valid.* 制約適合（HTTP_REQ21）を検査する。
func (r *Reader) checkDefault(m *ir.Model, f *ir.Field, lit ir.Literal) {
	if !r.assignable(lit, f.Type) {
		r.errorf(CodeDefault, m.Name, "model %s のフィールド %s の @%s のリテラル %s（%s）は、型 %s に渡せない",
			m.Name, f.Name, Default, literalDisplay(lit), ir.KindOf(lit), display(f.Type))
		return
	}
	for _, x := range validvocab.CheckLiteral(r.p, f, lit) {
		owner := "フィールドの制約"
		if x.Scalar != "" {
			owner = "型の scalar " + x.Scalar + " の制約"
		}
		r.errorf(CodeConstraint, m.Name, "model %s のフィールド %s の @%s の値 %s が、%s %s に合わない（補う値は、制約に合う値にする）",
			m.Name, f.Name, Default, literalDisplay(lit), owner, x.Text)
	}
}

func (r *Reader) assignable(lit ir.Literal, t ir.Type) bool {
	if o, ok := t.(ir.OptionalType); ok {
		t = o.Of
	}
	core, ok := r.coreOf(t)
	if !ok {
		return false
	}
	switch lit.(type) {
	case ir.StringLiteral:
		return core == ir.CoreString
	case ir.IntLiteral:
		return core == ir.CoreInt || core == ir.CoreFloat
	case ir.FloatLiteral:
		return core == ir.CoreFloat
	case ir.BooleanLiteral:
		return core == ir.CoreBoolean
	case ir.DurationLiteral:
		return core == ir.CoreDuration
	}
	return false
}

func literalDisplay(lit ir.Literal) string {
	switch x := lit.(type) {
	case ir.StringLiteral:
		return strconv.Quote(x.Value)
	case ir.IntLiteral:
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
		return x.Duration().String()
	}
	return "nil"
}

// checkJSON は通信型 t 内の union 可否（HTTP_REQ11）を検査し、r.unions と r.consts を収集する。
func (r *Reader) checkJSON(op *ir.Op, t ir.Type, what string) {
	r.constsIn(t, map[string]bool{})
	for _, u := range r.unionsIn(t, map[string]bool{}) {
		if u.problem != "" {
			r.errorf(CodeJSON, op.Name, "経路の op %s の%s %s が、通信に出せない union %s を中に持つ: %s（通信に出せる union の条件は、plugins/http/spec/http.hozo の Wire.HTTP_REQ3（union））",
				op.Name, what, display(t), u.decl.Name, u.problem)
		}
	}
}

func (r *Reader) unionsIn(t ir.Type, visited map[string]bool) []*wireUnion {
	switch x := t.(type) {
	case ir.OptionalType:
		return r.unionsIn(x.Of, visited)
	case ir.ArrayType:
		return r.unionsIn(x.Of, visited)
	case ir.CaseType:
		return r.unionsIn(x.Of, visited)
	case ir.RefType:
		if visited[x.Target] {
			return nil
		}
		visited[x.Target] = true
		switch d := r.p.Lookup(x.Target).(type) {
		case ir.Union:
			if d.Variant != ir.UnionArms {
				return nil
			}
			out := []*wireUnion{r.wireUnion(&d)}
			for _, a := range d.Arms {
				out = append(out, r.unionsIn(a.Type, visited)...)
			}
			return out
		case ir.Model:
			var out []*wireUnion
			for _, f := range d.Fields {
				out = append(out, r.unionsIn(f.Type, visited)...)
			}
			if d.Index != nil {
				out = append(out, r.unionsIn(d.Index.Value, visited)...)
			}
			return out
		}
	}
	return nil
}

func (r *Reader) constsIn(t ir.Type, visited map[string]bool) {
	switch x := t.(type) {
	case ir.OptionalType:
		r.constsIn(x.Of, visited)
	case ir.ArrayType:
		r.constsIn(x.Of, visited)
	case ir.CaseType:
		r.constsIn(x.Of, visited)
	case ir.RefType:
		if visited[x.Target] {
			return
		}
		visited[x.Target] = true
		switch d := r.p.Lookup(x.Target).(type) {
		case ir.Union:
			for _, a := range d.Arms {
				r.constsIn(a.Type, visited)
			}
		case ir.Model:
			for _, f := range d.Fields {
				if _, direct := f.Type.(ir.LiteralType); direct && !r.constOf[d.Name] {
					r.constOf[d.Name] = true
					r.consts = append(r.consts, &d)
				}
			}
			for _, f := range d.Fields {
				r.constsIn(f.Type, visited)
			}
			if d.Index != nil {
				r.constsIn(d.Index.Value, visited)
			}
		}
	}
}

func (r *Reader) wireUnion(u *ir.Union) *wireUnion {
	if w, ok := r.unionOf[u.Name]; ok {
		return w
	}
	w := &wireUnion{decl: u}
	r.unionOf[u.Name] = w
	w.ok, w.problem = languagevocab.Analyze(r.p, u)
	if w.ok != nil {
		r.unions = append(r.unions, w.ok)
	}
	return w
}
