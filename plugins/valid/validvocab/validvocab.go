// Package validvocab は語彙 valid の言語非依存な読み解き・検査（VALID_REQ*）・リテラル検証を行う。
package validvocab

import (
	"fmt"
	"math"
	"regexp"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// Namespace は語彙 valid の名前空間。
const Namespace = "valid"

const (
	Min     = "valid.min"
	Max     = "valid.max"
	Length  = "valid.length"
	Pattern = "valid.pattern"
	Format  = "valid.format"
)

// 診断コード（VALID_REQ3〜VALID_REQ6）。
const (
	CodeTarget   = "VALID_REQ3" // 制約が、付けた先に合わない
	CodeArgument = "VALID_REQ4" // 制約の引数が、足りないか、先に合わない
	CodePattern  = "VALID_REQ5" // pattern の regex を、RE2 で解釈できない
	CodeFormat   = "VALID_REQ6" // format の name が、四つの形式のどれでもない
)

// NameCount は配列フィールドへの @valid.length の違反名。
const NameCount = "count"

var standard = map[string]bool{Min: true, Max: true, Length: true, Pattern: true, Format: true}

// Standard は decorator が valid の標準制約（min / max / length / pattern / format）か返す。
func Standard(decorator string) bool { return standard[decorator] }

// Applied は decorator が名前空間 valid 直下のデコレータ（`@valid.*`）か返す。
func Applied(decorator string) bool {
	name, ok := strings.CutPrefix(decorator, Namespace+".")
	return ok && name != "" && !strings.Contains(name, ".")
}

// formats は @valid.format が受け付ける形式名（VALID_REQ2）。
var formats = []string{"email", "uri", "uuid", "date-time"}

// Formats は @valid.format の有効な形式名一覧を返す（VALID_REQ2）。
func Formats() []string { return append([]string(nil), formats...) }

func knownFormat(name string) bool {
	for _, f := range formats {
		if f == name {
			return true
		}
	}
	return false
}

// Constraint は解析済みの標準制約 1 件。
type Constraint struct {
	Decorator, Name string
	Core            ir.CoreName
	// Bound は float 用の境界値、IntBound は int 用の非丸め整数境界値、BoundText は元の表記。
	Bound          float64
	IntBound       int64
	BoundText      string
	HasMin, HasMax bool
	Min, Max       int64
	Regex          string
	Format         string
	// Count は配列要素数に対する length 制約か。
	Count bool
}

type Problem struct{ Code, Message string }

// CoreOf は型 t の基底となる核型を返す（scalar 継承を辿る）。
func CoreOf(p *ir.Program, t ir.Type) (ir.CoreName, bool) {
	for depth := 0; depth < 64 && p != nil; depth++ {
		switch x := t.(type) {
		case ir.CoreType:
			return x.Name, true
		case ir.RefType:
			s, ok := ir.As[ir.Scalar](p.Lookup(x.Target))
			if !ok {
				return nil, false
			}
			t = s.Base
		default:
			return nil, false
		}
	}
	if c, ok := t.(ir.CoreType); ok {
		return c.Name, true
	}
	return nil, false
}

func unwrap(t ir.Type) ir.Type {
	for {
		switch x := t.(type) {
		case ir.OptionalType:
			t = x.Of
		case ir.CaseType:
			t = x.Of
		default:
			return t
		}
	}
}

// Scalar は scalar に付いた標準制約と誤りを返す（誤りのある制約は cons から除く）。
func Scalar(p *ir.Program, s *ir.Scalar) (cons []Constraint, problems []Problem) {
	core, ok := CoreOf(p, s.Base)
	subject := "scalar " + s.Name
	for i := range s.Decorators {
		app := &s.Decorators[i]
		if !Standard(app.Decorator) {
			continue
		}
		c, problem := parse(app, core, ok, subject)
		if problem != nil {
			problems = append(problems, *problem)
			continue
		}
		cons = append(cons, c)
	}
	return cons, problems
}

// Field はフィールドに付いた標準制約と誤りを返す（配列への length は Count=true, Name="count"）。
func Field(p *ir.Program, m *ir.Model, f *ir.Field) (cons []Constraint, problems []Problem) {
	subject := fmt.Sprintf("model %s のフィールド %s", m.Name, f.Name)
	value := unwrap(f.Type)
	core, ok := CoreOf(p, value)
	for i := range f.Decorators {
		app := &f.Decorators[i]
		if !Standard(app.Decorator) {
			continue
		}
		if _, isArray := value.(ir.ArrayType); isArray {
			if app.Decorator != Length {
				problems = append(problems, Problem{CodeTarget, fmt.Sprintf("@%s が、配列（%s）に付いている（配列のフィールドに付けられるのは @%s だけで、要素の数に掛かる。要素に掛けるなら、要素の型に付ける）", app.Decorator, subject, Length)})
				continue
			}
			c, problem := parse(app, ir.CoreString, true, subject)
			if problem != nil {
				problems = append(problems, *problem)
				continue
			}
			c.Count, c.Name, c.Core = true, NameCount, nil
			cons = append(cons, c)
			continue
		}
		if p != nil && p.IndexOf(value) != nil {
			problems = append(problems, Problem{CodeTarget, fmt.Sprintf("@%s が、インデックスの model そのもの（%s）に付いている（制約を付けられるのは、値の型）", app.Decorator, subject)})
			continue
		}
		c, problem := parse(app, core, ok, subject)
		if problem != nil {
			problems = append(problems, *problem)
			continue
		}
		cons = append(cons, c)
	}
	return cons, problems
}

// parse は標準制約 1 件を解析・検証する（VALID_REQ3〜VALID_REQ6）。
func parse(app *ir.Application, core ir.CoreName, coreOK bool, subject string) (Constraint, *Problem) {
	c := Constraint{Decorator: app.Decorator, Name: short(app.Decorator), Core: core}
	at := "@" + app.Decorator
	base := "核の型を元に持たない"
	if coreOK {
		base = "元の型が " + ir.Text(core)
	}
	wantString := func() *Problem {
		if coreOK && core == ir.CoreString {
			return nil
		}
		return &Problem{CodeTarget, fmt.Sprintf("%s は、元の型が string の位置にだけ付けられるが、%s は%s", at, subject, base)}
	}
	switch app.Decorator {
	case Min, Max:
		if !coreOK || core != ir.CoreInt && core != ir.CoreFloat {
			return c, &Problem{CodeTarget, fmt.Sprintf("%s は、元の型が int か float の位置にだけ付けられるが、%s は%s", at, subject, base)}
		}
		lit, ok := argLiteral(app, "value")
		if !ok {
			return c, &Problem{CodeArgument, fmt.Sprintf("%s の引数 value が、数のリテラルでない", at)}
		}
		c.BoundText = literalText(lit)
		notInt := func() *Problem {
			return &Problem{CodeArgument, fmt.Sprintf("%s の value %s は整数でないので、元の型が int の %s には付けられない", at, c.BoundText, subject)}
		}
		switch v := lit.(type) {
		case ir.IntLiteral:
			if core == ir.CoreInt {
				c.IntBound = v.Value
			} else {
				c.Bound = float64(v.Value)
			}
		case ir.FloatLiteral:
			if core != ir.CoreInt {
				c.Bound = v.Value
				break
			}
			// int64 に収まる整数の小数: [-2^63, 2^63)
			if v.Value != math.Trunc(v.Value) || v.Value < -(1<<63) || v.Value >= 1<<63 {
				return c, notInt()
			}
			c.IntBound = int64(v.Value)
		default:
			return c, &Problem{CodeArgument, fmt.Sprintf("%s の引数 value が、数のリテラルでない", at)}
		}
	case Length:
		if p := wantString(); p != nil {
			return c, p
		}
		if lit, ok := argLiteral(app, "min"); ok {
			v, isInt := lit.(ir.IntLiteral)
			if !isInt {
				return c, &Problem{CodeArgument, fmt.Sprintf("%s の引数 min が、整数のリテラルでない", at)}
			}
			c.HasMin, c.Min = true, v.Value
		}
		if lit, ok := argLiteral(app, "max"); ok {
			v, isInt := lit.(ir.IntLiteral)
			if !isInt {
				return c, &Problem{CodeArgument, fmt.Sprintf("%s の引数 max が、整数のリテラルでない", at)}
			}
			c.HasMax, c.Max = true, v.Value
		}
		if !c.HasMin && !c.HasMax {
			return c, &Problem{CodeArgument, fmt.Sprintf("%s に、min も max もない（%s）", at, subject)}
		}
	case Pattern:
		if p := wantString(); p != nil {
			return c, p
		}
		lit, _ := argLiteral(app, "regex")
		s, ok := lit.(ir.StringLiteral)
		if !ok {
			return c, &Problem{CodeArgument, fmt.Sprintf("%s の引数 regex が、文字列のリテラルでない", at)}
		}
		if _, err := regexp.Compile(s.Value); err != nil {
			return c, &Problem{CodePattern, fmt.Sprintf("%s の正規表現 %s を、RE2 で解釈できない（%s）: %v", at, strconv.Quote(s.Value), subject, err)}
		}
		c.Regex = s.Value
	case Format:
		if p := wantString(); p != nil {
			return c, p
		}
		lit, _ := argLiteral(app, "name")
		s, ok := lit.(ir.StringLiteral)
		if !ok {
			return c, &Problem{CodeArgument, fmt.Sprintf("%s の引数 name が、文字列のリテラルでない", at)}
		}
		if !knownFormat(s.Value) {
			return c, &Problem{CodeFormat, fmt.Sprintf("%s の名前 %s を知らない（%s。知っているのは %s）", at, strconv.Quote(s.Value), subject, strings.Join(formats, " / "))}
		}
		c.Format = s.Value
	}
	return c, nil
}

// Check は全名前空間の scalar と model フィールドの標準制約診断（VALID_REQ*）を重複なしで返す。
func Check(p *ir.Program) []plugin.Diagnostic {
	if p == nil {
		return nil
	}
	var out []plugin.Diagnostic
	seen := map[[3]string]bool{}
	add := func(at string, problems []Problem) {
		for _, x := range problems {
			d := plugin.Diagnostic{Code: x.Code, At: ir.Opt(at), Message: x.Message}
			if k := sdk.DiagnosticKey(d); !seen[k] {
				seen[k] = true
				out = append(out, d)
			}
		}
	}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			switch x := d.(type) {
			case ir.Scalar:
				_, problems := Scalar(p, &x)
				add(x.Name, problems)
			case ir.Model:
				for j := range x.Fields {
					_, problems := Field(p, &x, &x.Fields[j])
					add(x.Name, problems)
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

func literalText(l ir.Literal) string {
	switch x := l.(type) {
	case ir.StringLiteral:
		return strconv.Quote(x.Value)
	case ir.IntLiteral:
		return strconv.FormatInt(x.Value, 10)
	case ir.FloatLiteral:
		s := strconv.FormatFloat(x.Value, 'g', -1, 64)
		if !strings.ContainsAny(s, ".e") {
			s += ".0"
		}
		return s
	case ir.BooleanLiteral:
		return strconv.FormatBool(x.Value)
	case ir.DurationLiteral:
		return x.Duration().String()
	}
	return "?"
}

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}
