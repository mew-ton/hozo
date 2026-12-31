package httpvocab

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
)

// Routes は対象 op の経路を宣言順に解析する（HTTP_REQ14 の重複はこの呼び出し内で判定）。
func (r *Reader) Routes(namespace string, target func(op *ir.Op) bool) []Route {
	ns := r.p.Namespace(namespace)
	if ns == nil {
		return nil
	}
	var routes []Route
	taken := map[string]string{} // "<メソッド> <パス>" → 先に使った op
	for _, d := range ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok || target != nil && !target(op) {
			continue
		}
		var apps []*ir.Application
		for i := range op.Decorators {
			if _, ok := methods[op.Decorators[i].Decorator]; ok {
				apps = append(apps, &op.Decorators[i])
			}
		}
		if len(apps) == 0 {
			continue
		}
		if !op.Exported {
			r.errorf(CodeExport, op.Name, "op %s に @%s が付いているが、export がない（経路の op は、名前空間の外からの呼び出しが届く入口。経路を黙って飛ばすことはしない）",
				op.Name, apps[0].Decorator)
		}
		var model *ir.Model
		switch len(op.Params) {
		case 0:
		case 1:
			if ref, isRef := op.Params[0].Type.(ir.RefType); isRef {
				model, _ = ir.As[ir.Model](r.p.Lookup(ref.Target))
			}
			if model != nil && model.Index != nil {
				model = nil // インデックスの model は、フィールドを持たないので、入力の model にできない
			}
			if model == nil {
				r.errorf(CodeParams, op.Name, "経路の op %s の引数 %s の型 %s が、フィールドを持つ model でない（引数は、0 個か、入力の model 一つ。インデックスの model は、入力の model にできない）",
					op.Name, op.Params[0].Name, display(op.Params[0].Type))
			}
		default:
			r.errorf(CodeParams, op.Name, "経路の op %s の引数が %d 個ある（引数は、0 個か、入力の model 一つ）", op.Name, len(op.Params))
		}
		route := Route{Op: op, Model: model}
		if model != nil {
			route.Inputs = r.inputs(model)
		}
		for i := range route.Inputs {
			if in := &route.Inputs[i]; in.Place == InBody {
				if lt, direct := in.Field.Type.(ir.LiteralType); direct {
					r.errorf(CodeLiteral, op.Name, "経路の op %s の本文の項目（model %s のフィールド %s）の型が、リテラルの型 %s そのもの。本文の項目を、リテラルの型で読む形を、まだ決めていない",
						op.Name, model.Name, in.Field.Name, display(lt))
					continue
				}
				r.checkJSON(op, in.Field.Type, fmt.Sprintf("本文（model %s のフィールド %s）の型", model.Name, in.Field.Name))
			}
		}
		if !languagevocab.HasJSON(r.p, op.Returns) {
			r.errorf(CodeResult, op.Name, "経路の op %s の結果の型 %s は、JSON にできない", op.Name, display(op.Returns))
		}
		r.checkJSON(op, op.Returns, "結果の型")
		for _, s := range Statuses(r.p, []Route{route}) {
			for _, f := range r.p.ShapeFields(s.Exception) {
				r.checkJSON(op, f.Type, fmt.Sprintf("例外 %s の形のフィールド %s の型", s.Exception.Name, f.Name))
			}
		}
		for _, app := range apps {
			route.Method = methods[app.Decorator]
			route.Path, _ = stringArg(app, "path")
			if (route.Method == "GET" || route.Method == "DELETE") && route.HasBody() {
				r.errorf(CodeGetBody, op.Name, "@%s の op %s の入力 %s が、本文のデコレータ（@%s、@%s）のフィールドを持つ（GET と DELETE の要求は、本文を持たない）",
					app.Decorator, op.Name, model.Name, Body, BodyObj)
			}
			params, ok := PathParams(route.Path)
			switch {
			case !strings.HasPrefix(route.Path, "/"):
				r.errorf(CodePath, op.Name, "op %s の @%s のパス %q が / で始まらない", op.Name, app.Decorator, route.Path)
			case !ok:
				r.errorf(CodePath, op.Name, "op %s の @%s のパス %q の { か } が、パスの中の値 {<名前>}（/ で区切った一つの部分の全体で、名前は識別子）になっていない",
					op.Name, app.Decorator, route.Path)
			case len(op.Params) == 0 || model != nil:
				r.checkPathParams(&route, params)
			}
			// 形の読めないパスは、ほかの経路と比べない（HTTP_REQ13 だけを返す）
			if key := route.Method + " " + routeShape(route.Path); ok {
				if prev, dup := taken[key]; dup {
					r.errorf(CodeDuplicate, op.Name, "経路 %s %s が二つある: op %s と op %s", route.Method, route.Path, prev, op.Name)
				} else {
					taken[key] = op.Name
				}
			}
			routes = append(routes, route)
		}
	}
	return routes
}

// methods は、経路のデコレータと、その HTTP のメソッド。
var methods = map[string]string{Get: "GET", Post: "POST", Put: "PUT", Patch: "PATCH", Delete: "DELETE"}

