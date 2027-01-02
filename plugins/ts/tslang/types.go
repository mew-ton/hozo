package tslang

import (
	"strconv"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
)

// coreTypes は、コア型の TypeScript の型（TS_REQ6）。日時の四つは、対象で変わる（dateTypes）。
var coreTypes = map[ir.CoreName]string{
	ir.CoreNameString{}:  "string",
	ir.CoreNameBoolean{}: "boolean",
	ir.CoreNameInt{}:     "number",
	ir.CoreNameFloat{}:   "number",
	ir.CoreNameUnknown{}: "$rt.Unknown",
}

var dateTypes = map[ir.CoreName][2]string{
	ir.CoreNameDatetime{}: {"$rt.DateTime", "$rt.Temporal.ZonedDateTime"},
	ir.CoreNameDuration{}: {"$rt.Duration", "$rt.Temporal.Duration"},
	ir.CoreNameDate{}:     {"$rt.Date", "$rt.Temporal.PlainDate"},
	ir.CoreNameTime{}:     {"$rt.Time", "$rt.Temporal.PlainTime"},
}

// IsDate は、n が、対象で型の変わる日時のコア型か。
func IsDate(n ir.CoreName) bool {
	_, ok := dateTypes[n]
	return ok
}

// CoreType は、コア型 n の、対象 target での TypeScript の型（TS_REQ6）。
func CoreType(n ir.CoreName, target Target) string {
	if d, ok := dateTypes[n]; ok {
		if target == Browser {
			return d[1]
		}
		return d[0]
	}
	return coreTypes[n]
}

// Type は、t の TypeScript の型（TS_REQ6）。ref は、宣言の FQN を引く名前。書き方のない型なら、ok は false。
func Type(t ir.Type, target Target, ref func(fqn string) string) (string, bool) {
	switch x := t.(type) {
	case ir.CoreType:
		return CoreType(x.Name, target), true
	case ir.RefType:
		return ref(x.Target), true
	case ir.OptionalType:
		s, ok := Type(x.Of, target, ref)
		return s + " | undefined", ok
	case ir.ArrayType:
		inner, ok := Type(x.Of, target, ref)
		if _, optional := x.Of.(ir.OptionalType); optional {
			inner = "(" + inner + ")"
		}
		return inner + "[]", ok
	case ir.CaseType:
		return Type(x.Of, target, ref)
	case ir.LiteralType:
		return Literal(x.Literal), true
	}
	return "never", false
}

// Result は、op の戻り値の型 t の TypeScript の型: 返さなければ void。
func Result(t ir.Type, target Target, ref func(fqn string) string) (string, bool) {
	switch t.(type) {
	case nil:
		return "void", true
	case ir.NeverType:
		return "never", true
	}
	return Type(t, target, ref)
}

// Literal は、リテラルの、TypeScript の書き方（型と値で同じ）。
func Literal(l ir.Literal) string {
	switch x := l.(type) {
	case ir.StringLiteral:
		return String(x.Value)
	case ir.IntLiteral:
		return strconv.FormatInt(x.Value, 10)
	}
	return languagevocab.LiteralJSON(l)
}
