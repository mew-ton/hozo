package pwgen

import (
	"bytes"
	"encoding/json"
	"fmt"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

func namespaceOf(fqn string) string { return fqn[:strings.LastIndex(fqn, ".")] }

// codec は、アクターの params を読む model の定数（`$sns.AccountParams`）。@e2e.example がなければ空。
func (g *generator) codec(actor string) string {
	ex := g.examples[actor]
	if ex == nil {
		return ""
	}
	ns := namespaceOf(ex.model)
	return tslang.Alias(ns) + "." + tslang.DeclName(ex.model, ns)
}

// jsonOf は、デコレータの引数の値を JSON の文字列にする（レコードの項目は、書いた順）。
func jsonOf(v ir.ArgValue) (string, error) {
	switch x := v.(type) {
	case ir.RecordValue:
		parts := make([]string, len(x.Fields))
		for i, f := range x.Fields {
			k, _ := jsonString(f.Name)
			val, err := jsonOf(f.Value)
			if err != nil {
				return "", err
			}
			parts[i] = k + ":" + val
		}
		return "{" + strings.Join(parts, ",") + "}", nil
	case ir.ListValue:
		parts := make([]string, len(x.Items))
		for i, item := range x.Items {
			val, err := jsonOf(item)
			if err != nil {
				return "", err
			}
			parts[i] = val
		}
		return "[" + strings.Join(parts, ",") + "]", nil
	case ir.LiteralValue:
		switch l := x.Literal.(type) {
		case ir.StringLiteral:
			return jsonString(l.Value)
		case ir.IntLiteral:
			return strconv.FormatInt(l.Value, 10), nil
		case ir.FloatLiteral:
			return strconv.FormatFloat(l.Value, 'g', -1, 64), nil
		case ir.BooleanLiteral:
			return strconv.FormatBool(l.Value), nil
		}
	}
	return "", fmt.Errorf("JSON にできない値 %T", v)
}

func jsonString(s string) (string, error) {
	var b bytes.Buffer
	enc := json.NewEncoder(&b)
	enc.SetEscapeHTML(false)
	if err := enc.Encode(s); err != nil {
		return "", err
	}
	return strings.TrimSuffix(b.String(), "\n"), nil
}
