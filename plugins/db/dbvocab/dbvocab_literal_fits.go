package dbvocab

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// literalFits は @db.where リテラルが列の型（scalar は元核型、optional は外す）に渡せるか返す。
func (r *Reading) literalFits(lit ir.Literal, c *Column) bool {
	class := r.columnClass(c)
	switch lit.(type) {
	case ir.StringLiteral:
		return class == "string"
	case ir.IntLiteral:
		return class == "int" || class == "float"
	case ir.FloatLiteral:
		return class == "float"
	case ir.BooleanLiteral:
		return class == "boolean"
	}
	return false
}

func (r *Reading) columnClass(c *Column) string {
	inner := c.Type
	if o, ok := inner.(ir.OptionalType); ok {
		inner = o.Of
	}
	return ClassOf(r.p, inner)
}

func (r *Reading) literalHint(c *Column) string {
	switch r.columnClass(c) {
	case "string":
		return "渡せるのは文字列のリテラル"
	case "int":
		return "渡せるのは整数のリテラル"
	case "float":
		return "渡せるのは整数か小数のリテラル"
	case "boolean":
		return "渡せるのは true か false"
	}
	return "この型の列に渡せるリテラルはない"
}

// LiteralText はリテラルの hozo 表記を返す（小数は常に小数点付き）。
func LiteralText(lit ir.Literal) string {
	switch l := lit.(type) {
	case ir.StringLiteral:
		var b strings.Builder
		b.WriteByte('"')
		for _, r := range l.Value {
			switch {
			case r == '"' || r == '\\':
				b.WriteByte('\\')
				b.WriteRune(r)
			case r == '\n':
				b.WriteString(`\n`)
			case r == '\t':
				b.WriteString(`\t`)
			case r == '\r':
				b.WriteString(`\r`)
			case r < 0x20 || r == 0x7f || r == 0x2028 || r == 0x2029:
				b.WriteString(`\u{` + strconv.FormatInt(int64(r), 16) + `}`)
			default:
				b.WriteRune(r)
			}
		}
		b.WriteByte('"')
		return b.String()
	case ir.IntLiteral:
		return strconv.FormatInt(l.Value, 10)
	case ir.FloatLiteral:
		s := strconv.FormatFloat(l.Value, 'f', -1, 64)
		if !strings.Contains(s, ".") {
			s += ".0"
		}
		return s
	case ir.BooleanLiteral:
		return strconv.FormatBool(l.Value)
	case ir.DurationLiteral:
		return l.Duration().String()
	}
	return "?"
}

// effects は db デコレータ付き効果を検証する。
func (r *Reading) effects(ns *ir.Namespace) {
	for _, d := range ns.Decls {
		decl, ok := ir.As[ir.Effect](d)
		if !ok {
			continue
		}
		apps := applications(decl.Decorators, Insert, Update, Delete)
		fqn := decl.Name
		conflicts := applications(decl.Decorators, Conflict)
		if len(conflicts) > 0 && len(applications(decl.Decorators, Insert, Update)) == 0 {
			r.errorf(CodeConflictOn, fqn, "効果 %s の @db.conflict は、@db.insert か @db.update と一緒に付ける（一意の制約に当たりうるのは、行を足す文と、書き換える文だけ）", fqn)
			continue
		}
		if len(apps) == 0 {
			continue
		}
		if len(apps) > 1 {
			r.errorf(CodeEffect, fqn, "効果 %s が、効果のデコレータを二つ以上持つ（%s。@db.insert / @db.update / @db.delete のうち、高々一つ）", fqn, decoratorNames(apps))
			continue
		}
		x := &EffectDecl{Decl: decl, Kind: apps[0].Decorator}
		r.Effects[fqn] = x
		before := len(r.Errors)
		what := "効果 " + fqn
		r.conflict(x, conflicts)

		target, builtin := decl.Target.(ir.BuiltinTarget)
		if !builtin {
			r.errorf(CodeTarget, fqn, "効果 %s の @%s が、効果の宛先と合わない: 宛先が、分類の遷移（どの表に何をするかが、宣言から決まらない。この効果は、デコレータを付けずに、人が書く）", fqn, x.Kind)
			continue
		}
		want := map[string]ir.Operation{Insert: ir.OpPost, Update: ir.OpPut, Delete: ir.OpDelete}[x.Kind]
		if target.Operation != want {
			r.errorf(CodeTarget, fqn, "効果 %s の @%s が、効果の宛先 %s.%s の操作と合わない（@%s は %s）", fqn, x.Kind, target.State, target.Operation, x.Kind, want)
		}
		x.Table = r.tableOf(target.State, what+" の宛先の状態", fqn)
		if x.Table == nil {
			continue
		}
		m := x.Table.Model

		switch x.Kind {
		case Delete:
			if len(decl.Params) == 0 {
				r.errorf(CodeDeleteAll, fqn, "効果 %s（@db.delete）が、引数を一つも持たない（すべての行を消す形は、まだ決めていない。消す行を、引数の名前の列で選ぶ）", fqn)
			}
			x.Conds = r.paramConditions(x.Table, decl.Params, what, fqn)
		default:
			if len(decl.Params) != 1 || !ir.TypeEqual(uncase(decl.Params[0].Type), ir.Ref(m.Decl.Name)) {
				r.errorf(CodeParams, fqn, "効果 %s の引数（%s）が、@%s の受け取るもの（表 %s の model %s の行一つ）でない", fqn, paramsDisplay(decl.Params), x.Kind, x.Table.State.Name, m.Decl.Name)
			}
		}

		if x.Kind == Update {
			switch keys := len(m.Keys()); {
			case keys == 0:
				r.errorf(CodeUpdate, fqn, "効果 %s の @db.update の表 %s の model %s が、@db.key を一つも持たない（書き換える行を選べない）", fqn, x.Table.State.Name, m.Decl.Name)
			case keys == len(m.Columns):
				r.errorf(CodeUpdate, fqn, "効果 %s の @db.update の表 %s の model %s が、キーでない列を一つも持たない（書き換えるものがない）", fqn, x.Table.State.Name, m.Decl.Name)
			}
		}
		// DB_REQ27: @db.update は渡った行をそのまま書くため、後のケースは前のケースの並びに含まれる必要がある
		if row := decl.Row; x.Kind == Update && row != nil && row.To != nil {
			if from, ok := rowParamCases(decl); ok && !contains(from, ir.Val(row.To)) {
				r.errorf(CodeRow, fqn, "効果 %s の @db.update が、行の遷移（%s、%s）と合わない: 渡る行は、前のケースにあり、@db.update は、その行を、そのまま書くので、書いた後の行は %s.%s にならない（行をそのケースにする書き方は、宣言から決まらない。この効果は、デコレータを付けずに、人が書く）",
					fqn, narrowedParams(decl), "as "+ir.Val(row.Classify)+"."+ir.Val(row.To), ir.Val(row.Classify), ir.Val(row.To))
			}
		}
		x.OK = len(r.Errors) == before
	}
}

