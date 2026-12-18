// Package token は .hozo の字句の種類。
package token

import "github.com/mew-ton/hozo/main/internal/source"

// Kind は字句の種類。
type Kind int

const (
	EOF Kind = iota
	// Illegal は字句として読めなかったもの（字句解析器が SYN_REQ3 を出す）。
	Illegal
	// Ident は識別子。文脈キーワードや組み込み型名も字句としてはこれになる。
	Ident
	// QualifiedName は "." でつないだ識別子（server.User）。
	QualifiedName
	// DocComment は /** ... */。
	DocComment

	String
	Int
	Float
	Duration

	// 宣言の頭。
	Namespace
	Model
	Scalar
	Union
	State
	Fn
	Op
	Exception
	Effect
	Read
	Classify
	Decorator
	Bind
	Ambient

	// 修飾。
	Export
	Override

	// 節の頭。
	Extends
	Of
	On
	To
	By
	For
	As
	Effects
	Reads
	Throws
	Calls
	Prevents
	Keeps
	Catches
	Recovers
	Halts
	Ignores
	Any
	Case

	// 文の頭と値。
	Val
	Return
	Match
	Disjoint
	Collect
	Default
	Else
	None
	Throw
	Try
	Catch

	// リテラル。
	True
	False

	// 記号。
	LBrace    // {
	RBrace    // }
	LParen    // (
	RParen    // )
	LBracket  // [
	RBracket  // ]
	Less      // <
	Greater   // >
	Colon     // :
	Semicolon // ;
	Comma     // ,
	Dot       // .
	Assign    // =
	Question  // ?
	Pipe      // |
	At        // @
	Star      // *
	StarStar  // **
	Arrow     // =>
	ThinArrow // ->
	Ellipsis  // ...
)

// Keywords は予約語から Kind への対応。
var Keywords = map[string]Kind{
	"namespace": Namespace,
	"model":     Model,
	"scalar":    Scalar,
	"union":     Union,
	"state":     State,
	"fn":        Fn,
	"op":        Op,
	"exception": Exception,
	"effect":    Effect,
	"read":      Read,
	"classify":  Classify,
	"decorator": Decorator,
	"bind":      Bind,
	"ambient":   Ambient,

	"export":   Export,
	"override": Override,

	"extends":  Extends,
	"of":       Of,
	"on":       On,
	"to":       To,
	"by":       By,
	"for":      For,
	"as":       As,
	"effects":  Effects,
	"reads":    Reads,
	"throws":   Throws,
	"calls":    Calls,
	"prevents": Prevents,
	"keeps":    Keeps,
	"catches":  Catches,
	"recovers": Recovers,
	"halts":    Halts,
	"ignores":  Ignores,
	"any":      Any,
	"case":     Case,

	"val":      Val,
	"return":   Return,
	"match":    Match,
	"disjoint": Disjoint,
	"collect":  Collect,
	"default":  Default,
	"else":     Else,
	"none":     None,
	"throw":    Throw,
	"try":      Try,
	"catch":    Catch,

	"true":  True,
	"false": False,
}

// 組み込みの型名と形の語。予約語ではなく字句としては Ident で、型の位置でだけ意味を持つ（同名の型・分類は RES_REQ7 で禁止）。
const (
	VoidName  = "void"
	NeverName = "never"
)

var CoreTypeNames = []string{"string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown"}

var ShapeNames = []string{"list", "nullable", "single"}

// TypeNames は組み込みの型名と形の語（14 語）を順に返す。
func TypeNames() []string {
	names := append([]string(nil), CoreTypeNames...)
	names = append(names, VoidName, NeverName)
	return append(names, ShapeNames...)
}

func IsCoreTypeName(s string) bool { return contains(CoreTypeNames, s) }

func IsShapeName(s string) bool { return contains(ShapeNames, s) }

func IsTypeName(s string) bool {
	return s == VoidName || s == NeverName || IsCoreTypeName(s) || IsShapeName(s)
}

func contains(words []string, s string) bool {
	for _, w := range words {
		if w == s {
			return true
		}
	}
	return false
}

// Contextual は文脈キーワード。決まった位置でだけ意味を持ち、字句としては Ident。
var Contextual = []string{"outer", "implicit", "field", "variant", "param", "post", "put", "delete"}

func IsContextual(s string) bool { return contains(Contextual, s) }

var symbols = map[Kind]string{
	LBrace: "{", RBrace: "}", LParen: "(", RParen: ")", LBracket: "[", RBracket: "]",
	Less: "<", Greater: ">", Colon: ":", Semicolon: ";", Comma: ",", Dot: ".",
	Assign: "=", Question: "?", Pipe: "|", At: "@", Star: "*", StarStar: "**", Arrow: "=>", ThinArrow: "->", Ellipsis: "...",
}

var keywordNames = invert(Keywords)

func invert(m map[string]Kind) map[Kind]string {
	r := make(map[Kind]string, len(m))
	for s, k := range m {
		r[k] = s
	}
	return r
}

// String は診断表示用の字句名。予約語・記号はその綴り、それ以外は種類の名前を返す。
func (k Kind) String() string {
	if s, ok := keywordNames[k]; ok {
		return s
	}
	if s, ok := symbols[k]; ok {
		return s
	}
	switch k {
	case EOF:
		return "ファイルの終わり"
	case Illegal:
		return "不正な字句"
	case Ident:
		return "識別子"
	case QualifiedName:
		return "修飾名"
	case DocComment:
		return "ドキュメンテーションコメント"
	case String:
		return "文字列"
	case Int:
		return "整数"
	case Float:
		return "小数"
	case Duration:
		return "期間"
	}
	return "不明な字句"
}

func (k Kind) IsKeyword() bool {
	_, ok := keywordNames[k]
	return ok
}

func (k Kind) IsLiteral() bool {
	switch k {
	case String, Int, Float, Duration, True, False:
		return true
	}
	return false
}

// Token は一つの字句。Text は元の綴り（DocComment のみ /** と */ を除いた中身）。
type Token struct {
	Kind Kind
	Text string
	Span source.Span
}
