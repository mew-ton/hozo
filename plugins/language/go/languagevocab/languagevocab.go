// Package languagevocab は union が JSON から判別可能かの判定とアーム判別情報（タグまたは固有キー）を提供する。
package languagevocab

import (
	"encoding/json"
	"fmt"
	"math/big"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Union は JSON から判別可能な union とその判別方式。
type Union struct {
	Decl *ir.Union
	Arms []Arm
	// Tag は全 model アームが共有する固有リテラルフィールド名（タグなしなら ""）。
	Tag string
}

type Arm struct {
	Name    string
	Model   *ir.Model
	Literal ir.Literal
	// Keys は他モデルアームに存在しない必須フィールド名（タグありまたはリテラルアームでは空）。
	Keys     []string
	TagValue ir.Literal
}

// Analyze は union u が JSON から判別可能なら判別情報を、不可なら nil と理由を返す。
func Analyze(p *ir.Program, u *ir.Union) (*Union, string) {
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
	for i := range u.Arms {
		for j := i + 1; j < len(u.Arms); j++ {
			if lits[i] != nil && lits[j] != nil && SameJSON(lits[i], lits[j]) {
				problem := fmt.Sprintf("アーム %s と、アーム %s の、リテラルの型の JSON の値が、同じ（%s）", u.Arms[i].Name, u.Arms[j].Name, LiteralJSON(lits[i]))
				return nil, problem
			}
		}
	}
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

// tagOf は全 model アームが持ち JSON 値が互いに異なる最初のリテラルフィールド名を返す。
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

// HasJSON は型 t の値を JSON にできるか返す。
func HasJSON(p *ir.Program, t ir.Type) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return HasJSON(p, x.Of)
	case ir.ArrayType:
		return HasJSON(p, x.Of)
	case ir.RefType:
		s, ok := ir.As[ir.Scalar](p.Lookup(x.Target))
		return !ok || s.Ambient == nil || !*s.Ambient
	}
	return true
}

// LiteralJSON はリテラル lit の JSON 表記を返す。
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

// SameJSON は二つのリテラルの JSON 値が等しいか返す（整数 1 と小数 1.0 は同値）。
func SameJSON(a, b ir.Literal) bool {
	if x := number(a); x != nil {
		y := number(b)
		return y != nil && x.Cmp(y) == 0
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

// number は数のリテラルの値を返す（数でなければ nil）。2^53 を超える整数を丸めないよう有理数で持つ。
func number(l ir.Literal) *big.Rat {
	switch x := l.(type) {
	case ir.IntLiteral:
		return new(big.Rat).SetInt64(x.Value)
	case ir.FloatLiteral:
		return new(big.Rat).SetFloat64(x.Value)
	case ir.DurationLiteral:
		return new(big.Rat).SetInt64(int64(x.Duration()))
	}
	return nil
}