func uncase(t ir.Type) ir.Type {
	if c, ok := t.(ir.CaseType); ok {
		return c.Of
	}
	return t
}

// rowParamCases は行の引数が絞り込んだケース列を返す（未絞り込みなら false）。
func rowParamCases(decl *ir.Effect) ([]string, bool) {
	for _, p := range decl.Params {
		if p.Name != decl.Row.Param {
			continue
		}
		if c, ok := p.Type.(ir.CaseType); ok && c.Classify == ir.Val(decl.Row.Classify) {
			return c.Cases, true
		}
	}
	return nil, false
}

func narrowedParams(e *ir.Effect) string {
	var parts []string
	for _, p := range e.Params {
		c, ok := p.Type.(ir.CaseType)
		if !ok {
			continue
		}
		cases := make([]string, len(c.Cases))
		for i, name := range c.Cases {
			cases[i] = c.Classify + "." + name
		}
		parts = append(parts, p.Name+" on "+strings.Join(cases, " | "))
	}
	return strings.Join(parts, "、")
}

// conflict は @db.conflict の例外を検証して x.Conflict を決める（DB_REQ29）。
func (r *Reading) conflict(x *EffectDecl, conflicts []ir.Application) {
	if len(conflicts) == 0 {
		return
	}
	fqn := x.Decl.Name
	for _, exc := range refsArg(conflicts[0], "error") {
		decl, _ := ir.As[ir.Exception](r.p.Lookup(exc))
		switch {
		case !contains(x.Decl.Throws, exc):
			r.errorf(CodeConflictExc, fqn, "効果 %s の @db.conflict の例外 %s が、その効果の throws にない（effect fn %s(…): throws %s effects … と書く）", fqn, exc, short(fqn), short(exc))
		case decl != nil && len(decl.Params) > 0:
			r.errorf(CodeConflictExc, fqn, "効果 %s の @db.conflict の例外 %s は、引数を持つ（@db.conflict は、値を埋める書き方を持たない。この効果は、デコレータを付けずに、人が書く）", fqn, exc)
		default:
			x.Conflict = exc
		}
		break // 例外は、効果ごとに一つ（ユニオンを渡しても、最初の一つ）
	}
}

func contains(list []string, name string) bool {
	for _, c := range list {
		if c == name {
			return true
		}
	}
	return false
}

func paramsDisplay(params []ir.OpParam) string {
	if len(params) == 0 {
		return "なし"
	}
	parts := make([]string, len(params))
	for i, p := range params {
		parts[i] = p.Name + ": " + display(p.Type)
	}
	return strings.Join(parts, ", ")
}
