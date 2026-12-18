package govalid

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// valid 標準制約から Go の違反条件式を生成する（GOVALID_REQ5）。

type constraint struct {
	validvocab.Constraint
	// variable は pattern 正規表現用のパッケージ変数名。
	variable string
}

func wrap(cons []validvocab.Constraint) []constraint {
	out := make([]constraint, len(cons))
	for i := range cons {
		out[i] = constraint{Constraint: cons[i]}
	}
	return out
}

// condition は value が制約 c に違反する Go 条件式を返す（length は `l := ...; ...` 形式: GOVALID_REQ5）。
func (c constraint) condition(value string, f *file) string {
	switch c.Decorator {
	case validvocab.Min, validvocab.Max:
		cmp := "<"
		if c.Decorator == validvocab.Max {
			cmp = ">"
		}
		if c.Core == ir.CoreInt {
			return fmt.Sprintf("int64(%s) %s %d", value, cmp, c.IntBound)
		}
		return fmt.Sprintf("float64(%s) %s %s", value, cmp, c.BoundText)
	case validvocab.Length:
		var cmps []string
		if c.HasMin {
			cmps = append(cmps, fmt.Sprintf("l < %d", c.Min))
		}
		if c.HasMax {
			cmps = append(cmps, fmt.Sprintf("l > %d", c.Max))
		}
		if c.Count {
			return fmt.Sprintf("l := len(%s); %s", value, strings.Join(cmps, " || "))
		}
		return fmt.Sprintf("l := %s.RuneCountInString(string(%s)); %s", f.im.Add("unicode/utf8", "utf8"), value, strings.Join(cmps, " || "))
	case validvocab.Pattern:
		return fmt.Sprintf("!%s.MatchString(string(%s))", c.variable, value)
	case validvocab.Format:
		return fmt.Sprintf("!%s.CheckFormat(%s, string(%s))", f.runtime(), strconv.Quote(c.Format), value)
	}
	return "false"
}
