package gohttp

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/ir"
	"github.com/mew-ton/hozo/plugin/golang"
	"github.com/mew-ton/hozo/plugin/httpvocab"
)

// このファイルは、通信に出る型の中に、union、リテラルの型のフィールドを持つ model、元が日時の核の型の scalar が、あるかを求める:
// あれば、補助の JSON の読み書きを、基底の型の値の読み書き（パッケージ runtime。plugins/go/spec/go.hozo の Requirement.JSONTables）に替える。
// どの union が、通信に出せるか（HTTP-5）を求めるのは、plugin/httpvocab。

// wireUnion は、経路の op の、本文、結果、例外の引数の型の中に現れた、通信に出せる union（arms）一つ。
type wireUnion struct {
	decl *ir.Union
	arms []wireArm
}

// wireArm は、通信に出る union のアーム一つ。
type wireArm struct {
	name string
	// goName は、アームの値の Go の型の名前（修飾なし。union を宣言した名前空間の、定義のパッケージの名前）: その名前空間の model なら、
	// その構造体。それ以外は、包む型 <Union><アーム名>（plugins/go/spec/go.hozo の Requirement.Types の「union」）。
	goName  string
	wrapped bool
	// keys は、決め手（httpvocab.Arm.Keys）。
	keys []string
	// tag は、印のキー（httpvocab.Union.Tag。印を持つ union の、model のアーム）。value は、その印の JSON。
	// リテラルの型のアーム（literal）では、tag は空で、value は、そのリテラルの JSON。
	tag, value string
	literal    bool
}

// wireConst は、通信に出る、リテラルの型のフィールドを持つ model 一つと、そのフィールドの並び（フィールドの順）。
type wireConst struct {
	decl   *ir.Model
	fields []constField
}

// constField は、リテラルの型のフィールド一つ: JSON のキー、値の JSON、その前にある Go の項目の数。
type constField struct {
	at         int
	key, value string
}

// wireUnions は、httpvocab が読み解いた、通信に出せる union（最初に現れた順）に、Go の型の名前を足して、g.unions に置く。
func (g *generator) wireUnions(unions []*httpvocab.Union) {
	for _, u := range unions {
		ns := g.declNS[u.Decl.Name]
		w := &wireUnion{decl: u.Decl}
		for _, a := range u.Arms {
			arm := wireArm{name: a.Name, keys: a.Keys}
			switch {
			case a.Literal != nil:
				// リテラルの型のアーム: 値を持たない、包む型（plugins/go/spec/go.hozo の Requirement.Types の「union」）
				arm.goName, arm.literal, arm.value = golang.TypeName(u.Decl.Name, ns)+golang.Capitalize(a.Name), true, httpvocab.LiteralJSON(a.Literal)
			case g.declNS[a.Model.Name] == ns:
				arm.goName = golang.TypeName(a.Model.Name, ns)
			default:
				arm.goName, arm.wrapped = golang.TypeName(u.Decl.Name, ns)+golang.Capitalize(a.Name), true
			}
			if a.TagValue != nil {
				arm.tag, arm.value = u.Tag, httpvocab.LiteralJSON(a.TagValue)
			}
			w.arms = append(w.arms, arm)
		}
		g.unions = append(g.unions, w)
	}
}

// wireConsts は、httpvocab が集めた、通信に出る、リテラルの型のフィールドを持つ model（最初に現れた順）を、g.consts に置く。
func (g *generator) wireConsts(models []*ir.Model) {
	for _, m := range models {
		c := &wireConst{decl: m}
		stored := 0
		for _, f := range m.Fields {
			if lt, ok := f.Type.(ir.LiteralType); ok {
				c.fields = append(c.fields, constField{at: stored, key: f.Name, value: httpvocab.LiteralJSON(lt.Literal)})
				continue
			}
			stored++
		}
		g.consts = append(g.consts, c)
	}
}

// rawString は、文字列 s の、Go の文字列リテラル: バッククォートを含まなければ、生の文字列リテラル。
func rawString(s string) string {
	if strings.Contains(s, "`") {
		return strconv.Quote(s)
	}
	return "`" + s + "`"
}

// wireScalar は、通信に出る、元が日時の核の型（datetime、date、time）の scalar 一つと、その元の核の型。
type wireScalar struct {
	decl *ir.Scalar
	core ir.CoreName
}

// codec は、補助の JSON の読み書きを、パッケージ runtime のもの（UnmarshalJSON、MarshalJSON）に替えるか（plugins/go-http/spec/go-http.hozo の Requirement.Output の「補助」の
// 「union の読み書き」）: 通信に出る型の中に、union か、リテラルの型のフィールドを持つ model か、元が日時の核の型の scalar があるとき。
func (g *generator) codec() bool {
	return len(g.unions) > 0 || len(g.consts) > 0 || len(g.scalars) > 0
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
		for _, p := range st.exception.Params {
			g.scalarsIn(p.Type, visited)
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
		case *ir.Scalar:
			if core, ok := g.timeCore(d); ok {
				g.scalars = append(g.scalars, wireScalar{decl: d, core: core})
			}
		case *ir.Union:
			for _, a := range d.Arms {
				g.scalarsIn(a.Type, visited)
			}
		case *ir.Model:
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
			return "", false
		case ir.RefType:
			next, ok := g.p.Lookup(x.Target).(*ir.Scalar)
			if !ok || seen[x.Target] {
				return "", false
			}
			seen[x.Target] = true
			base = next.Base
		default:
			return "", false
		}
	}
}

// withUnions は、補助 h の中の、encoding/json の読み書きを、基底の型の値の読み書き（パッケージ runtime の UnmarshalJSON、MarshalJSON。
// plugins/go/spec/go.hozo の Requirement.JSONTables）に替えたもの: union、リテラルの型のフィールド、元が日時の scalar を、読み書きできる。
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