// PathParams は、パスの中の値 {<名前>} の名前を、出てくる順に返す。{ か } が、/ で区切った一つの部分の全体の {<識別子>} になっていなければ
// false（HTTP_REQ13）。
func PathParams(path string) ([]string, bool) {
	var names []string
	for _, seg := range strings.Split(path, "/") {
		if !strings.ContainsAny(seg, "{}") {
			continue
		}
		if len(seg) < 2 || seg[0] != '{' || seg[len(seg)-1] != '}' || !isIdent(seg[1:len(seg)-1]) {
			return nil, false
		}
		names = append(names, seg[1:len(seg)-1])
	}
	return names, true
}

func isIdent(s string) bool {
	for i, c := range s {
		letter := c == '_' || 'a' <= c && c <= 'z' || 'A' <= c && c <= 'Z'
		if !letter && (i == 0 || c < '0' || c > '9') {
			return false
		}
	}
	return s != ""
}

// routeShape は、パスの中の値の名前を消したパス（HTTP_REQ14 は、名前によらず同じ経路と見る）。
func routeShape(path string) string {
	segs := strings.Split(path, "/")
	for i, seg := range segs {
		if strings.HasPrefix(seg, "{") {
			segs[i] = "{}"
		}
	}
	return strings.Join(segs, "/")
}

// checkPathParams は、パスの中の値と @http.path のフィールドが一対一かを検査する（HTTP_REQ27）。
func (r *Reader) checkPathParams(route *Route, params []string) {
	op := route.Op
	fields := map[string]bool{}
	for i := range route.Inputs {
		if in := &route.Inputs[i]; in.Place == InPath {
			fields[in.Name] = true
		}
	}
	seen := map[string]bool{}
	for _, p := range params {
		if seen[p] {
			r.errorf(CodePathParam, op.Name, "op %s の経路のパス %q に、{%s} が二つある", op.Name, route.Path, p)
			continue
		}
		seen[p] = true
		if !fields[p] {
			r.errorf(CodePathParam, op.Name, "op %s の経路のパス %q の {%s} に、その名前の @%s のフィールドがない", op.Name, route.Path, p, PathField)
		}
	}
	for i := range route.Inputs {
		if in := &route.Inputs[i]; in.Place == InPath && !seen[in.Name] {
			r.errorf(CodePathParam, op.Name, "op %s の経路のパス %q に、@%s のフィールド %s の {%s} がない", op.Name, route.Path, PathField, in.Field.Name, in.Name)
		}
	}
}

// Statuses は routes の op が投げうる例外のうち @http.status を持つものを初出順で返す。
func Statuses(p *ir.Program, routes []Route) []ExceptionStatus {
	var out []ExceptionStatus
	seen := map[string]bool{}
	for _, r := range routes {
		for _, fqn := range r.Op.Signature.Exceptions {
			if seen[fqn] {
				continue
			}
			seen[fqn] = true
			x, ok := ir.As[ir.Exception](p.Lookup(fqn))
			if !ok {
				continue
			}
			for i := range x.Decorators {
				app := &x.Decorators[i]
				if app.Decorator != Status {
					continue
				}
				if l, ok := argLiteral(app, "code"); ok {
					if n, ok := l.(ir.IntLiteral); ok {
						out = append(out, ExceptionStatus{Exception: x, Code: n.Value})
					}
				}
			}
		}
	}
	return out
}

func argLiteral(app *ir.Application, param string) (ir.Literal, bool) {
	for _, a := range app.Args {
		if a.Param == param {
			l, ok := a.Value.(ir.LiteralValue)
			return l.Literal, ok && l.Literal != nil
		}
	}
	return nil, false
}

func stringArg(app *ir.Application, param string) (string, bool) {
	l, _ := argLiteral(app, param)
	s, ok := l.(ir.StringLiteral)
	return s.Value, ok
}

func (r *Reader) coreOf(t ir.Type) (ir.CoreName, bool) {
	for depth := 0; depth < 64; depth++ {
		switch x := t.(type) {
		case ir.CoreType:
			return x.Name, true
		case ir.RefType:
			s, ok := ir.As[ir.Scalar](r.p.Lookup(x.Target))
			if !ok {
				return nil, false
			}
			t = s.Base
		default:
			return nil, false
		}
	}
	return nil, false
}

