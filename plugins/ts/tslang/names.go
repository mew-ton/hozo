package tslang

import "strings"

// TypesFile は、出力 (U, N) の型のファイルの名前（TS_REQ2）。
const TypesFile = "types.ts"

// EffectsConst は、効果を名指す値の定数の名前（TS_REQ25）。
const EffectsConst = "Effects"

// Runtime は、ランタイムのパッケージを引く名前（TS_REQ2）。
const Runtime = "$rt"

// RuntimeModule は、ランタイムのパッケージ。
const RuntimeModule = "@hozo/runtime"

// reserved は、宣言の名前にすると末尾に _ を付ける語: 値の名前にできない語と、型の名前にできない語（TS_REQ3）。
var reserved = map[string]bool{}

func init() {
	for _, w := range strings.Fields(`
		break case catch class const continue debugger default delete do else enum export extends false finally for
		function if import in instanceof new null return super switch this throw true try typeof var void while with
		yield let static implements interface package private protected public await arguments eval
		any bigint boolean never number object string symbol undefined unknown`) {
		reserved[w] = true
	}
}

// DeclName は、名前空間 namespace の宣言 fqn の、TypeScript の名前（TS_REQ3）: namespace より後ろのセグメントの連結。
func DeclName(fqn, namespace string) string {
	rest := fqn
	if namespace != "" {
		rest = strings.TrimPrefix(fqn, namespace+".")
	}
	name := strings.ReplaceAll(rest, ".", "")
	if reserved[name] {
		return name + "_"
	}
	return name
}

// Alias は、別の名前空間 namespace の types.ts を引く名前（TS_REQ2）: セグメントを、それぞれ $ の後ろにつなぐ。
func Alias(namespace string) string {
	return "$" + strings.ReplaceAll(namespace, ".", "$")
}

// String は、s の TypeScript の文字列リテラル（"）。
func String(s string) string {
	var b strings.Builder
	b.WriteByte('"')
	for _, r := range s {
		switch {
		case r == '"':
			b.WriteString(`\"`)
		case r == '\\':
			b.WriteString(`\\`)
		case r == '\n':
			b.WriteString(`\n`)
		case r == '\r':
			b.WriteString(`\r`)
		case r == '\t':
			b.WriteString(`\t`)
		case r < 0x20 || r == 0x2028 || r == 0x2029:
			b.WriteString(`\u` + hex4(r))
		default:
			b.WriteRune(r)
		}
	}
	b.WriteByte('"')
	return b.String()
}

func hex4(r rune) string {
	const digits = "0123456789abcdef"
	return string([]byte{digits[r>>12&0xf], digits[r>>8&0xf], digits[r>>4&0xf], digits[r&0xf]})
}
