package sema

import (
	"strings"
	"unicode"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	syntoken "github.com/mew-ton/hozo/main/internal/syntax/token"
)

// typeName は型の位置に現れる宣言種別か（RES_REQ11 の名前空間分離に対応）。
func (k declKind) typeName() bool {
	return k == kindModel || k == kindScalar || k == kindException || k == kindUnion || k == kindClassify
}

// checkName は組み込み型名衝突（RES_REQ7）と命名規約（NAME_REQ1、語彙は対象外）を検査する。
func (a *analyzer) checkName(s *symbol) {
	upper := s.kind.typeName()
	// 型の位置と match by では組み込み型名を名前解決せず読むため宣言を禁じる（RES_REQ7）。
	if upper && syntoken.IsTypeName(s.name) {
		a.errorf("RES_REQ7", s.nameSpan, "%s の名前に %s は使えない（はじめから宣言されている、型の名前。型の位置では、いつも、その型として読む）", s.kind, s.name)
	}
	if s.vocab {
		return
	}
	a.checkCase(s.name, s.nameSpan, upper, s.kind.String())
}

func (a *analyzer) checkCaseName(s *symbol, name ast.Ident) {
	if s.vocab {
		return
	}
	a.checkCase(name.Name, name.Span, true, "classify のケース")
}

func (a *analyzer) checkCase(name string, span source.Span, upper bool, what string) {
	if name == "" {
		return
	}
	if strings.HasPrefix(name, "_") {
		a.warnf("NAME_REQ1", span, "%s の名前 %s は _ で始めない", what, name)
		return
	}
	first := rune(name[0])
	switch {
	case upper && !unicode.IsUpper(first):
		a.warnf("NAME_REQ1", span, "%s の名前 %s は UpperCamelCase で書く", what, name)
	case !upper && !unicode.IsLower(first):
		a.warnf("NAME_REQ1", span, "%s の名前 %s は lowerCamelCase で書く", what, name)
	}
}
