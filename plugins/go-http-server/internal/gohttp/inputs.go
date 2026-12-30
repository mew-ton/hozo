package gohttp

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/http/httpvocab"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// httpvocab.Input をコード生成用の入力表現へ写す（デコレータ引数とフィールド名のみ保持）。

const inBody = httpvocab.InBody

type input struct {
	field     *ir.Field
	decorator string
	place     httpvocab.Place
	whole     bool
	name      string
	required  bool
	def       ir.Literal
	where     string
}

func inputsOf(read []httpvocab.Input) []input {
	out := make([]input, len(read))
	for i := range read {
		x := &read[i]
		out[i] = input{field: x.Field, decorator: x.Decorator, place: x.Place, whole: x.Whole, name: x.Name,
			required: x.Required, def: x.Default, where: x.Location()}
	}
	return out
}

func (in *input) location() string { return in.where }

// literalBody は型名を省いたリテラルの Go 表記を返す（期間はナノ秒）。
func literalBody(lit ir.Literal) string {
	switch x := lit.(type) {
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
		return strconv.FormatInt(int64(x.Duration()), 10)
	}
	return "nil"
}
