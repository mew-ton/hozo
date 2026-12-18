package rustlang

import (
	"strings"
	"unicode"
)

// 基底が予約する公開識別子（RUST_REQ7 / RUST_REQ10）。
const (
	OpsTrait    = "Ops"
	LeavesTrait = "Leaves"
	SeamsTrait  = "Seams"
	ImplType    = "Impl"
)

// Words は識別子を語に分割する（`HTTPServer` → `HTTP`, `Server`。`_` のみは空: RUST_REQ23）。
func Words(name string) []string {
	var out []string
	var cur []rune
	flush := func() {
		if len(cur) > 0 {
			out = append(out, string(cur))
			cur = nil
		}
	}
	rs := []rune(name)
	for i, r := range rs {
		if r == '_' {
			flush()
			continue
		}
		if i > 0 && len(cur) > 0 {
			prev := rs[i-1]
			switch {
			case unicode.IsUpper(r) && (unicode.IsLower(prev) || unicode.IsDigit(prev)):
				flush()
			case unicode.IsLower(r) && unicode.IsUpper(prev) && len(cur) > 1:
				last := cur[len(cur)-1]
				cur = cur[:len(cur)-1]
				flush()
				cur = []rune{last}
			}
		}
		cur = append(cur, r)
	}
	flush()
	return out
}

// leadDigit は数字始まりの識別子に `_` を前置する（接頭辞・接尾辞を付けた最終形に対して適用する: RUST_REQ3）。
func leadDigit(id string) string {
	if id != "" && id[0] >= '0' && id[0] <= '9' {
		return "_" + id
	}
	return id
}

// TypeForm は PascalCase 形式を返す（RUST_REQ3）。
func TypeForm(name string) string { return leadDigit(typeWords(name)) }

func typeWords(name string) string {
	var b strings.Builder
	for _, w := range Words(name) {
		rs := []rune(strings.ToLower(w))
		rs[0] = unicode.ToUpper(rs[0])
		b.WriteString(string(rs))
	}
	return b.String()
}

// FuncForm は snake_case 形式を返す（RUST_REQ3）。
func FuncForm(name string) string { return leadDigit(funcWords(name)) }

func funcWords(name string) string {
	ws := Words(name)
	for i := range ws {
		ws[i] = strings.ToLower(ws[i])
	}
	return strings.Join(ws, "_")
}

// ConstForm は SCREAMING_SNAKE_CASE 形式を返す（RUST_REQ3）。
func ConstForm(name string) string { return leadDigit(constWords(name)) }

func constWords(name string) string {
	ws := Words(name)
	for i := range ws {
		ws[i] = strings.ToUpper(ws[i])
	}
	return strings.Join(ws, "_")
}

// keywords は Rust 2024 までの全予約語（RUST_REQ3）。
var keywords = func() map[string]bool {
	set := map[string]bool{}
	for _, k := range strings.Fields(`abstract as async await become box break const continue crate do dyn else enum extern false final fn for gen
		if impl in let loop macro match mod move mut override priv pub ref return self Self static struct super trait true try type typeof
		unsafe unsized use virtual where while yield`) {
		set[k] = true
	}
	return set
}()

func IsKeyword(name string) bool { return keywords[name] }

// PreludeNames は基底が無修飾で使う Rust prelude 識別子一覧（RUST_REQ2 / RUST_REQ16）。
var PreludeNames = []string{"Option", "Some", "None", "Result", "Ok", "Err", "Vec", "String", "Box", "Fn"}

func IsPrelude(name string) bool {
	for _, p := range PreludeNames {
		if p == name {
			return true
		}
	}
	return false
}

// Ident はフィールド・引数・メソッド用の識別子を返す（予約語は末尾 `_`: RUST_REQ3）。
func Ident(name string) string {
	n := FuncForm(name)
	if keywords[n] {
		return n + "_"
	}
	return n
}

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

// TypeName は宣言 FQN から namespace を除いた各セグメントを TypeForm で連結する（RUST_REQ3）。
func TypeName(fqn, namespace string) string {
	rest := fqn
	if namespace != "" {
		rest = strings.TrimPrefix(fqn, namespace+".")
	}
	var b strings.Builder
	for _, seg := range strings.Split(rest, ".") {
		b.WriteString(typeWords(seg))
	}
	return leadDigit(b.String())
}

func EffectConst(fqn string) string { return "EFFECT_" + constWords(short(fqn)) }

func StateUnitName(stateOrClassify string) string {
	return leadDigit(typeWords(short(stateOrClassify)) + "State")
}

// CheckedUnitName は `Checked<State>State` を返す（`Checked` が前置されるため数字始まりでも `_` は足さない: RUST_REQ3）。
func CheckedUnitName(stateOrClassify string) string {
	return "Checked" + typeWords(short(stateOrClassify)) + "State"
}

// DraftName は model の下書き構造体名（`<Type>Draft`）を返す（RUST_REQ4）。
func DraftName(typeName string) string { return typeName + "Draft" }

func ClassifyFunc(fqn string) string { return "classify_" + funcWords(short(fqn)) }

func CasesName(typeName string) string { return typeName + "Cases" }

// DepName は他名前空間依存 trait 名（`<Ns>Ops`）と Impl::new 引数名ベースを返す（RUST_REQ7）。
func DepName(namespace string) (trait, param string) {
	segs := strings.Split(namespace, ".")
	params := make([]string, len(segs))
	for i, seg := range segs {
		trait += typeWords(seg)
		params[i] = funcWords(seg)
	}
	param = leadDigit(strings.Join(params, "_"))
	if keywords[param] {
		param += "_"
	}
	return leadDigit(trait + "Ops"), param
}

// SeamMethod は継ぎ目メソッド名（`<op>_<decorator>`）を返す（RUST_REQ3）。
func SeamMethod(opName, decorator string) string {
	method := FuncForm(short(opName))
	for _, seg := range strings.Split(decorator, ".") {
		method += "_" + funcWords(seg)
	}
	return method
}

// BodyMethod は継ぎ目付き op の本体メソッド名（`<op>_body`）を返す（RUST_REQ3）。
func BodyMethod(opName string) string { return FuncForm(short(opName)) + "_body" }

// RustString は文字列 s の Rust 文字列リテラル表記を返す（RUST_REQ8）。
func RustString(s string) string {
	var b strings.Builder
	b.WriteByte('"')
	for _, r := range s {
		switch {
		case r == '\\':
			b.WriteString(`\\`)
		case r == '"':
			b.WriteString(`\"`)
		case r == '\n':
			b.WriteString(`\n`)
		case r == '\r':
			b.WriteString(`\r`)
		case r == '\t':
			b.WriteString(`\t`)
		case r < 0x20 || r == 0x7f:
			b.WriteString(`\u{` + hex(r) + `}`)
		default:
			b.WriteRune(r)
		}
	}
	b.WriteByte('"')
	return b.String()
}

func hex(r rune) string {
	const digits = "0123456789abcdef"
	if r == 0 {
		return "0"
	}
	var out []byte
	for ; r > 0; r >>= 4 {
		out = append([]byte{digits[r&0xf]}, out...)
	}
	return string(out)
}
