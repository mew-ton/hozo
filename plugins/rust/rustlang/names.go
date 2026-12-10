package rustlang

import (
	"strings"
	"unicode"
)

// このファイルは、仕様の名前から Rust の名前を作る規則（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ3）。

// 基底が決めた名前（Requirement.RUST_REQ7 の「Ops」「Leaves」「Impl」と、Requirement.RUST_REQ10 の「Seams」）。
const (
	OpsTrait    = "Ops"
	LeavesTrait = "Leaves"
	SeamsTrait  = "Seams"
	ImplType    = "Impl"
)

// Words は、仕様の名前を、語に切る: `_`、小文字か数字から大文字に変わる所、大文字が続いた後に小文字が来る所の、最後の大文字の前
// （`HTTPServer` は `HTTP` と `Server`、`userId` は `user` と `Id`）。`_` だけでできた名前は、語を持たない（Requirement.RUST_REQ23）。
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

// leadDigit は、作った識別子 id が、数字で始まるなら、頭に `_` を一つ付けたもの（Requirement.RUST_REQ3 の「数字で始まる識別子」。決定
// RUST_ADR63）。見るのは、前後に付ける字を含めた、識別子の全体: 字を付けて作る名前は、付けた後で、ここを通す。
func leadDigit(id string) string {
	if id != "" && id[0] >= '0' && id[0] <= '9' {
		return "_" + id
	}
	return id
}

// TypeForm は、型の形: 語ごとに、頭を大文字、残りを小文字にして、つなぐ（`userId` → `UserId`、`HTTPServer` → `HttpServer`）。数字で
// 始まれば、頭に `_`（`_1` → `_1`）。
func TypeForm(name string) string { return leadDigit(typeWords(name)) }

// typeWords は、型の形の、語をつないだだけのもの（数字で始まりうる）: 前に字を付ける名前を作る所が、使う。
func typeWords(name string) string {
	var b strings.Builder
	for _, w := range Words(name) {
		rs := []rune(strings.ToLower(w))
		rs[0] = unicode.ToUpper(rs[0])
		b.WriteString(string(rs))
	}
	return b.String()
}

// FuncForm は、関数の形: 語を小文字にして、`_` でつなぐ（`checkPassword` → `check_password`）。数字で始まれば、頭に `_`。
func FuncForm(name string) string { return leadDigit(funcWords(name)) }

// funcWords は、関数の形の、語をつないだだけのもの（数字で始まりうる）。
func funcWords(name string) string {
	ws := Words(name)
	for i := range ws {
		ws[i] = strings.ToLower(ws[i])
	}
	return strings.Join(ws, "_")
}

// ConstForm は、定数の形: 語を大文字にして、`_` でつなぐ（`createUser` → `CREATE_USER`）。数字で始まれば、頭に `_`。
func ConstForm(name string) string { return leadDigit(constWords(name)) }

// constWords は、定数の形の、語をつないだだけのもの（数字で始まりうる）。
func constWords(name string) string {
	ws := Words(name)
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

// IsKeyword は、name が、Rust の予約語か（Requirement.RUST_REQ3 の「予約語」）。
func IsKeyword(name string) bool { return keywords[name] }

// PreludeNames は、Rust が、初めから見せている名前のうち、基底のファイルが、修飾なしで書くもの（Requirement.RUST_REQ2 の「ファイル」。
// 並びは Requirement.RUST_REQ16 の順）。
var PreludeNames = []string{"Option", "Some", "None", "Result", "Ok", "Err", "Vec", "String", "Box", "Fn"}

// IsPrelude は、name が、基底のファイルが修飾なしで書く、Rust が初めから見せている名前か。
func IsPrelude(name string) bool {
	for _, p := range PreludeNames {
		if p == name {
			return true
		}
	}
	return false
}

// Ident は、フィールド、引数、メソッドの名前: 仕様の名前の、関数の形。Rust の予約語なら、末尾に `_`（`type` → `type_`）。
func Ident(name string) string {
	n := FuncForm(name)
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

// TypeName は、名前空間 namespace の宣言 fqn の、Rust の型の名前（修飾なし）: 宣言した名前空間より後ろのセグメントを、それぞれ型の形に
// して連結したもの（`server.OrderPage.Ready` → `OrderPageReady`）。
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

// EffectConst は、効果の定数の名前: 定数の形の前に `EFFECT_`（`EFFECT_CREATE_SESSION`）。
func EffectConst(fqn string) string { return "EFFECT_" + constWords(short(fqn)) }

// StateUnitName は、状態の単位の trait の名前: 状態（か状態の分類）の名前を型の形にして `State` を付ける（`UsersState`）。
func StateUnitName(stateOrClassify string) string {
	return leadDigit(typeWords(short(stateOrClassify)) + "State")
}

// CheckedUnitName は、入口の確かめを持つ単位を包む型の名前: 単位の名前の前に `Checked`（`CheckedUsersState`）。前に字が付くので、
// 数字で始まる語になる名前でも、`_` を足さない（状態 `_1` は `Checked1State`。Requirement.RUST_REQ3 の「数字で始まる識別子」）。
func CheckedUnitName(stateOrClassify string) string {
	return "Checked" + typeWords(short(stateOrClassify)) + "State"
}

// DraftName は、model の下書きの構造体の名前: model の型の名前の後ろに `Draft`（`UserDraft`。plugins/rust/spec/rust.hozo の
// Requirement.RUST_REQ4 の「下書きと仕上げ」）。typeName は、型の名前か、型へのパス（`super::User`）。
func DraftName(typeName string) string { return typeName + "Draft" }

// ClassifyFunc は、述語で決まる分類 fqn の、判定の関数の名前（`classify_warranty_kind`。Requirement.RUST_REQ3）。
func ClassifyFunc(fqn string) string { return "classify_" + funcWords(short(fqn)) }

// CasesName は、述語で決まる分類の enum の名前 typeName（修飾を含んでよい）から、述語の trait の名前（`<C>Cases`）。
func CasesName(typeName string) string { return typeName + "Cases" }

// DepName は、別の名前空間 namespace の口の trait の名前（セグメントを、それぞれ型の形にして連結し、`Ops` を付ける: `shop.admin` →
// `ShopAdminOps`）と、Impl::new の、その引数の名前の元（セグメントを、それぞれ関数の形にして `_` でつなぐ。予約語なら末尾に `_`:
// `shop_admin`）。Impl::new の引数の名前は、先に並んだ引数と当たれば、基底が、末尾に `_` を足す（Requirement.RUST_REQ7 の「Impl」）。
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

// SeamMethod は、op opName に付いたデコレータ decorator（FQN）の、継ぎ目のメソッドの名前: op 名の関数の形と、デコレータの FQN の
// セグメントそれぞれの関数の形を、`_` でつなぐ（`server.login` の `@rate.limited` → `login_rate_limited`。Requirement.RUST_REQ3）。
func SeamMethod(opName, decorator string) string {
	method := FuncForm(short(opName))
	for _, seg := range strings.Split(decorator, ".") {
		method += "_" + funcWords(seg)
	}
	return method
}

// BodyMethod は、継ぎ目を持つ op opName の、中身のメソッドの名前（`<op>_body`。Requirement.RUST_REQ3）。
func BodyMethod(opName string) string { return FuncForm(short(opName)) + "_body" }

// RustString は、文字列 s の、Rust の文字列リテラル（Requirement.RUST_REQ8 の「値」の literal の逃がし方）。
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
