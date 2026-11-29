// Package languagevocab は、言語の基底への約束（plugins/language/spec/language.hozo の language.contracts.Base）の、言語に依らない
// 読み解き: union が、JSON から読めるか（Base.UnionJSON の三つの条件）と、読むときの、アームの見分け方（印か、決め手）。
// 言語の基底（Go は plugins/go）と、JSON の形に乗るトランスパイラと語彙のプラグイン（http）が、共有する。
package languagevocab

import (
	"encoding/json"
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Union は、JSON から読める union（plugins/language/spec/language.hozo の Base.UnionJSON）一つ。
type Union struct {
	Decl *ir.Union
	Arms []Arm
	// Tag は、印のキー: model のアームの、すべてが持つ、同じ名前の、リテラルの型のフィールドで、値が、アームごとに違うもの。
	// 印を持たなければ ""（model のアームは、決め手で見分ける）。
	Tag string
}

// Arm は、JSON から読める union のアーム一つ。
type Arm struct {
	Name string
	// Model は、アームの型の model（フィールドを持つ）。リテラルの型のアームなら nil。
	Model *ir.Model
	// Literal は、リテラルの型のアームの、そのリテラル。model のアームなら nil。
	Literal ir.Literal
	// Keys は、決め手: そのアームの model の、省略可能でないフィールドのうち、ほかのどの model のアームの、どのフィールドとも、
	// 名前が違うもの。印を持つ union と、リテラルの型のアームでは、空。
	Keys []string
	// TagValue は、印を持つ union の、model のアームの、印の値。
	TagValue ir.Literal
}

// Analyze は、union u が、JSON から読めるかを調べる（Base.UnionJSON の三つの条件）。読めるなら、アームの見分け方。読めないなら、
// nil と、その理由。
func Analyze(p *ir.Program, u *ir.Union) (*Union, string) {
	// 1: アームの型は、フィールドを持つ model か、リテラルの型
	models := make([]*ir.Model, len(u.Arms))
	lits := make([]ir.Literal, len(u.Arms))
	for i, a := range u.Arms {
		switch x := a.Type.(type) {
		case ir.LiteralType:
			lits[i] = x.Literal
		case ir.RefType:
			if m, isModel := ir.As[ir.Model](p.Lookup(x.Target)); isModel && m.Index == nil {
				models[i] = m
			}
		}
		if models[i] == nil && lits[i] == nil {
			problem := fmt.Sprintf("アーム %s の型 %s が、フィールドを持つ model でも、リテラルの型でもない", a.Name, ir.Text(a.Type))
			return nil, problem
		}
	}
	// 2: リテラルの型のアームどうしは、JSON の値が違う
	for i := range u.Arms {
		for j := i + 1; j < len(u.Arms); j++ {
			if lits[i] != nil && lits[j] != nil && SameJSON(lits[i], lits[j]) {
				problem := fmt.Sprintf("アーム %s と、アーム %s の、リテラルの型の JSON の値が、同じ（%s）", u.Arms[i].Name, u.Arms[j].Name, LiteralJSON(lits[i]))
				return nil, problem
			}
		}
	}
	// 3: model のアームは、印か、決め手で見分ける
	ok := &Union{Decl: u, Tag: tagOf(models)}
	for i, a := range u.Arms {
		arm := Arm{Name: a.Name, Model: models[i], Literal: lits[i]}
		switch {
		case models[i] == nil:
		case ok.Tag != "":
			arm.TagValue = literalField(models[i], ok.Tag)
		default:
			others := map[string]bool{}
			for j := range models {
				if j != i && models[j] != nil {
					for _, f := range models[j].Fields {
						others[f.Name] = true
					}
				}
			}
			for _, f := range models[i].Fields {
				if _, optional := f.Type.(ir.OptionalType); !optional && !others[f.Name] {
					arm.Keys = append(arm.Keys, f.Name)
				}
			}
			if len(arm.Keys) == 0 {
				problem := fmt.Sprintf("アーム %s（%s）に、印も、そのアームだけが持つ、省略可能でないフィールドもない", a.Name, models[i].Name)
				return nil, problem
			}
		}
		ok.Arms = append(ok.Arms, arm)
	}
	return ok, ""
}

// literalField は、model m のフィールド name の型が、リテラルの型そのものなら、そのリテラル。そうでなければ nil。
func literalField(m *ir.Model, name string) ir.Literal {
	for _, f := range m.Fields {
		if f.Name == name {
			if lt, ok := f.Type.(ir.LiteralType); ok {
				return lt.Literal
			}
		}
	}
	return nil
}

// tagOf は、model のアーム（models の、nil でないもの）の印（plugins/language/spec/language.hozo の Base.UnionJSON）: すべてが持つ、同じ名前の、
// リテラルの型のフィールドで、JSON の値が、アームごとに違うもの。最初の model の、フィールドの順で、最初のもの。なければ ""。
func tagOf(models []*ir.Model) string {
	var arms []*ir.Model
	for _, m := range models {
		if m != nil {
			arms = append(arms, m)
		}
	}
	if len(arms) == 0 {
		return ""
	}
	for _, f := range arms[0].Fields {
		values := make([]ir.Literal, len(arms))
		distinct := true
		for i, m := range arms {
			if values[i] = literalField(m, f.Name); values[i] == nil {
				distinct = false
				break
			}
			for j := 0; j < i; j++ {
				if SameJSON(values[j], values[i]) {
					distinct = false
				}
			}
		}
		if distinct {
			return f.Name
		}
	}
	return ""
}

// LiteralJSON は、リテラル lit の JSON（plugins/language/spec/language.hozo の Base.JSON の表の、リテラルの型の行）。
func LiteralJSON(lit ir.Literal) string {
	var v any
	switch x := lit.(type) {
	case ir.StringLiteral:
		v = x.Value
	case ir.IntLiteral:
		v = x.Value
	case ir.FloatLiteral:
		v = x.Value
	case ir.BooleanLiteral:
		v = x.Value
	case ir.DurationLiteral:
		v = int64(x.Duration())
	}
	data, err := json.Marshal(v)
	if err != nil {
		return "null"
	}
	return string(data)
}

// SameJSON は、二つのリテラルの JSON が、同じ値か（数は、数として比べる: 整数の 1 と、小数の 1.0 は、同じ）。
func SameJSON(a, b ir.Literal) bool {
	num := func(l ir.Literal) (float64, bool) {
		switch x := l.(type) {
		case ir.IntLiteral:
			return float64(x.Value), true
		case ir.FloatLiteral:
			return x.Value, true
		case ir.DurationLiteral:
			return float64(x.Duration()), true
		}
		return 0, false
	}
	if x, ok := num(a); ok {
		y, isNum := num(b)
		return isNum && x == y
	}
	switch x := a.(type) {
	case ir.StringLiteral:
		y, ok := b.(ir.StringLiteral)
		return ok && x.Value == y.Value
	case ir.BooleanLiteral:
		y, ok := b.(ir.BooleanLiteral)
		return ok && x.Value == y.Value
	}
	return false
}
