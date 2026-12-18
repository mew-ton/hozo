package rustvalid

import (
	"fmt"
	"regexp/syntax"
	"sort"
	"strings"
	"unicode"
)

// RE2 正規表現 AST を Rust regex クレートと等価な構文へ書き換える（RUSTVALID_REQ5）。

// rustRegex は VALID_REQ5 通過済みの RE2 正規表現を Rust regex 構文へ変換する。
func rustRegex(re string) string {
	tree, err := syntax.Parse(re, syntax.Perl)
	if err != nil {
		panic(fmt.Sprintf("valid の語彙の検査を通った正規表現 %q を、読めない: %v", re, err))
	}
	return render(tree)
}

const meta = `\.+*?()|[]{}^$#&-~`

func char(r rune) string {
	switch {
	case r >= '!' && r <= '~' && strings.ContainsRune(meta, r):
		return `\` + string(r)
	case r >= '!' && r <= '~':
		return string(r)
	}
	return fmt.Sprintf(`\x{%X}`, r)
}

// fold は大文字小文字同一視の単純畳み込み輪を文字クラスへ展開する。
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

// Rust regex はサロゲート（0xD800..=0xDFFF）を文字クラス端に書けないため除外する。
const (
	maxRune        = unicode.MaxRune
	surrogateFirst = 0xD800
	surrogateLast  = 0xDFFF
)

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

// class は文字クラスを出力する（全範囲なら補集合、空なら `[^\x{0}-\x{10FFFF}]`）。
func class(ranges []rune) string {
	ranges = scalars(ranges)
	if len(ranges) == 0 {
		return `[^\x{0}-\x{10FFFF}]`
	}
	negate := ranges[0] == 0 && ranges[len(ranges)-1] == maxRune
	if negate {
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

func group(re *syntax.Regexp) string {
	if atomic(re) {
		return render(re)
	}
	return "(?:" + render(re) + ")"
}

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
