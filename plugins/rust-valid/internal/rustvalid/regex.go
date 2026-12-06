package rustvalid

import (
	"fmt"
	"regexp/syntax"
	"sort"
	"strings"
	"unicode"
)

// このファイルは、pattern の正規表現の書き直し（plugins/rust-valid/spec/rust-valid.hozo の Requirement.RUSTVALID_REQ5 の「pattern」の表。
// 決定 RUSTVALID_ADR4）: 仕様の正規表現を、RE2 の文法（Go の regexp/syntax の Perl の解釈）で木に読み、その木を、クレート regex の文法で、
// 同じ意味になる形だけで書き直す。

// rustRegex は、RE2 の正規表現 re を、クレート regex の文法で書き直したもの。re は、語彙のプラグイン valid の検査（VALID_REQ5）を通った
// もの: 読めなければ、生成器の不具合として、パニックする。
func rustRegex(re string) string {
	tree, err := syntax.Parse(re, syntax.Perl)
	if err != nil {
		panic(fmt.Sprintf("valid の語彙の検査を通った正規表現 %q を、読めない: %v", re, err))
	}
	return render(tree)
}

// meta は、regex のメタ文字（前に \ を置いて、文字そのものにする）。
const meta = `\.+*?()|[]{}^$#&-~`

// char は、文字 r の書き方: ASCII の ! から ~ のうちメタ文字は前に \。ほかの ! から ~ は、そのまま。それ以外は \x{<十六進の大文字>}。
func char(r rune) string {
	switch {
	case r >= '!' && r <= '~' && strings.ContainsRune(meta, r):
		return `\` + string(r)
	case r >= '!' && r <= '~':
		return string(r)
	}
	return fmt.Sprintf(`\x{%X}`, r)
}

// fold は、大文字と小文字を区別しない文字 r: 単純な畳み込みの輪の文字を、小さい順に並べた文字クラス。輪が r だけなら、r。
func fold(r rune) string {
	orbit := []rune{r}
	for f := unicode.SimpleFold(r); f != r; f = unicode.SimpleFold(f) {
		orbit = append(orbit, f)
	}
	if len(orbit) == 1 {
		return char(r)
	}
	sort.Slice(orbit, func(i, j int) bool { return orbit[i] < orbit[j] })
	var b strings.Builder
	b.WriteByte('[')
	for _, f := range orbit {
		b.WriteString(char(f))
	}
	b.WriteByte(']')
	return b.String()
}

// 符号位置の端。サロゲート（0xD800 から 0xDFFF）は、文字列の文字にならない（regex は、文字クラスの端に書けない）。
const (
	maxRune        = unicode.MaxRune
	surrogateFirst = 0xD800
	surrogateLast  = 0xDFFF
)

// scalars は、範囲の列 ranges（lo, hi, lo, hi, …。小さい順）から、サロゲートを除いたもの。
func scalars(ranges []rune) []rune {
	var out []rune
	for i := 0; i+1 < len(ranges); i += 2 {
		lo, hi := ranges[i], ranges[i+1]
		if lo >= surrogateFirst && lo <= surrogateLast {
			lo = surrogateLast + 1
		}
		if hi >= surrogateFirst && hi <= surrogateLast {
			hi = surrogateFirst - 1
		}
		if lo > hi {
			continue
		}
		if lo < surrogateFirst && hi > surrogateLast {
			out = append(out, lo, surrogateFirst-1, surrogateLast+1, hi)
			continue
		}
		out = append(out, lo, hi)
	}
	return out
}

// class は、文字クラス（範囲の列）の書き方。範囲が U+0000 から始まり U+10FFFF で終わるなら、間の文字の [^…]。どの文字にも当たらなければ
// [^\x{0}-\x{10FFFF}]。
func class(ranges []rune) string {
	ranges = scalars(ranges)
	if len(ranges) == 0 {
		return `[^\x{0}-\x{10FFFF}]`
	}
	negate := ranges[0] == 0 && ranges[len(ranges)-1] == maxRune
	if negate {
		// 間の文字（サロゲートの両側だけが間なら、どの文字にも当たる）
		var gaps []rune
		for i := 1; i+1 < len(ranges); i += 2 {
			gaps = append(gaps, ranges[i]+1, ranges[i+1]-1)
		}
		ranges = scalars(gaps)
		if len(ranges) == 0 {
			return `(?s:.)`
		}
	}
	var b strings.Builder
	b.WriteByte('[')
	if negate {
		b.WriteByte('^')
	}
	for i := 0; i+1 < len(ranges); i += 2 {
		b.WriteString(char(ranges[i]))
		if ranges[i+1] != ranges[i] {
			b.WriteString("-" + char(ranges[i+1]))
		}
	}
	b.WriteByte(']')
	return b.String()
}

// atomic は、re の書き方が、そのまま繰り返せる一つのもの（文字一つ、文字クラス、. と、括弧で囲んだ形）か。
func atomic(re *syntax.Regexp) bool {
	switch re.Op {
	case syntax.OpLiteral:
		return len(re.Rune) == 1
	case syntax.OpCharClass, syntax.OpAnyChar, syntax.OpAnyCharNotNL, syntax.OpCapture, syntax.OpBeginLine, syntax.OpEndLine,
		syntax.OpWordBoundary, syntax.OpNoWordBoundary, syntax.OpEmptyMatch:
		return true
	}
	return false
}

// group は、re の書き方。atomic でなければ (?:…) で囲む。
func group(re *syntax.Regexp) string {
	if atomic(re) {
		return render(re)
	}
	return "(?:" + render(re) + ")"
}

// render は、木 re の、regex の書き方。
func render(re *syntax.Regexp) string {
	switch re.Op {
	case syntax.OpNoMatch:
		return `[^\x{0}-\x{10FFFF}]`
	case syntax.OpEmptyMatch:
		return "(?:)"
	case syntax.OpLiteral:
		var b strings.Builder
		for _, r := range re.Rune {
			if re.Flags&syntax.FoldCase != 0 {
				b.WriteString(fold(r))
			} else {
				b.WriteString(char(r))
			}
		}
		return b.String()
	case syntax.OpCharClass:
		return class(re.Rune)
	case syntax.OpAnyCharNotNL:
		return `[^\n]`
	case syntax.OpAnyChar:
		return `(?s:.)`
	case syntax.OpBeginLine:
		return `(?m:^)`
	case syntax.OpEndLine:
		return `(?m:$)`
	case syntax.OpBeginText:
		return `^`
	case syntax.OpEndText:
		return `$`
	case syntax.OpWordBoundary:
		return `(?-u:\b)`
	case syntax.OpNoWordBoundary:
		return `(?-u:\B)`
	case syntax.OpCapture:
		return "(?:" + render(re.Sub[0]) + ")"
	case syntax.OpStar, syntax.OpPlus, syntax.OpQuest, syntax.OpRepeat:
		var op string
		switch re.Op {
		case syntax.OpStar:
			op = "*"
		case syntax.OpPlus:
			op = "+"
		case syntax.OpQuest:
			op = "?"
		default:
			switch {
			case re.Max == re.Min:
				op = fmt.Sprintf("{%d}", re.Min)
			case re.Max < 0:
				op = fmt.Sprintf("{%d,}", re.Min)
			default:
				op = fmt.Sprintf("{%d,%d}", re.Min, re.Max)
			}
		}
		if re.Flags&syntax.NonGreedy != 0 {
			op += "?"
		}
		return group(re.Sub[0]) + op
	case syntax.OpConcat:
		var b strings.Builder
		for _, sub := range re.Sub {
			if sub.Op == syntax.OpAlternate {
				b.WriteString("(?:" + render(sub) + ")")
				continue
			}
			b.WriteString(render(sub))
		}
		return b.String()
	case syntax.OpAlternate:
		parts := make([]string, len(re.Sub))
		for i, sub := range re.Sub {
			parts[i] = render(sub)
		}
		return strings.Join(parts, "|")
	}
	panic(fmt.Sprintf("正規表現の木の、知らない形 %v", re.Op))
}
