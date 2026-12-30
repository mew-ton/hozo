package gohttp

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 通信型に union / リテラル付き model / 日時系 scalar が含まれるかを判定する（GO_REQ5）。
// 該当時は JSON 出力を runtime.MarshalJSON へ切り替える（読み取りは常に runtime.UnmarshalJSON）。

type wireScalar struct {
	decl *ir.Scalar
	core ir.CoreName
}

// codec は補助の JSON 出力を runtime.MarshalJSON へ切り替えるべきか返す（GOHTTP_REQ2）。
func (g *generator) codec() bool {
	return g.unions || g.consts || len(g.scalars) > 0
}

// wireScalars は通信型内の日時系 scalar（核型自身は除く）を初出順で収集する。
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

// withUnions は補助内の encoding/json.Marshal を runtime.MarshalJSON に差し替える（GO_REQ5）。
func withUnions(h helper) helper {
	text := h.text
	for _, r := range [][2]string{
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
