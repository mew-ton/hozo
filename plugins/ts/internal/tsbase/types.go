package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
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

var coreCodecs = map[ir.CoreName]string{
	ir.CoreNameString{}:   "string",
	ir.CoreNameBoolean{}:  "boolean",
	ir.CoreNameInt{}:      "int",
	ir.CoreNameFloat{}:    "float",
	ir.CoreNameUnknown{}:  "unknown",
	ir.CoreNameDatetime{}: "datetime",
	ir.CoreNameDuration{}: "duration",
	ir.CoreNameDate{}:     "date",
	ir.CoreNameTime{}:     "time",
}

func (e *emitter) coreType(n ir.CoreName) string {
	if d, ok := dateTypes[n]; ok {
		if e.target == tslang.Browser {
			return d[1]
		}
		return d[0]
	}
	return coreTypes[n]
}

func (e *emitter) coreCodec(n ir.CoreName) string {
	if _, date := dateTypes[n]; date && e.target == tslang.Browser {
		return "$rt.temporal." + coreCodecs[n]
	}
	return "$rt." + coreCodecs[n]
}

// tsType は、t の TypeScript の型（TS_REQ6）。at は、メッセージに出す、使う側の FQN。
func (e *emitter) tsType(t ir.Type, at string) string {
	switch x := t.(type) {
	case ir.CoreType:
		return e.coreType(x.Name)
	case ir.RefType:
		return e.ref(x.Target, at)
	case ir.OptionalType:
		return e.tsType(x.Of, at) + " | undefined"
	case ir.ArrayType:
		inner := e.tsType(x.Of, at)
		if _, optional := x.Of.(ir.OptionalType); optional {
			inner = "(" + inner + ")"
		}
		return inner + "[]"
	case ir.CaseType:
		return e.tsType(x.Of, at)
	case ir.LiteralType:
		return literal(x.Literal)
	}
	e.errorf(codeInternal, at, "まだ実装していない: 型 %s（%s）", ir.Text(t), at)
	return "never"
}

// codec は、t の型の形を言う定数の式（TS_REQ7）。
func (e *emitter) codec(t ir.Type, at string) string {
	switch x := t.(type) {
	case ir.CoreType:
		return e.coreCodec(x.Name)
	case ir.RefType:
		return e.ref(x.Target, at)
	case ir.OptionalType:
		return "$rt.optional(" + e.codec(x.Of, at) + ")"
	case ir.ArrayType:
		return "$rt.array(" + e.codec(x.Of, at) + ")"
	case ir.CaseType:
		return e.codec(x.Of, at)
	case ir.LiteralType:
		return "$rt.literal(" + literal(x.Literal) + ")"
	}
	e.errorf(codeInternal, at, "まだ実装していない: 型 %s（%s）", ir.Text(t), at)
	return "$rt.unknown"
}

// literal は、リテラルの、TypeScript の書き方（型と値で同じ）。
func literal(l ir.Literal) string {
	switch x := l.(type) {
	case ir.StringLiteral:
		return tslang.String(x.Value)
	case ir.IntLiteral:
		return strconv.FormatInt(x.Value, 10)
	}
	return languagevocab.LiteralJSON(l)
}

// ref は、宣言 fqn を引く名前: N の宣言は、その名前。別の名前空間 M の宣言は $<M>.<名前> で、M の import を足す（TS_REQ2）。
func (e *emitter) ref(fqn, at string) string {
	return e.derivedRef(fqn, func(name string) string { return name }, at)
}

// derivedRef は、宣言 fqn の TypeScript の名前から derive で作った名前を、ref と同じに引く。
func (e *emitter) derivedRef(fqn string, derive func(string) string, at string) string {
	ns, known := e.declNS[fqn]
	if !known {
		e.errorf(codeInternal, at, "%s が使う型 %s の宣言がない", at, fqn)
		return "never"
	}
	name := derive(tslang.DeclName(fqn, ns))
	if ns == e.ns.Name && e.qualify {
		e.imports[ns] = "./" + strings.TrimSuffix(tslang.TypesFile, ".ts") + ".js"
		return tslang.Alias(ns) + "." + name
	}
	if ns == e.ns.Name {
		if e.local != nil {
			e.local[name] = true
		}
		return name
	}
	if ir.Base(e.p.Lookup(fqn)).Project != nil {
		e.notYet(at, "別のプロジェクトから読んだ型 "+fqn+" を使う型")
		return name
	}
	if _, done := e.imports[ns]; !done {
		e.imports[ns] = e.importPath(ns, at)
	}
	return tslang.Alias(ns) + "." + name
}

// importPath は、名前空間 m の types.ts を引く相対パス。定義元の単位の対象が、U から使えなければ TS_REQ9。
func (e *emitter) importPath(m, at string) string {
	home, err := tslang.HomeOf(e.view, m)
	if err != nil {
		e.errorf(codeInternal, at, "%s が使う名前空間 %s の型の置き場を求められない: %v（CFG_REQ15 が通したはずのもの）", at, m, err)
		return ""
	}
	target, _, err := tslang.TargetOf(home.Config)
	if err != nil {
		e.crash = err
		return ""
	}
	if !tslang.Uses(e.target, target) {
		e.errorf(codeTarget, "", "%d 番目の [[emit]]（対象 %s）の名前空間 %s が、名前空間 %s の型を使うが、その定義元の %d 番目の [[emit]] の対象は %s。対象ごとに、単位を分ける",
			int(e.view.Config.Index), e.target.Describe(), e.ns.Name, m, int(home.Config.Index), target.Describe())
	}
	return tslang.Import(e.view.Config.Dir, home.Dir)
}

// ambientRef は、ambient の値 fqn を引く名前: 宣言した名前空間の ambient.ts の値で、その import を足す（TS_REQ15）。
func (e *emitter) ambientRef(fqn string) string {
	ns := e.declNS[fqn]
	alias := tslang.Alias(ns) + "$$ambient"
	if _, done := e.ambients[ns]; !done {
		path := "./ambient.js"
		if ns != e.ns.Name {
			path = strings.TrimSuffix(e.importPath(ns, fqn), strings.TrimSuffix(tslang.TypesFile, ".ts")+".js") + "ambient.js"
		}
		e.ambients[ns] = path
	}
	return alias + "." + tslang.DeclName(fqn, ns)
}
