package rustbase

import (
	"strings"
	"unicode"
)

// このファイルは、仕様の名前から Rust の名前を作る規則（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ3）。

// words は、仕様の名前を、語に切る: `_`、小文字か数字から大文字に変わる所、大文字が続いた後に小文字が来る所の、最後の大文字の前
// （`HTTPServer` は `HTTP` と `Server`、`userId` は `user` と `Id`）。
func words(name string) []string {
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

// leadDigit は、作った識別子 id が、数字で始まるなら、頭に `_` を一つ付けたもの（Requirement.RUST_REQ3 の「数字で始まる識別子」。決定
// RUST_ADR63）。見るのは、前後に付ける字を含めた、識別子の全体: 字を付けて作る名前は、付けた後で、ここを通す。
func leadDigit(id string) string {
	if id != "" && id[0] >= '0' && id[0] <= '9' {
		return "_" + id
	}
	return id
}

// typeForm は、型の形: 語ごとに、頭を大文字、残りを小文字にして、つなぐ（`userId` → `UserId`、`HTTPServer` → `HttpServer`）。数字で
// 始まれば、頭に `_`（`_1` → `_1`）。
func typeForm(name string) string { return leadDigit(typeWords(name)) }

// typeWords は、型の形の、語をつないだだけのもの（数字で始まりうる）: 前に字を付ける名前を作る所が、使う。
func typeWords(name string) string {
	var b strings.Builder
	for _, w := range words(name) {
		rs := []rune(strings.ToLower(w))
		rs[0] = unicode.ToUpper(rs[0])
		b.WriteString(string(rs))
	}
	return b.String()
}

// funcForm は、関数の形: 語を小文字にして、`_` でつなぐ（`checkPassword` → `check_password`）。数字で始まれば、頭に `_`。
func funcForm(name string) string { return leadDigit(funcWords(name)) }

// funcWords は、関数の形の、語をつないだだけのもの（数字で始まりうる）。
func funcWords(name string) string {
	ws := words(name)
	for i := range ws {
		ws[i] = strings.ToLower(ws[i])
	}
	return strings.Join(ws, "_")
}

// constForm は、定数の形: 語を大文字にして、`_` でつなぐ（`createUser` → `CREATE_USER`）。数字で始まれば、頭に `_`。
func constForm(name string) string { return leadDigit(constWords(name)) }

// constWords は、定数の形の、語をつないだだけのもの（数字で始まりうる）。
func constWords(name string) string {
	ws := words(name)
	for i := range ws {
		ws[i] = strings.ToUpper(ws[i])
	}
	return strings.Join(ws, "_")
}

// keywords は、Rust の予約語: エディション 2024 までの、どれかのエディションで、識別子に使えない語（Requirement.RUST_REQ3 の「予約語」の一覧）。
var keywords = func() map[string]bool {
	set := map[string]bool{}
	for _, k := range strings.Fields(`abstract as async await become box break const continue crate do dyn else enum extern false final fn for gen
		if impl in let loop macro match mod move mut override priv pub ref return self Self static struct super trait true try type typeof
		unsafe unsized use virtual where while yield`) {
		set[k] = true
	}
	return set
}()

// ident は、フィールド、引数、メソッドの名前: 仕様の名前の、関数の形。Rust の予約語なら、末尾に `_`（`type` → `type_`）。
func ident(name string) string {
	n := funcForm(name)
	if keywords[n] {
		return n + "_"
	}
	return n
}

// short は FQN の最後のセグメント。
func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

// typeNameOf は、名前空間 namespace の宣言 fqn の、Rust の型の名前（修飾なし）: 宣言した名前空間より後ろのセグメントを、それぞれ型の形に
// して連結したもの（`server.OrderPage.Ready` → `OrderPageReady`）。
func typeNameOf(fqn, namespace string) string {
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

// effectConst は、効果の定数の名前: 定数の形の前に `EFFECT_`（`EFFECT_CREATE_SESSION`）。
func effectConst(fqn string) string { return "EFFECT_" + constWords(short(fqn)) }

// unitTypeName は、状態の単位の trait の名前: 状態の名前を型の形にして `State` を付ける（`UsersState`）。
func unitTypeName(fqn string) string { return leadDigit(typeWords(short(fqn)) + "State") }

// checkedTypeName は、入口の確かめを持つ単位を包む型の名前: 単位の名前の前に `Checked`（`CheckedUsersState`）。前に字が付くので、
// 数字で始まる語になる名前でも、`_` を足さない（状態 `_1` は `Checked1State`。Requirement.RUST_REQ3 の「数字で始まる識別子」）。
func checkedTypeName(fqn string) string { return "Checked" + typeWords(short(fqn)) + "State" }

// rustString は、文字列 s の、Rust の文字列リテラル（Requirement.RUST_REQ8 の「値」の literal の逃がし方）。
func rustString(s string) string {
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

// hex は r の 16 進（桁を詰めない。0 は "0"）。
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
