package gohttp

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、通信に出る型の中に、union、リテラルの型のフィールドを持つ model、元が日時の核の型の scalar が、あるかを求める:
// あれば、補助の JSON の読み書きを、基底の型の値の読み書き（パッケージ runtime。plugins/go/spec/go.hozo の Requirement.GO_REQ5）に替える。
// どの union が、通信に出せるか（HTTP_REQ11）を求めるのは、plugins/http/httpvocab。

// wireScalar は、通信に出る、元が日時の核の型（datetime、date、time）の scalar 一つと、その元の核の型。
type wireScalar struct {
	decl *ir.Scalar
	core ir.CoreName
}

// codec は、補助の JSON の読み書きを、パッケージ runtime のもの（UnmarshalJSON、MarshalJSON）に替えるか（plugins/go-http/spec/go-http.hozo の Requirement.GOHTTP_REQ2（出力）の「補助」の
// 「union の読み書き」）: 通信に出る型の中に、union か、リテラルの型のフィールドを持つ model か、元が日時の核の型の scalar があるとき。
func (g *generator) codec() bool {
	return g.unions || g.consts || len(g.scalars) > 0
}

// wireScalars は、経路 routes の、本文（@http.body、@http.bodyObj のフィールド）、結果、@http.status を持つ例外の引数の型の中の、
// 元が日時の核の型の scalar を、最初に現れた順に g.scalars に足す（optional、array、model のフィールドとインデックスの値、union の
// アームの型を辿る。union の辿り方と同じ）。scalar は、宣言されたもの（何段の scalar を経ても）だけで、核の型そのものは載せない
// （基底は、核の型を、JSON の読み書きを持つ Go の型で出す）。
func (g *generator) wireScalars(routes []route) {
	visited := map[string]bool{}
	for i := range routes {
		for _, in := range routes[i].inputs {
			if in.place == inBody {
				g.scalarsIn(in.field.Type, visited)
			}
		}
		g.scalarsIn(routes[i].op.Returns, visited)
	}
	for _, st := range g.statuses(routes) {
		// 例外の value は、例外の形（plugins/http/spec/http.hozo の Wire.HTTP_REQ5。形と本体を省いた例外は、引数）
		for _, f := range g.p.ShapeFields(st.exception) {
			g.scalarsIn(f.Type, visited)
		}
	}
}

func (g *generator) scalarsIn(t ir.Type, visited map[string]bool) {
	switch x := t.(type) {
	case ir.OptionalType:
		g.scalarsIn(x.Of, visited)
	case ir.ArrayType:
		g.scalarsIn(x.Of, visited)
	case ir.CaseType:
		g.scalarsIn(x.Of, visited)
	case ir.RefType:
		if visited[x.Target] {
			return
		}
		visited[x.Target] = true
		switch d := g.p.Lookup(x.Target).(type) {
		case ir.Scalar:
			if core, ok := g.timeCore(&d); ok {
				g.scalars = append(g.scalars, wireScalar{decl: &d, core: core})
			}
		case ir.Union:
			for _, a := range d.Arms {
				g.scalarsIn(a.Type, visited)
			}
		case ir.Model:
			for _, f := range d.Fields {
				g.scalarsIn(f.Type, visited)
			}
			if d.Index != nil {
				g.scalarsIn(d.Index.Value, visited)
			}
		}
	}
}

// timeCore は、scalar s の元の核の型（scalar の並びを辿った先）が、日時の核の型（datetime、date、time）なら、それ。
func (g *generator) timeCore(s *ir.Scalar) (ir.CoreName, bool) {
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
			next, ok := ir.As[ir.Scalar](g.p.Lookup(x.Target))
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

// withUnions は、補助 h の中の、encoding/json の読み書きを、基底の型の値の読み書き（パッケージ runtime の UnmarshalJSON、MarshalJSON。
// plugins/go/spec/go.hozo の Requirement.GO_REQ5）に替えたもの: union、リテラルの型のフィールド、元が日時の scalar を、読み書きできる。
func withUnions(h helper) helper {
	text := h.text
	for _, r := range [][2]string{
		{"json.Unmarshal(raw, dst)", "runtime.UnmarshalJSON(raw, dst)"},
		{"json.Unmarshal(data, dst)", "runtime.UnmarshalJSON(data, dst)"},
		{"json.Unmarshal(raw, &e)", "runtime.UnmarshalJSON(raw, &e)"},
		{"json.Marshal(v)", "runtime.MarshalJSON(v)"},
		{"json.Marshal(c.whole)", "runtime.MarshalJSON(c.whole)"},
		{"json.Marshal(item.value)", "runtime.MarshalJSON(item.value)"},
	} {
		text = strings.ReplaceAll(text, r[0], r[1])
	}
	if text == h.text {
		return h
	}
	imports := []string{runtimePath}
	for _, p := range h.imports {
		if p == runtimePath || p == "encoding/json" && !strings.Contains(text, "json.") {
			continue
		}
		imports = append(imports, p)
	}
	return helper{text: text, imports: imports}
}
