package sema

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type docContext struct {
	ns        *namespace
	span      source.Span
	params    map[string]bool
	hasParams bool
}

// lowerDoc は DocComment を ir.Doc に下ろし、@param / @throws / @see を解決する（DOC_REQ1 / DOC_REQ2）。
func (a *analyzer) lowerDoc(dc *ast.DocComment, ctx docContext) *ir.Doc {
	doc := &ir.Doc{Body: dc.Body, Summary: firstParagraph(dc.Body)}
	seenParam := map[string]bool{}
	seenThrows := map[string]bool{}
	for i := range dc.Tags {
		tag := &dc.Tags[i]
		switch tag.Kind {
		case ast.DocParam:
			a.lowerDocParam(tag, ctx, doc, seenParam)
		case ast.DocThrows:
			a.lowerDocThrows(tag, ctx, doc, seenThrows)
		case ast.DocSee:
			if r, err := a.resolveName(tag.Name, &scope{ns: ctx.ns}, acAnyDecl); err != nil {
				if a.external(tag.Name.Span.File) {
					continue // 外部プロジェクトの未読み込み宣言を指すタグは無視する
				}
				a.errorf("DOC_REQ1", tag.Name.Span, "@see の %s を解決できない: %s", tag.Name.String(), err.msg)
			} else {
				doc.See = append(doc.See, r.sym.fqn)
			}
		}
	}
	return doc
}

func (a *analyzer) lowerDocParam(tag *ast.DocTag, ctx docContext, doc *ir.Doc, seen map[string]bool) {
	name := tag.Name.String()
	if !ctx.hasParams || !ctx.params[name] {
		if a.external(tag.Name.Span.File) {
			return // 外部プロジェクトの effect は引数を取り込まないため無視する
		}
		a.errorf("DOC_REQ1", tag.Name.Span, "@param の %s は引数名にない", name)
		return
	}
	if seen[name] {
		a.errorf("DOC_REQ2", tag.Name.Span, "@param %s が二度ある", name)
		return
	}
	seen[name] = true
	doc.Params = append(doc.Params, ir.DocParam{Name: name, Text: tag.Text})
}

// lowerDocThrows は @throws の例外名のみ解決する（op の Signature.exceptions との照合は check 側で行う）。
func (a *analyzer) lowerDocThrows(tag *ast.DocTag, ctx docContext, doc *ir.Doc, seen map[string]bool) {
	r, err := a.resolveName(tag.Name, &scope{ns: ctx.ns}, acException)
	if err != nil {
		if a.external(tag.Name.Span.File) {
			return // 外部プロジェクトの未読み込み宣言を指すタグは無視する
		}
		a.errorf("DOC_REQ1", tag.Name.Span, "@throws の %s は例外として解決できない: %s", tag.Name.String(), err.msg)
		return
	}
	if seen[r.sym.fqn] {
		a.errorf("DOC_REQ2", tag.Name.Span, "@throws %s が二度ある", r.sym.fqn)
		return
	}
	seen[r.sym.fqn] = true
	doc.Throws = append(doc.Throws, ir.DocThrows{Exception: r.sym.fqn, Text: tag.Text})
}

func firstParagraph(body string) string {
	body = strings.Trim(body, "\n")
	for _, sep := range []string{"\n\n", "\n\r\n"} {
		if i := strings.Index(body, sep); i >= 0 {
			return strings.TrimSpace(body[:i])
		}
	}
	return strings.TrimSpace(body)
}
