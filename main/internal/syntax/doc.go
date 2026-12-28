package syntax

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/main/internal/syntax/token"
)

// parseDocComment は DocComment の中身を本文とタグに分ける。
// タグより後ろの非タグ行は直前タグの説明の続きとし、形の合わないタグ行は SYN_REQ3 にして本文に残す。
func (p *parser) parseDocComment(tok token.Token) *ast.DocComment {
	dc := &ast.DocComment{Span: tok.Span, Raw: tok.Text}
	var body []string
	// 中身は "/**" の 3 バイト後ろから始まる。
	offset := int(tok.Span.Start) + 3
	for _, raw := range strings.SplitAfter(tok.Text, "\n") {
		lineStart := offset
		offset += len(raw)
		line := strings.TrimRight(raw, " \t\r\n")
		text, trimmed := stripDocPrefix(line)
		span := source.Span{File: p.file, Start: source.Offset(lineStart + trimmed), End: source.Offset(lineStart + len(line))}
		if tag, ok := p.parseDocTag(text, span); ok {
			dc.Tags = append(dc.Tags, *tag)
			continue
		}
		if len(dc.Tags) > 0 {
			last := &dc.Tags[len(dc.Tags)-1]
			last.Text += "\n" + text
			if text != "" {
				last.Span.End = span.End
			}
			continue
		}
		body = append(body, text)
	}
	for i := range dc.Tags {
		dc.Tags[i].Text = strings.TrimSpace(dc.Tags[i].Text)
	}
	dc.Body = strings.Trim(strings.Join(body, "\n"), "\n")
	return dc
}

// stripDocPrefix は行頭の空白と "*" および直後の空白一つを落とし、落としたバイト数も返す。
func stripDocPrefix(line string) (string, int) {
	i := 0
	for i < len(line) && (line[i] == ' ' || line[i] == '\t') {
		i++
	}
	if i < len(line) && line[i] == '*' {
		i++
		if i < len(line) && line[i] == ' ' {
			i++
		}
	}
	return line[i:], i
}

func (p *parser) parseDocTag(text string, span source.Span) (*ast.DocTag, bool) {
	fields := strings.Fields(text)
	if len(fields) == 0 || !strings.HasPrefix(fields[0], "@") {
		return nil, false
	}
	var kind ast.DocTagKind
	switch fields[0] {
	case "@param":
		kind = ast.DocParam
	case "@throws":
		kind = ast.DocThrows
	case "@see":
		kind = ast.DocSee
	default:
		return p.parseDocApply(text, fields[0], span)
	}
	if len(fields) < 2 {
		p.errorAt(span, fields[0]+" の後ろに名前がない")
		return nil, false
	}
	// "@param r" の r を "@param" 内の r と取り違えないよう、タグの後ろから探す。
	tagEnd := strings.Index(text, fields[0]) + len(fields[0])
	nameAt := tagEnd + strings.Index(text[tagEnd:], fields[1])
	nameStart := int(span.Start) + nameAt
	// @see は DecoratorRef も許すため、最後の要素のみ予約語を認める（例: @see db.list）。
	name, ok := qualifiedNameOf(fields[1], p.file, nameStart, kind == ast.DocSee)
	if !ok || (kind == ast.DocParam && len(name.Segments) != 1) {
		p.errorAt(span, fields[0]+" の名前の形が正しくない: "+fields[1])
		return nil, false
	}
	tag := &ast.DocTag{Span: span, Kind: kind, Name: name}
	rest := strings.TrimSpace(text[nameAt+len(fields[1]):])
	if kind == ast.DocSee {
		if rest != "" {
			p.errorAt(span, "@see は名前だけを書く")
		}
	} else {
		tag.Text = rest
	}
	return tag, true
}

// parseDocApply はデコレータタグ "@接頭語.名前 文章" を読む。"." を含む DecoratorRef でなければ本文扱い、文章なしは SYN_REQ3。
func (p *parser) parseDocApply(text, head string, span source.Span) (*ast.DocTag, bool) {
	if !strings.Contains(head, ".") {
		return nil, false
	}
	at := strings.Index(text, head)
	name, ok := qualifiedNameOf(head[1:], p.file, int(span.Start)+at+1, true)
	if !ok {
		return nil, false
	}
	rest := strings.TrimSpace(text[at+len(head):])
	if rest == "" {
		p.errorAt(span, head+" の後ろに文章がない（説明のコメントの中のタグは、文章を一つ渡す。引数のないデコレータは、宣言の前に "+head+" と書く。plugins/language/spec/grammar.hozo「ドキュメンテーションコメント」）")
		return nil, false
	}
	return &ast.DocTag{Span: span, Kind: ast.DocApply, Name: name, Text: rest}, true
}

// docDecorators は DocComment 内の DocApply を文字列リテラル 1 引数の Decorator に変換し、ソース順で decorators の前に並べる。
func docDecorators(doc *ast.DocComment, decorators []*ast.Decorator) []*ast.Decorator {
	if doc == nil {
		return decorators
	}
	var out []*ast.Decorator
	for i := range doc.Tags {
		tag := &doc.Tags[i]
		if tag.Kind != ast.DocApply {
			continue
		}
		lit := &ast.Literal{Span: tag.Span, Kind: ast.StringLit, Raw: tag.Text, Str: tag.Text}
		term := &ast.ArgTerm{Span: tag.Span, Literal: lit}
		value := &ast.ArgValue{Span: tag.Span, Terms: []*ast.ArgTerm{term}}
		out = append(out, &ast.Decorator{Span: tag.Span, Name: tag.Name, Args: []*ast.Arg{{Span: tag.Span, Value: value}}, FromDoc: true})
	}
	if out == nil {
		return decorators
	}
	return append(out, decorators...)
}

func firstDocApply(doc *ast.DocComment) *ast.DocTag {
	if doc == nil {
		return nil
	}
	for i := range doc.Tags {
		if doc.Tags[i].Kind == ast.DocApply {
			return &doc.Tags[i]
		}
	}
	return nil
}

// qualifiedNameOf は s を QualifiedName に分解する。keywordLast が true のときのみ末尾セグメントに予約語を許す。
func qualifiedNameOf(s string, file source.FileID, start int, keywordLast bool) (ast.QualifiedName, bool) {
	qn := ast.QualifiedName{Span: source.Span{File: file, Start: source.Offset(start), End: source.Offset(start + len(s))}}
	off := start
	segs := strings.Split(s, ".")
	for i, seg := range segs {
		if !isIdentText(seg) && !(keywordLast && i == len(segs)-1 && isKeywordText(seg)) {
			return qn, false
		}
		qn.Segments = append(qn.Segments, ast.Ident{
			Span: source.Span{File: file, Start: source.Offset(off), End: source.Offset(off + len(seg))},
			Name: seg,
		})
		off += len(seg) + 1
	}
	return qn, true
}

func isIdentText(s string) bool {
	if s == "" || !isIdentStart(s[0]) {
		return false
	}
	for i := 1; i < len(s); i++ {
		if !isIdentChar(s[i]) {
			return false
		}
	}
	_, keyword := token.Keywords[s]
	return !keyword
}

func isKeywordText(s string) bool {
	_, keyword := token.Keywords[s]
	return keyword
}