// inputs は入力 model のフィールド読み方を返す（HTTP_REQ9 / HTTP_REQ15 不正フィールドは除く）。
func (r *Reader) inputs(m *ir.Model) []Input {
	if out, done := r.read[m.Name]; done {
		return out
	}
	out := []Input{}
	for i := range m.Fields {
		f := &m.Fields[i]
		var found []string
		var in Input
		item := false // 項目の形のデコレータを、一つでも持つか
		for j := range f.Decorators {
			app := &f.Decorators[j]
			rd, ok := readers[app.Decorator]
			if !ok {
				continue
			}
			found = append(found, "@"+app.Decorator)
			in = Input{Field: f, Decorator: app.Decorator, Place: rd.place, Whole: rd.whole}
			if !rd.whole {
				item = true
				if in.Name, ok = stringArg(app, "name"); !ok {
					in.Name = f.Name
				}
			}
		}
		via := ""
		if len(found) == 1 && in.Place == InPath {
			via = viaPath
		}
		in.Required, in.Default = r.checkMissing(m, f, item, via)
		switch len(found) {
		case 0:
			r.errorf(CodePlace, m.Name, "入力の model %s のフィールド %s が、要求のどこから読むかを言うデコレータ（@%s / @%s / @%s / @%s / @%s / @%s / @%s）のどれも持たない（ちょうど一つ要る）",
				m.Name, f.Name, PathField, Header, Query, Body, HeaderObj, QueryObj, BodyObj)
			continue
		case 1:
		default:
			r.errorf(CodePlace, m.Name, "入力の model %s のフィールド %s が、%s を持つ（要求のどこから読むかを言うデコレータは、ちょうど一つ要る）", m.Name, f.Name, strings.Join(found, " と "))
			continue
		}
		if in.Whole {
			whole := r.wholeModel(f.Type)
			if whole == nil {
				r.errorf(CodeWholeType, m.Name, "入力の model %s の @%s のフィールド %s の型 %s が、フィールドを持つ model でない（全体の形は、型が model のフィールドにだけ付けられる。省略可能な model、配列、インデックスの model には、付けられない）",
					m.Name, in.Decorator, f.Name, display(f.Type))
				continue
			}
			for k := range whole.Fields {
				inner := &whole.Fields[k]
				r.checkPlaceType(whole, inner, in.Place, fmt.Sprintf("@%s で受け取る model %s のフィールド %s", in.Decorator, whole.Name, inner.Name))
				r.checkMissing(whole, inner, false, fmt.Sprintf("model %s が、この model を @%s（全体の形）で受け取る", m.Name, in.Decorator))
			}
		} else {
			r.checkPlaceType(m, f, in.Place, fmt.Sprintf("入力の model %s の @%s のフィールド %s", m.Name, in.Decorator, f.Name))
		}
		out = append(out, in)
	}
	r.checkWholes(m, out)
	r.read[m.Name] = out
	return out
}

// wholeModel は全体の形に使えるフィールド付き model への直接 ref を返す。
func (r *Reader) wholeModel(t ir.Type) *ir.Model {
	ref, ok := t.(ir.RefType)
	if !ok {
		return nil
	}
	m, _ := ir.As[ir.Model](r.p.Lookup(ref.Target))
	if m != nil && m.Index != nil {
		// インデックス model はフィールドを持たないため全体の形にできない
		return nil
	}
	return m
}

// checkPlaceType はパス・ヘッダ・クエリ項目の型制約を検査する（HTTP_REQ10。本文は HTTP_REQ11）。
func (r *Reader) checkPlaceType(m *ir.Model, f *ir.Field, p Place, subject string) {
	t := f.Type
	o, optional := t.(ir.OptionalType)
	if optional {
		t = o.Of
	}
	core, isCore := r.coreOf(t)
	switch p {
	case InPath:
		if optional || !isCore || core != ir.CoreString && core != ir.CoreInt && core != ir.CoreFloat && core != ir.CoreBoolean {
			r.errorf(CodeFieldType, m.Name, "%s の型 %s は、パスから読めない（string / int / float / boolean。省略可能にしない）", subject, display(f.Type))
		}
	case InHeader:
		if !isCore || core != ir.CoreString {
			r.errorf(CodeFieldType, m.Name, "%s の型 %s は、ヘッダから読めない（string か、その省略可能）", subject, display(f.Type))
		}
	case InQuery:
		if !isCore || core != ir.CoreString && core != ir.CoreInt && core != ir.CoreFloat && core != ir.CoreBoolean {
			r.errorf(CodeFieldType, m.Name, "%s の型 %s は、クエリから読めない（string / int / float / boolean か、その省略可能）", subject, display(f.Type))
		}
	}
}

// checkWholes は同一場所での全体形重複・項目形混在を検査する（HTTP_REQ16）。
func (r *Reader) checkWholes(m *ir.Model, inputs []Input) {
	for _, p := range []Place{InHeader, InQuery, InBody} {
		var wholes, items []string
		for i := range inputs {
			in := &inputs[i]
			if in.Place != p {
				continue
			}
			if in.Whole {
				wholes = append(wholes, in.Field.Name)
			} else {
				items = append(items, in.Field.Name)
			}
		}
		if len(wholes) > 1 {
			r.errorf(CodeWholeMix, m.Name, "入力の model %s が、%sの全体の形を二つ以上持つ（フィールド %s。一つの場所に、高々一つ）",
				m.Name, p.label(), strings.Join(wholes, "、"))
		}
		if len(wholes) > 0 && len(items) > 0 {
			r.errorf(CodeWholeMix, m.Name, "入力の model %s が、%sに、全体の形（フィールド %s）と項目の形（フィールド %s）の両方を持つ（同じ場所には、一緒に書けない）",
				m.Name, p.label(), strings.Join(wholes, "、"), strings.Join(items, "、"))
		}
	}
}
