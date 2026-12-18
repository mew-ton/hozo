// Package golang は Go 基底コード生成の命名・配置・シグネチャ・テスト構成の共通規則を提供する。
// 名前衝突（GO_REQ16）や import 循環（GO_REQ17）の検出は基底プラグイン側で行い、ここでは非衝突前提で名前を返す。
package golang

import (
	"strings"
	"unicode"
	"unicode/utf8"
)

// keywords は Go の予約語（GO_REQ3）。
var keywords = map[string]bool{
	"break": true, "case": true, "chan": true, "const": true, "continue": true,
	"default": true, "defer": true, "else": true, "fallthrough": true, "for": true,
	"func": true, "go": true, "goto": true, "if": true, "import": true,
	"interface": true, "map": true, "package": true, "range": true, "return": true,
	"select": true, "struct": true, "switch": true, "type": true, "var": true,
}

func IsKeyword(name string) bool { return keywords[name] }

// predeclared は Go の事前宣言識別子（小文字の局所名が error 等の型・組み込み関数を隠すのを防ぐ）。
var predeclared = map[string]bool{
	"any": true, "bool": true, "byte": true, "comparable": true,
	"complex64": true, "complex128": true, "error": true, "float32": true, "float64": true,
	"int": true, "int8": true, "int16": true, "int32": true, "int64": true, "rune": true, "string": true,
	"uint": true, "uint8": true, "uint16": true, "uint32": true, "uint64": true, "uintptr": true,
	"true": true, "false": true, "iota": true, "nil": true,
	"append": true, "cap": true, "clear": true, "close": true, "complex": true, "copy": true, "delete": true,
	"imag": true, "len": true, "make": true, "max": true, "min": true, "new": true, "panic": true,
	"print": true, "println": true, "real": true, "recover": true,
}

func IsPredeclared(name string) bool { return predeclared[name] }

// Capitalize は先頭 1 文字のみ大文字化する（Go 慣習の `ID` より決定性を優先: GO_REQ3）。
func Capitalize(s string) string {
	if s == "" {
		return s
	}
	r, n := utf8.DecodeRuneInString(s)
	if r == utf8.RuneError && n <= 1 {
		return s
	}
	return string(unicode.ToUpper(r)) + s[n:]
}

func lowerFirst(s string) string {
	if s == "" {
		return s
	}
	r, n := utf8.DecodeRuneInString(s)
	if r == utf8.RuneError && n <= 1 {
		return s
	}
	return string(unicode.ToLower(r)) + s[n:]
}

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

func escapeKeyword(s string) string {
	if keywords[s] {
		return s + "_"
	}
	return s
}

// TypeName は宣言 FQN から namespace 接頭辞を除いた各セグメントを先頭大文字化して連結する（GO_REQ3）。
func TypeName(fqn, namespace string) string {
	rest := fqn
	if namespace != "" && strings.HasPrefix(fqn, namespace+".") {
		rest = fqn[len(namespace)+1:]
	}
	var b strings.Builder
	for _, seg := range strings.Split(rest, ".") {
		b.WriteString(Capitalize(seg))
	}
	return escapeKeyword(b.String())
}

// FieldName はフィールド・例外引数の Go 公開フィールド名を返す（GO_REQ3、衝突は RES_REQ12 / GO_REQ16）。
func FieldName(name string) string { return escapeKeyword(Capitalize(name)) }

// MethodName は op / read / effect の Go メソッド名を返す（GO_REQ3）。
func MethodName(name string) string { return escapeKeyword(Capitalize(short(name))) }

// BuiltinMethod は組み込み効果操作のメソッド名（Post / Put / Delete）を返す（GO_REQ3）。
func BuiltinMethod(operation string) string { return Capitalize(operation) }

// LocalName は予約語・事前宣言・reserved と衝突する場合に末尾 `_` を付けた局所名を返す（GO_REQ3）。
func LocalName(name string, reserved map[string]bool) string {
	if keywords[name] || predeclared[name] || reserved[name] {
		return name + "_"
	}
	return name
}

// EffectConst は効果定数名（`Effect<Name>`）を返す（GO_REQ3）。
func EffectConst(name string) string { return "Effect" + Capitalize(short(name)) }

// CaseConst は分類ケース定数名（`<Classify><Case>`）を返す（GO_REQ3）。
func CaseConst(classify, caseName string) string {
	return classify + Capitalize(caseName)
}

// StateUnitName は状態単位インターフェース名（`<State>State`）を返す（GO_REQ3）。
func StateUnitName(stateOrClassify string) string {
	return Capitalize(short(stateOrClassify)) + "State"
}

// DepName は他名前空間依存のインターフェース名（`<Ns>Ops`）と引数名を返す（GO_REQ3）。
func DepName(namespace string) (typeName, param string) {
	var t, p strings.Builder
	for i, seg := range strings.Split(namespace, ".") {
		t.WriteString(Capitalize(seg))
		if i == 0 {
			p.WriteString(lowerFirst(seg))
		} else {
			p.WriteString(Capitalize(seg))
		}
	}
	return t.String() + "Ops", LocalName(p.String(), nil)
}

// SeamMethod は Seams インターフェースのメソッド名（`<Op><Decorator>`）を返す（GO_REQ3 / GO_REQ10）。
func SeamMethod(opName, decorator string) string {
	var b strings.Builder
	b.WriteString(Capitalize(short(opName)))
	for _, seg := range strings.Split(decorator, ".") {
		b.WriteString(Capitalize(seg))
	}
	return b.String()
}

// SeamCasesName はデコレータテスト口用のデコレータ名（`<Decorator>`）を返す（GO_REQ12）。
func SeamCasesName(decorator string) string { return SeamMethod("", decorator) }

// WrapMethod は本体付きデコレータの外側非公開メソッド名を返す（GO_REQ11）。
func WrapMethod(opName, decorator string) string { return lowerFirst(SeamMethod(opName, decorator)) }

// BodyName はデコレータで包まれる op 本体の非公開メソッド名（`<op>Body`）を返す（GO_REQ3 / GO_REQ10）。
func BodyName(opName string) string { return lowerFirst(short(opName)) + "Body" }

// PackageName は名前空間 FQN の最終セグメントから Go パッケージ名を作る（不正・予約語時は `pkg` 付与: GO_REQ2）。
func PackageName(namespace string) string {
	seg := short(namespace)
	var b strings.Builder
	for _, r := range strings.ToLower(seg) {
		if r >= 'a' && r <= 'z' || r >= '0' && r <= '9' {
			b.WriteRune(r)
		}
	}
	name := b.String()
	if name == "" || name[0] >= '0' && name[0] <= '9' || keywords[name] {
		return "pkg" + name
	}
	return name
}
