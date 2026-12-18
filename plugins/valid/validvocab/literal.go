package validvocab

import (
	"regexp"
	"strings"
	"unicode/utf8"

	"github.com/mew-ton/hozo/plugins/go/runtime"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Mismatch はリテラルが満たさなかった制約 1 件。
type Mismatch struct {
	Decorator string
	Text      string
	// Scalar は scalar 由来の制約ならその FQN、フィールド直接なら ""。
	Scalar string
}

// CheckLiteral はリテラル lit がフィールドと継承元 scalar 群の標準制約を満たすか検査する。
// 型適合は呼び出し側で確認する前提とし、非適用制約・不正正規表現（VALID_REQ3 / VALID_REQ5）・非標準制約は違反としない。
func CheckLiteral(p *ir.Program, field *ir.Field, lit ir.Literal) []Mismatch {
	if field == nil || lit == nil {
		return nil
	}
	var out []Mismatch
	check := func(decorators []ir.Application, scalar string) {
		for i := range decorators {
			app := &decorators[i]
			if Standard(app.Decorator) && !satisfies(app, lit) {
				out = append(out, Mismatch{Decorator: app.Decorator, Text: describe(app), Scalar: scalar})
			}
		}
	}
	// 親 scalar から順に検査するため継承鎖を積む
	var chain []*ir.Scalar
	t := field.Type
	if o, ok := t.(ir.OptionalType); ok {
		t = o.Of
	}
	seen := map[string]bool{}
	for p != nil {
		r, ok := t.(ir.RefType)
		if !ok || seen[r.Target] {
			break
		}
		seen[r.Target] = true
		s, ok := ir.As[ir.Scalar](p.Lookup(r.Target))
		if !ok {
			break
		}
		chain = append(chain, s)
		t = s.Base
	}
	for i := len(chain) - 1; i >= 0; i-- {
		check(chain[i].Decorators, chain[i].Name)
	}
	check(field.Decorators, "")
	return out
}

func satisfies(app *ir.Application, lit ir.Literal) bool {
	switch app.Decorator {
	case Min, Max:
		bound, ok := argLiteral(app, "value")
		if !ok {
			return true
		}
		cmp, ok := compare(lit, bound)
		if !ok {
			return true
		}
		if app.Decorator == Min {
			return cmp >= 0
		}
		return cmp <= 0
	case Length:
		s, ok := lit.(ir.StringLiteral)
		if !ok {
			return true
		}
		l := int64(utf8.RuneCountInString(s.Value))
		if lo, ok := argLiteral(app, "min"); ok {
			if v, isInt := lo.(ir.IntLiteral); isInt && l < v.Value {
				return false
			}
		}
		if hi, ok := argLiteral(app, "max"); ok {
			if v, isInt := hi.(ir.IntLiteral); isInt && l > v.Value {
				return false
			}
		}
		return true
	case Pattern:
		s, ok := lit.(ir.StringLiteral)
		regex, _ := argLiteral(app, "regex")
		r, isString := regex.(ir.StringLiteral)
		if !ok || !isString {
			return true
		}
		re, err := regexp.Compile(r.Value)
		return err != nil || re.MatchString(s.Value)
	case Format:
		s, ok := lit.(ir.StringLiteral)
		name, _ := argLiteral(app, "name")
		n, isString := name.(ir.StringLiteral)
		if !ok || !isString {
			return true
		}
		return runtime.CheckFormat(n.Value, s.Value)
	}
	return true
}

// compare は数値リテラルを比較する（整数同士は 2^53 超の丸めを避けるため int64 のまま比較する）。
func compare(a, b ir.Literal) (int, bool) {
	ai, aInt := a.(ir.IntLiteral)
	bi, bInt := b.(ir.IntLiteral)
	if aInt && bInt {
		switch {
		case ai.Value < bi.Value:
			return -1, true
		case ai.Value > bi.Value:
			return 1, true
		}
		return 0, true
	}
	af, aOK := number(a)
	bf, bOK := number(b)
	if !aOK || !bOK {
		return 0, false
	}
	switch {
	case af < bf:
		return -1, true
	case af > bf:
		return 1, true
	}
	return 0, true
}

func number(l ir.Literal) (float64, bool) {
	switch x := l.(type) {
	case ir.IntLiteral:
		return float64(x.Value), true
	case ir.FloatLiteral:
		return x.Value, true
	}
	return 0, false
}

func describe(app *ir.Application) string {
	var args []string
	for _, a := range app.Args {
		l, ok := a.Value.(ir.LiteralValue)
		if !ok || l.Literal == nil {
			continue
		}
		text := literalText(l.Literal)
		if app.Decorator == Length {
			text = a.Param + ": " + text
		}
		args = append(args, text)
	}
	return "@" + app.Decorator + "(" + strings.Join(args, ", ") + ")"
}
