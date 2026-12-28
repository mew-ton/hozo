package syntax

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/main/internal/syntax/token"
)

// Parse はファイルを構文解析し、構文木と診断（SYN_REQ3）を返す。
// 構文エラーがあっても次の ";" / "}" まで読み飛ばして回復し、読めた宣言を残す。
func Parse(fs *source.FileSet, f source.FileID) (*ast.File, []diag.Diagnostic) {
	src := fs.Content(f)
	toks, diags := lex(f, src)
	p := &parser{file: f, toks: toks, diags: diags}
	file := &ast.File{Span: source.Span{File: f, Start: 0, End: source.Offset(len(src))}}
	for !p.at(token.EOF) {
		file.Decls = append(file.Decls, p.parseDecls(token.EOF)...)
		if p.at(token.RBrace) {
			p.errorAt(p.advance().Span, "対応する「{」のない「}」")
		}
	}
	return file, p.diags
}

type parser struct {
	file  source.FileID
	toks  []token.Token
	pos   int
	diags []diag.Diagnostic
	// openRecords は読みかけのレコードリテラルの "{" 数（skip が文中の "}" をブロック終端と誤認しないため）。
	openRecords int
	// noOnType が true の間、"on" の後ろが QualifiedName（分類.ケース）でなければ OnType として読まず呼出側に委ねる。
	noOnType bool
}

// bailout は回復用 panic のセンチネル（宣言・メンバー・文の単位で recover する）。
type bailout struct{}

func (p *parser) tok() token.Token { return p.toks[p.pos] }

func (p *parser) peek(n int) token.Token {
	if p.pos+n < len(p.toks) {
		return p.toks[p.pos+n]
	}
	return p.toks[len(p.toks)-1]
}

func (p *parser) at(kind token.Kind) bool { return p.tok().Kind == kind }

func (p *parser) atIdent() bool { return p.at(token.Ident) }

func (p *parser) atName() bool { return p.at(token.Ident) || p.at(token.QualifiedName) }

func (p *parser) atContextual(word string) bool { return p.at(token.Ident) && p.tok().Text == word }

func (p *parser) atTypeWord(word string) bool { return p.at(token.Ident) && p.tok().Text == word }

func (p *parser) gotTypeWord(word string) bool {
	if p.atTypeWord(word) {
		p.advance()
		return true
	}
	return false
}

func (p *parser) advance() token.Token {
	t := p.toks[p.pos]
	if p.pos < len(p.toks)-1 {
		p.pos++
	}
	return t
}

func (p *parser) prevEnd() source.Offset {
	if p.pos == 0 {
		return 0
	}
	return p.toks[p.pos-1].Span.End
}

func (p *parser) spanFrom(start source.Offset) source.Span {
	return source.Span{File: p.file, Start: start, End: p.prevEnd()}
}

func (p *parser) expect(kind token.Kind) token.Token {
	if !p.at(kind) {
		p.failExpected("「" + kind.String() + "」")
	}
	return p.advance()
}

func (p *parser) got(kind token.Kind) bool {
	if p.at(kind) {
		p.advance()
		return true
	}
	return false
}

// errorAt は回復せず誤りを記録する（解析を継続できる構文エラー向け）。
func (p *parser) errorAt(span source.Span, message string) {
	p.diags = append(p.diags, syntaxError(span, message))
}

// fail は誤りを記録し bailout で回復点へ抜ける。
func (p *parser) fail(span source.Span, message string) {
	p.errorAt(span, message)
	panic(bailout{})
}

// failLiteral は 64 ビット超過リテラルの LIT_REQ1 を記録して回復へ抜ける。
func (p *parser) failLiteral(span source.Span, message string) {
	p.diags = append(p.diags, codedError("LIT_REQ1", span, message))
	panic(bailout{})
}

// failExpected は期待字句との不一致を報告する（Illegal は字句解析器が報告済みのため重複させない）。
func (p *parser) failExpected(what string) {
	t := p.tok()
	if t.Kind == token.Illegal {
		panic(bailout{})
	}
	p.fail(t.Span, fmt.Sprintf("%sが必要だが%sがある", what, describe(t)))
}

func describe(t token.Token) string {
	switch t.Kind {
	case token.EOF:
		return "ファイルの終わり"
	case token.Ident, token.QualifiedName, token.String, token.Int, token.Float, token.Duration:
		return fmt.Sprintf("%s %s", t.Kind, t.Text)
	case token.DocComment:
		return t.Kind.String()
	}
	return "「" + t.Kind.String() + "」"
}

func (p *parser) recover(fn func()) (ok bool) {
	outer := p.openRecords
	p.openRecords = 0
	defer func() {
		if r := recover(); r != nil {
			if _, is := r.(bailout); !is {
				panic(r)
			}
			p.skip()
			ok = false
		}
		p.openRecords = outer
	}()
	fn()
	return true
}

// skip は構文エラーから次の ";"（消費）・対応のない "}"（非消費）・EOF まで読み飛ばす。
// 途中で開いた "{" は対応する "}" までスキップし、レコードリテラル内（openRecords > 0）では先にそれを閉じる。
func (p *parser) skip() {
	for p.openRecords > 0 && !p.at(token.EOF) {
		switch p.tok().Kind {
		case token.LBrace:
			p.openRecords++
		case token.RBrace:
			p.openRecords--
		}
		p.advance()
	}
	p.openRecords = 0
	depth := 0
	for {
		switch p.tok().Kind {
		case token.EOF:
			return
		case token.Semicolon:
			p.advance()
			if depth == 0 {
				return
			}
		case token.LBrace:
			depth++
			p.advance()
		case token.RBrace:
			if depth == 0 {
				return
			}
			depth--
			p.advance()
			if depth == 0 {
				p.got(token.Semicolon)
				return
			}
		default:
			p.advance()
		}
	}
}

func (p *parser) parseDecls(until token.Kind) []ast.Decl {
	var decls []ast.Decl
	for !p.at(token.EOF) && !p.at(until) {
		if p.at(token.RBrace) {
			// until == EOF 時の余剰 "}" は Parse 側で誤りにする。
			return decls
		}
		before := p.pos
		var d ast.Decl
		if p.recover(func() { d = p.parseDecl() }) && d != nil {
			decls = append(decls, d)
		}
		if p.pos == before {
			// 無限ループ防止のため進まなければ 1 字句捨てる。
			p.advance()
		}
	}
	return decls
}

func (p *parser) parseExported(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator, marks coreMarks) ast.Decl {
	export := p.advance().Span
	if p.at(token.Op) {
		p.failOldFnHead()
	}
	switch p.tok().Kind {
	case token.Fn:
		d := p.parseOp(start, doc, decorators)
		d.Export, d.ExportSpan = true, export
		d.Extern = p.opMarks(marks)
		return d
	case token.Model:
		d := p.parseModel(start, doc, decorators)
		d.Export, d.ExportSpan = true, export
		return d
	case token.Scalar:
		d := p.parseScalar(start, doc, decorators)
		d.Export, d.ExportSpan = true, export
		return d
	case token.Ambient:
		if p.peek(1).Kind == token.Scalar {
			d := p.parseScalar(start, doc, decorators)
			d.Export, d.ExportSpan = true, export
			return d
		}
	case token.Union:
		d := p.parseUnion(start, doc, decorators)
		d.Export, d.ExportSpan = true, export
		return d
	case token.Exception:
		d := p.parseException(start, doc, decorators)
		d.Export, d.ExportSpan = true, export
		return d
	case token.Classify:
		d := p.parseClassify(start, doc, decorators)
		d.Export, d.ExportSpan = true, export
		return d
	case token.Decorator:
		d := p.parseDecoratorDecl(start, doc, decorators, marks)
		d.Export, d.ExportSpan = true, export
		return d
	}
	if p.atContextual("implicit") && p.peek(1).Kind == token.Decorator {
		implicit := p.advance().Span
		d := p.parseDecoratorDecl(start, doc, decorators, marks)
		d.Export, d.ExportSpan = true, export
		p.checkImplicitDecorator(d, implicit)
		return d
	}
	p.fail(export, "export を書けるのは、op（種類を書かない fn）、型の宣言（model、scalar（ambient scalar も）、union、exception、classify）、デコレータの宣言の前だけで、宣言の頭の語の直前に書く（plugins/language/spec/grammar.hozo「ファイルと宣言」）")
	return nil
}

// parseDecl は宣言を一つ読む。Span は DocComment を含まず、最初のデコレータまたは宣言頭から始まる。
func (p *parser) parseDecl() ast.Decl {
	doc := p.parseLeadingDoc()
	start := p.tok().Span.Start
	decorators, marks := p.parseDecorators()
	if p.at(token.DocComment) {
		p.fail(p.tok().Span, "ドキュメンテーションコメントはデコレータの前に置く")
	}
	if !p.at(token.Namespace) && !p.at(token.Bind) {
		decorators = docDecorators(doc, decorators)
	}
	if p.at(token.Export) {
		return p.parseExported(start, doc, decorators, marks)
	}
	switch p.tok().Kind {
	case token.Namespace:
		if len(decorators) > 0 {
			p.fail(decorators[0].Span, "namespace にデコレータは付けられない（plugins/language/spec/grammar.hozo「決めたこと」）")
		}
		if tag := firstDocApply(doc); tag != nil {
			p.errorAt(tag.Span, "namespace にデコレータは付けられない（説明のコメントの中の、デコレータのタグも、同じ。plugins/language/spec/grammar.hozo「ドキュメンテーションコメント」）")
		}
		return p.parseNamespace(start, doc)
	case token.Bind:
		if doc != nil {
			p.fail(doc.Span, "bind に説明は付けられない。付く先のないドキュメンテーションコメント")
		}
		if len(decorators) > 0 {
			p.fail(decorators[0].Span, "bind にデコレータは付けられない")
		}
		return p.parseBind(start)
	case token.Model:
		return p.parseModel(start, doc, decorators)
	case token.Scalar:
		return p.parseScalar(start, doc, decorators)
	case token.Union:
		return p.parseUnion(start, doc, decorators)
	case token.State:
		return p.parseState(start, doc, decorators)
	case token.Fn:
		d := p.parseOp(start, doc, decorators)
		d.Extern = p.opMarks(marks)
		return d
	case token.Op:
		p.failOldFnHead()
	case token.Exception:
		return p.parseException(start, doc, decorators)
	case token.Effect:
		return p.parseEffect(start, doc, decorators)
	case token.Read:
		return p.parseRead(start, doc, decorators)
	case token.Classify:
		return p.parseClassify(start, doc, decorators)
	case token.Decorator:
		return p.parseDecoratorDecl(start, doc, decorators, marks)
	case token.Ambient:
		if p.peek(1).Kind == token.Scalar {
			return p.parseScalar(start, doc, decorators)
		}
		return p.parseAmbient(start, doc, decorators)
	}
	if p.atContextual("implicit") {
		switch p.peek(1).Kind {
		case token.Fn, token.Read, token.Effect, token.Decorator:
			return p.parseImplicit(start, doc, decorators, marks)
		}
	}
	if p.atContextual("condition") {
		p.fail(p.tok().Span, "condition の宣言は書けない。両側に名前を付けた classify で書く（classify C of T { <成り立つ側>; <成り立たない側>; }。plugins/language/spec/grammar.hozo「classify」）")
	}
	if doc != nil && len(decorators) == 0 {
		p.fail(doc.Span, "付く先のないドキュメンテーションコメント（plugins/language/spec/grammar.hozo「決めたこと」）")
	}
	p.failExpected("宣言")
	return nil
}

func (p *parser) parseImplicit(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator, marks coreMarks) ast.Decl {
	implicit := p.advance().Span
	switch p.tok().Kind {
	case token.Decorator:
		d := p.parseDecoratorDecl(start, doc, decorators, marks)
		p.checkImplicitDecorator(d, implicit)
		return d
	case token.Read:
		return p.parseImplicitRead(start, doc, decorators)
	case token.Effect:
		return p.parseImplicitEffect(start, doc, decorators)
	}
	o := p.parseOp(start, doc, decorators)
	o.Implicit, o.ImplicitSpan = true, implicit
	for _, c := range o.Clauses {
		if _, ok := c.(*ast.ThrowsClause); !ok {
			p.errorAt(c.NodeSpan(), fmt.Sprintf("implicit fn %s に書ける節は throws だけ（reads、effects、calls は書けない。plugins/language/spec/grammar.hozo「op」）", o.Name.Name))
		}
	}
	if o.Body != nil {
		p.errorAt(o.Body.Span, fmt.Sprintf("implicit fn %s は本体を持てない（本物は、プラグインのランタイムが持つ。plugins/language/spec/grammar.hozo「op」）", o.Name.Name))
		o.Body = nil
	}
	return o
}

func (p *parser) checkImplicitDecorator(d *ast.DecoratorDecl, implicit source.Span) {
	d.Implicit = true
	switch {
	case !d.Fn || d.Alias != nil:
		p.errorAt(implicit, "implicit を付けられるデコレータの宣言は decorator fn だけ（implicit decorator fn 名前(…); と書く。plugins/language/spec/grammar.hozo「decorator の宣言」）")
	case d.Body != nil:
		p.errorAt(d.Body.Span, "implicit decorator fn は本体を持てない（plugins/language/spec/grammar.hozo「decorator の宣言」）")
	case d.Wrapped != nil:
		p.errorAt(d.Wrapped.Span, "implicit decorator fn は包んだ関数の引数を持てない（plugins/language/spec/grammar.hozo「decorator の宣言」）")
	}
}

func (p *parser) parseImplicitRead(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.ReadDecl {
	p.expect(token.Read)
	p.expectFn("read")
	r := &ast.ReadDecl{Doc: doc, Decorators: decorators, Implicit: true, Name: p.parseIdent()}
	r.Params = p.parseOpParams()
	if ret := p.parseFnType("implicit read fn " + r.Name.Name); ret != nil {
		r.Return = ret
		r.Result = ret.Type
	}
	switch p.tok().Kind {
	case token.Reads, token.Throws, token.Effects, token.Catches, token.Calls:
		p.fail(p.tok().Span, fmt.Sprintf("implicit read fn %s に %s の節は書けない（読む状態は、付けた先の read fn から引き継ぐ。plugins/language/spec/grammar.hozo「関数の宣言」）", r.Name.Name, p.tok().Text))
	}
	p.expect(token.Semicolon)
	r.Span = p.spanFrom(start)
	return r
}

func (p *parser) parseImplicitEffect(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.EffectDecl {
	p.expect(token.Effect)
	p.expectFn("effect")
	e := &ast.EffectDecl{Doc: doc, Decorators: decorators, Implicit: true, Name: p.parseIdent()}
	e.Params = p.parseOpParams()
	e.Return = p.parseFnType("implicit effect fn " + e.Name.Name)
	if p.at(token.Throws) {
		e.Throws = p.parseEffectThrows(e.Name.Name)
	}
	switch p.tok().Kind {
	case token.Reads, token.Effects, token.Catches, token.Calls:
		p.fail(p.tok().Span, fmt.Sprintf("implicit effect fn %s に %s の節は書けない（宛先は、付けた先の effect fn から引き継ぐ。plugins/language/spec/grammar.hozo「関数の宣言」）", e.Name.Name, p.tok().Text))
	}
	p.expect(token.Semicolon)
	e.Span = p.spanFrom(start)
	return e
}

func (p *parser) expectFn(kind string) {
	if p.at(token.Fn) {
		p.advance()
		return
	}
	if p.atIdent() {
		name := p.tok().Text
		p.fail(p.tok().Span, fmt.Sprintf("%s %s(…) という書き方はなくなった。関数の宣言の頭は fn で、種類は、その前に書く（%s fn %s(…) と書く。plugins/language/spec/grammar.hozo「関数の宣言」）", kind, name, kind, name))
	}
	p.failExpected("fn（" + kind + " fn 名前(…) と書く）")
}

func (p *parser) failOldFnHead() {
	op := p.tok().Span
	if p.peek(1).Kind == token.Fn {
		p.fail(op, "op fn とは書かない。種類を書かない fn が op（fn 名前(…) と書く。plugins/language/spec/grammar.hozo「関数の宣言」）")
	}
	name := "名前"
	if n := p.peek(1); n.Kind == token.Ident {
		name = n.Text
	}
	p.fail(op, fmt.Sprintf("op %s(…) という書き方はなくなった。関数の宣言の頭は fn（fn %s(…) と書く。plugins/language/spec/grammar.hozo「関数の宣言」）", name, name))
}

// parseLeadingDoc は先頭の DocComment を読む（連続した場合は最後の 1 つ以外を誤りにする）。
func (p *parser) parseLeadingDoc() *ast.DocComment {
	var doc *ast.DocComment
	for p.at(token.DocComment) {
		if doc != nil {
			p.errorAt(doc.Span, "付く先のないドキュメンテーションコメント（plugins/language/spec/grammar.hozo「決めたこと」）")
		}
		doc = p.parseDocComment(p.advance())
	}
	return doc
}

// coreMarks はデコレータ適用の列から分離した核の印。
type coreMarks struct {
	repeatable *source.Span
	entry      *source.Span
	hint       *source.Span
	fakeable   *source.Span
	// external は旧 @external 移行エラー用（throws を outer throws 扱いで回復する）。
	external *source.Span
	extern   *ast.ExternMark
}

// decoratorMarks はデコレータの宣言にだけ付く核の印（SYN_REQ3）。並びは診断を出す順。
var decoratorMarks = []string{"repeatable", "entry", "hint", "fakeable"}

var coreMarkNames = func() map[string]bool {
	names := map[string]bool{"external": true}
	for _, mark := range decoratorMarks {
		names[mark] = true
	}
	return names
}()

func (m *coreMarks) slot(mark string) **source.Span {
	switch mark {
	case "repeatable":
		return &m.repeatable
	case "entry":
		return &m.entry
	case "hint":
		return &m.hint
	case "fakeable":
		return &m.fakeable
	}
	return &m.external
}

func (m *coreMarks) each(f func(mark string, span source.Span)) {
	for _, mark := range append(decoratorMarks[:len(decoratorMarks):len(decoratorMarks)], "external") {
		if sp := *m.slot(mark); sp != nil {
			f(mark, *sp)
		}
	}
}

// parseDecorators はデコレータ適用列を読む。核の印は列に入れず coreMarks で返す。
func (p *parser) parseDecorators() ([]*ast.Decorator, coreMarks) {
	var decorators []*ast.Decorator
	var marks coreMarks
	for p.at(token.At) {
		start := p.advance().Span.Start
		name := p.parseDecoratorRef()
		if name.String() == "extern" {
			p.parseExternMark(start, &marks)
			continue
		}
		if mark := name.String(); coreMarkNames[mark] {
			if p.at(token.LParen) {
				p.fail(p.tok().Span, "@"+mark+" は引数を取らない")
			}
			s := p.spanFrom(start)
			slot := marks.slot(mark)
			if *slot != nil {
				p.fail(s, "@"+mark+" を二度書いている（plugins/language/spec/grammar.hozo「decorator の宣言」）")
			}
			if !p.at(token.Decorator) && !p.atCoreMark() && !(p.at(token.Export) && p.peek(1).Kind == token.Decorator) {
				p.fail(s, "@"+mark+" はデコレータの宣言の直前にだけ書ける（plugins/language/spec/grammar.hozo「decorator の宣言」）")
			}
			*slot = &s
			continue
		}
		d := &ast.Decorator{Name: name}
		if p.at(token.LParen) {
			d.Args = p.parseArgs()
		}
		d.Span = p.spanFrom(start)
		decorators = append(decorators, d)
	}
	return decorators, marks
}

func (p *parser) opMarks(marks coreMarks) *ast.ExternMark {
	marks.each(func(mark string, span source.Span) {
		p.errorAt(span, "@"+mark+" はデコレータの宣言の直前にだけ書ける（plugins/language/spec/grammar.hozo「decorator の宣言」）")
	})
	return marks.extern
}

func (p *parser) parseExternMark(start source.Offset, marks *coreMarks) {
	if !p.at(token.LParen) {
		p.fail(p.tok().Span, "@extern は、既存のコードの場所を、文字列一つで取る（@extern(\"legacy/orders.go:Save\") と書く。plugins/language/spec/grammar.hozo「op」）")
	}
	p.advance()
	if !p.at(token.String) {
		p.failExpected("@extern の引数の文字列")
	}
	lit := p.parseLiteral()
	p.expect(token.RParen)
	m := &ast.ExternMark{Span: p.spanFrom(start), Value: lit.Str}
	if marks.extern != nil {
		p.fail(m.Span, "@extern を二度書いている（plugins/language/spec/grammar.hozo「op」）")
	}
	if p.at(token.At) && !p.atCoreMark() {
		p.fail(p.tok().Span, "デコレータの適用は、@extern の前に書く（plugins/language/spec/grammar.hozo「op」）")
	}
	if !p.at(token.Fn) && !(p.at(token.Export) && p.peek(1).Kind == token.Fn) {
		p.fail(m.Span, "@extern は op の宣言（fn か export fn）の直前にだけ書ける（デコレータの適用は、その前に書く。plugins/language/spec/grammar.hozo「op」）")
	}
	marks.extern = m
}

func (p *parser) atCoreMark() bool {
	if !p.at(token.At) {
		return false
	}
	next := p.peek(1)
	return next.Kind == token.Ident && (coreMarkNames[next.Text] || next.Text == "extern")
}

func (p *parser) parseArgs() []*ast.Arg {
	p.expect(token.LParen)
	args := []*ast.Arg{}
	named := false
	for !p.at(token.RParen) {
		a := p.parseArg()
		if a.Name != nil {
			named = true
		} else if named {
			p.errorAt(a.Span, "名前で渡す引数の後ろに位置で渡す引数は書けない（plugins/language/spec/grammar.hozo「決めたこと」）")
		}
		args = append(args, a)
		if !p.got(token.Comma) {
			break
		}
	}
	p.expect(token.RParen)
	return args
}

func (p *parser) parseArg() *ast.Arg {
	start := p.tok().Span.Start
	a := &ast.Arg{}
	// 引数名は Param 名のため予約語不可（parseIdent で弾く）。
	if (p.atIdent() || p.tok().Kind.IsKeyword()) && p.peek(1).Kind == token.Colon {
		id := p.parseIdent()
		a.Name = &id
		p.advance()
	}
	a.Value = p.parseArgValue()
	a.Span = p.spanFrom(start)
	return a
}

func (p *parser) parseArgValue() *ast.ArgValue {
	start := p.tok().Span.Start
	v := &ast.ArgValue{}
	if p.got(token.LBracket) {
		v.IsList = true
		v.List = []*ast.ArgValue{}
		for !p.at(token.RBracket) {
			v.List = append(v.List, p.parseArgValue())
			if !p.got(token.Comma) {
				break
			}
		}
		p.expect(token.RBracket)
	} else {
		v.Terms = append(v.Terms, p.parseArgTerm())
		for p.got(token.Pipe) {
			v.Terms = append(v.Terms, p.parseArgTerm())
		}
	}
	v.Span = p.spanFrom(start)
	return v
}

func (p *parser) parseArgTerm() *ast.ArgTerm {
	t := &ast.ArgTerm{}
	switch {
	case p.tok().Kind.IsLiteral():
		t.Literal = p.parseLiteral()
		t.Span = t.Literal.Span
	case p.atName():
		qn := p.parseQualifiedName()
		t.Name = &qn
		t.Span = qn.Span
	default:
		p.failExpected("引数の値（リテラルか名前）")
	}
	return t
}

func (p *parser) parseNamespace(start source.Offset, doc *ast.DocComment) *ast.NamespaceDecl {
	p.expect(token.Namespace)
	ns := &ast.NamespaceDecl{Doc: doc, Name: p.parseQualifiedName()}
	p.expect(token.LBrace)
	ns.Decls = p.parseDecls(token.RBrace)
	if !p.at(token.RBrace) {
		p.errorAt(p.tok().Span, fmt.Sprintf("namespace %s の「}」がない", ns.Name.String()))
	} else {
		p.advance()
	}
	ns.Span = p.spanFrom(start)
	return ns
}

func (p *parser) parseBind(start source.Offset) *ast.BindDecl {
	p.expect(token.Bind)
	b := &ast.BindDecl{Name: p.parseIdent()}
	p.expect(token.To)
	b.Target = p.parseQualifiedName()
	p.expect(token.Dot)
	switch p.tok().Kind {
	case token.Star:
		p.advance()
	case token.StarStar:
		p.advance()
		b.Deep = true
	default:
		p.failExpected("「*」か「**」")
	}
	p.expect(token.Semicolon)
	b.Span = p.spanFrom(start)
	return b
}

func (p *parser) parseModel(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.ModelDecl {
	p.expect(token.Model)
	m := &ast.ModelDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	if p.atContextual("is") {
		p.fail(p.tok().Span, fmt.Sprintf("model %s is ... omit ... は書けない。model %s extends 元の model { override フィールド: never; } と書く（plugins/language/spec/grammar.hozo「model」）", m.Name.Name, m.Name.Name))
	}
	if p.got(token.Extends) {
		base := p.parseQualifiedName()
		m.Extends = &base
	}
	if !p.at(token.LBrace) {
		if m.Extends != nil {
			p.failExpected("「{」")
		}
		p.failExpected("「{」か「extends」")
	}
	m.Body = p.parseModelBody(indexDeclared)
	if idx := m.Body.Index; idx != nil && m.Extends != nil {
		p.errorAt(idx.Span, "extends を持つ model に、インデックスは書けない（インデックスの model は、継承できない。plugins/language/spec/grammar.hozo「model」）")
	}
	m.Span = p.spanFrom(start)
	return m
}

type indexPlace int

const (
	indexDeclared indexPlace = iota
	indexInline
)

// parseModelBody は model 本体（メンバー列または Index 1 つ）を読む。誤りのある Index も最初の 1 つは残す。
func (p *parser) parseModelBody(place indexPlace) *ast.ModelBody {
	start := p.expect(token.LBrace).Span.Start
	body := &ast.ModelBody{Fields: []*ast.Field{}}
	mixed := false
	p.parseMembers(func() {
		f, o, idx := p.parseMember()
		if f != nil {
			body.Fields = append(body.Fields, f)
		}
		if o != nil {
			body.Overrides = append(body.Overrides, o)
		}
		switch {
		case idx == nil:
		case place == indexInline:
			p.errorAt(idx.Span, "その場で書く model に、インデックスは書けない。インデックスの model は、名前を付けて宣言する（plugins/language/spec/grammar.hozo「model」）")
		case body.Index != nil:
			p.errorAt(idx.Span, "インデックスは、一つの model に一つだけ（plugins/language/spec/grammar.hozo「model」）")
		default:
			body.Index = idx
		}
		if !mixed && body.Index != nil && len(body.Fields)+len(body.Overrides) > 0 {
			mixed = true
			p.errorAt(body.Index.Span, "インデックスと、フィールドは、一つの model に混ぜられない。本体は、フィールドの並びか、インデックス一つ（plugins/language/spec/grammar.hozo「model」）")
		}
	})
	p.expect(token.RBrace)
	body.Span = p.spanFrom(start)
	return body
}

func (p *parser) parseMembers(parseOne func()) (dropped bool) {
	for !p.at(token.RBrace) && !p.at(token.EOF) {
		before := p.pos
		if !p.recover(parseOne) {
			dropped = true
		}
		if p.pos == before {
			p.advance()
		}
	}
	return dropped
}

// parseMember は Field / Override / Index のいずれかを読む。
// 先頭の override は直後が ":" ならフィールド名、それ以外は Override とみなす。
func (p *parser) parseMember() (*ast.Field, *ast.Override, *ast.Index) {
	doc := p.parseLeadingDoc()
	start := p.tok().Span.Start
	decorators, marks := p.parseDecorators()
	decorators = docDecorators(doc, decorators)
	// parseDecorators は直後が decorator なら核の印を通すが、ここではフィールド名として扱う。
	marks.each(func(mark string, span source.Span) {
		p.fail(span, "@"+mark+" はデコレータの宣言の直前にだけ書ける（plugins/language/spec/grammar.hozo「decorator の宣言」）")
	})
	if doc != nil && p.at(token.RBrace) {
		p.fail(doc.Span, "付く先のないドキュメンテーションコメント（plugins/language/spec/grammar.hozo「決めたこと」）")
	}
	if p.at(token.LBracket) {
		if doc != nil || len(decorators) > 0 {
			p.errorAt(p.tok().Span, "インデックスには、デコレータも、説明も、付けられない。model の宣言に付ける（plugins/language/spec/grammar.hozo「model」）")
		}
		p.advance()
		idx := &ast.Index{Name: p.parseFieldName()}
		p.expect(token.Colon)
		idx.Key = p.parseType()
		p.expect(token.RBracket)
		p.expect(token.Colon)
		idx.Value = p.parseType()
		p.expect(token.Semicolon)
		idx.Span = p.spanFrom(start)
		return nil, nil, idx
	}
	if p.at(token.Override) && p.peek(1).Kind != token.Colon {
		p.advance()
		o := &ast.Override{Doc: doc, Decorators: decorators, Name: p.parseFieldName()}
		if p.got(token.Colon) {
			if p.atTypeWord(token.NeverName) {
				o.Never, o.NeverSpan = true, p.advance().Span
			} else {
				o.Type = p.parseType()
			}
		}
		if p.at(token.Assign) {
			p.failFieldDefault(o.Name)
		}
		p.expect(token.Semicolon)
		o.Span = p.spanFrom(start)
		return nil, o, nil
	}
	f := &ast.Field{Doc: doc, Decorators: decorators, Name: p.parseFieldName()}
	p.expect(token.Colon)
	f.Type = p.parseType()
	if p.at(token.Assign) {
		p.failFieldDefault(f.Name)
	}
	p.expect(token.Semicolon)
	f.Span = p.spanFrom(start)
	return f, nil, nil
}

func (p *parser) failFieldDefault(name ast.Ident) {
	p.fail(p.tok().Span, fmt.Sprintf("フィールド %s に既定値は書けない。値がないときに何を入れるかは、境界のデコレータで言う（@http.default(値)、@cli.default(値)。plugins/language/spec/grammar.hozo「model」）", name.Name))
}

func (p *parser) parseScalar(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.ScalarDecl {
	ambient := p.got(token.Ambient)
	p.expect(token.Scalar)
	s := &ast.ScalarDecl{Doc: doc, Decorators: decorators, Ambient: ambient, Name: p.parseIdent()}
	if ambient && p.got(token.Semicolon) {
		s.Span = p.spanFrom(start)
		return s
	}
	if ambient && !p.at(token.Extends) {
		p.failExpected("「extends」か「;」")
	}
	p.expect(token.Extends)
	s.Base = p.parseType()
	p.expect(token.Semicolon)
	s.Span = p.spanFrom(start)
	return s
}

func (p *parser) parseUnion(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.UnionDecl {
	p.expect(token.Union)
	u := &ast.UnionDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent(), Members: []*ast.UnionMember{}}
	p.expect(token.LBrace)
	p.parseMembers(func() {
		u.Members = append(u.Members, p.parseUnionMember())
	})
	p.expect(token.RBrace)
	u.Span = p.spanFrom(start)
	return u
}

func (p *parser) parseUnionMember() *ast.UnionMember {
	m := &ast.UnionMember{Doc: p.parseLeadingDoc()}
	if tag := firstDocApply(m.Doc); tag != nil {
		p.errorAt(tag.Span, "union のアームにデコレータは付けられない（説明のコメントの中の、デコレータのタグも、同じ。plugins/language/spec/grammar.hozo「ドキュメンテーションコメント」）")
	}
	start := p.tok().Span.Start
	if m.Doc != nil && p.at(token.RBrace) {
		p.fail(m.Doc.Span, "付く先のないドキュメンテーションコメント（plugins/language/spec/grammar.hozo「決めたこと」）")
	}
	if p.atIdent() && p.peek(1).Kind == token.Colon {
		arm := p.parseIdent()
		m.Arm = &arm
		p.advance()
		m.Type = p.parseArmType()
	} else {
		if !p.atName() {
			p.failExpected("ユニオンのメンバー（アームの名前か宣言の名前）")
		}
		target := p.parseQualifiedName()
		m.Target = &target
	}
	p.expect(token.Semicolon)
	m.Span = p.spanFrom(start)
	return m
}

func (p *parser) parseArmType() *ast.ArmType {
	a := &ast.ArmType{}
	if p.at(token.LBrace) {
		a.Body = p.parseModelBody(indexInline)
		a.Span = a.Body.Span
	} else {
		a.Type = p.parseType()
		a.Span = a.Type.NodeSpan()
	}
	return a
}

func (p *parser) parseState(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.StateDecl {
	p.expect(token.State)
	s := &ast.StateDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	p.expect(token.Colon)
	s.Type = p.parseType()
	p.expect(token.Semicolon)
	s.Span = p.spanFrom(start)
	return s
}

func (p *parser) parseException(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.ExceptionDecl {
	p.expect(token.Exception)
	e := &ast.ExceptionDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	if p.at(token.LParen) {
		open := p.tok().Span
		e.Params = p.parseOpParams()
		if len(e.Params) == 0 {
			p.errorAt(source.Span{File: open.File, Start: open.Start, End: p.prevEnd()}, fmt.Sprintf("引数のない例外は括弧を書かない（exception %s; と書く。plugins/language/spec/grammar.hozo「exception / effect / read」）", e.Name.Name))
		}
	}
	if p.at(token.Colon) {
		colon := p.advance().Span
		if p.at(token.LBrace) {
			p.fail(p.tok().Span, fmt.Sprintf("例外の形には、その場で書く model は書けない。model を宣言して、その名前を書く（exception %s: T { return …; }。plugins/language/spec/grammar.hozo「exception / effect / read」）", e.Name.Name))
		}
		e.Shape = p.parseType()
		if !p.at(token.LBrace) {
			p.fail(colon, fmt.Sprintf("exception %s: T; という書き方はなくなった。運ぶ値は引数で書く（exception %s(value: T);）か、形の値を作る本体を書く（exception %s: T { return …; }。plugins/language/spec/grammar.hozo「exception / effect / read」）", e.Name.Name, e.Name.Name, e.Name.Name))
		}
		e.Body = p.parseBlock()
		e.Span = p.spanFrom(start)
		return e
	}
	p.expect(token.Semicolon)
	e.Span = p.spanFrom(start)
	return e
}

func (p *parser) parseAmbient(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.AmbientDecl {
	p.expect(token.Ambient)
	a := &ast.AmbientDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	p.expect(token.Colon)
	a.Type = p.parseType()
	if p.at(token.Assign) {
		p.fail(p.tok().Span, fmt.Sprintf("ambient %s に、値は書けない。値は、実装が与える（plugins/language/spec/grammar.hozo「ambient」）", a.Name.Name))
	}
	p.expect(token.Semicolon)
	a.Span = p.spanFrom(start)
	return a
}

// parseFnType は関数引数 ")" の後ろの ":" と戻り値を読む（省略時は nil）。節本体は呼出側が読む。
func (p *parser) parseFnType(head string) *ast.ReturnType {
	if !p.at(token.Colon) {
		switch p.tok().Kind {
		case token.Throws, token.Reads, token.Effects, token.Calls:
			clause := p.tok().Text
			p.fail(p.tok().Span, fmt.Sprintf("「)」の後ろに、戻り値か節を書くなら、「:」で始める（%s(…): %s … と書く。plugins/language/spec/grammar.hozo「関数の宣言」）", head, clause))
		}
		return nil
	}
	colon := p.advance().Span
	switch p.tok().Kind {
	case token.Throws, token.Reads, token.Effects, token.Calls, token.Catches, token.On:
		return nil
	case token.Semicolon, token.LBrace:
		p.fail(colon, fmt.Sprintf("「:」の後ろに、戻り値か節が要る。何も書かないなら、「:」も書かない（%s(…); か %s(…) { … } と書く。plugins/language/spec/grammar.hozo「関数の宣言」）", head, head))
	}
	p.noOnType = true
	defer func() { p.noOnType = false }()
	return p.parseReturnType()
}

func (p *parser) failStateTouchingClause(kind, name, want string) {
	switch p.tok().Kind {
	case token.Throws, token.Catches:
		if kind == "effect" && p.at(token.Throws) {
			return // effect fn は effects の前に throws を書ける
		}
		if kind == "effect" {
			p.fail(p.tok().Span, fmt.Sprintf("effect fn %s に %s の節は書けない（効果に書ける節は、throws と effects。plugins/language/spec/grammar.hozo「関数の宣言」）", name, p.tok().Text))
		}
		p.fail(p.tok().Span, fmt.Sprintf("read fn %s に %s の節は書けない（read は、例外を投げない。plugins/language/spec/check.hozo「状態に触れるもの」）", name, p.tok().Text))
	case token.On:
		p.fail(p.tok().Span, fmt.Sprintf("%s fn %s(…) on … という書き方はなくなった。状態との関係は、%s で書く（%s fn %s(…): … %s … と書く。plugins/language/spec/grammar.hozo「exception / effect / read」）", kind, name, want, kind, name, want))
	}
}

// parseEffect は effect 宣言を読む。戻り値の妥当性（void のみ可）は意味解析（TYPE_REQ17）で検査する。
func (p *parser) parseEffect(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.EffectDecl {
	p.expect(token.Effect)
	p.expectFn("effect")
	e := &ast.EffectDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	if !p.at(token.LParen) {
		p.fail(p.tok().Span, fmt.Sprintf("effect fn %s の名前の後ろに、引数の括弧が要る（引数がなくても effect fn %s(): effects … と書く。plugins/language/spec/grammar.hozo「exception / effect / read」）", e.Name.Name, e.Name.Name))
	}
	e.Params = p.parseOpParams()
	p.failStateTouchingClause("effect", e.Name.Name, "effects")
	e.Return = p.parseFnType("effect fn " + e.Name.Name)
	p.failStateTouchingClause("effect", e.Name.Name, "effects")
	if p.at(token.Throws) {
		e.Throws = p.parseEffectThrows(e.Name.Name)
	}
	if !p.at(token.Effects) {
		p.failExpected(fmt.Sprintf("「: effects 宛先」（effect fn %s(…): effects 状態.操作; と書く）", e.Name.Name))
	}
	p.advance()
	if p.atName() && p.peek(1).Kind == token.Colon {
		p.fail(p.peek(1).Span, "状態の遷移を、宛先の後ろの「:」で書く形はなくなった。as で書く（effects C as A -> B と書く。plugins/language/spec/grammar.hozo「exception / effect / read」）")
	}
	if p.atTransitionTarget() {
		e.Transition = p.parseTransition()
	} else {
		ref := p.parseStateOpRef()
		e.On = &ref
		if p.at(token.As) {
			e.Row = p.parseRowClause()
		}
	}
	if p.at(token.Comma) {
		p.fail(p.tok().Span, fmt.Sprintf("effect fn %s の宛先は、一つだけ（plugins/language/spec/grammar.hozo「exception / effect / read」）", e.Name.Name))
	}
	if p.at(token.Throws) {
		p.fail(p.tok().Span, fmt.Sprintf("effect fn %s の throws は、effects の前に書く（effect fn %s(…): throws E effects 宛先; と書く。plugins/language/spec/grammar.hozo「関数の宣言」）", e.Name.Name, e.Name.Name))
	}
	p.expect(token.Semicolon)
	e.Span = p.spanFrom(start)
	return e
}

func (p *parser) parseEffectThrows(name string) *ast.ThrowsClause {
	start := p.expect(token.Throws).Span.Start
	c := &ast.ThrowsClause{Exceptions: p.parseNameList("throws")}
	c.Span = p.spanFrom(start)
	switch p.tok().Kind {
	case token.Prevents, token.Keeps:
		p.fail(p.tok().Span, fmt.Sprintf("effect fn %s の throws に、%s の節は書けない（効果が例外を投げたとき、その効果は、いつも、起きていない。plugins/language/spec/check.hozo「状態に触れるもの」）", name, p.tok().Text))
	case token.Throws:
		p.fail(p.tok().Span, fmt.Sprintf("effect fn %s の throws は、一つだけ（例外は「,」で並べる: throws A, B。plugins/language/spec/grammar.hozo「関数の宣言」）", name))
	}
	return c
}

// atTransitionTarget は末尾が StateOp でなく直後が as なら状態遷移の頭とみなす（post/put/delete 末尾は常に StateOpRef）。
func (p *parser) atTransitionTarget() bool {
	if !p.atName() || p.peek(1).Kind != token.As {
		return false
	}
	if p.at(token.QualifiedName) {
		text := p.tok().Text
		switch text[strings.LastIndexByte(text, '.')+1:] {
		case "post", "put", "delete":
			return false
		}
	}
	return true
}

func (p *parser) parseRowClause() *ast.RowClause {
	const removed = "行の遷移の、前のケースは、行の引数の型で言い（order: Order on C.A | C.B）、as には、後のケースだけを書く（effects s.put as C.D。plugins/language/spec/grammar.hozo「exception / effect / read」）"
	start := p.tok().Span.Start
	r := &ast.RowClause{AsSpan: p.expect(token.As).Span}
	afterStart := p.tok().Span.Start
	switch {
	case p.at(token.Any):
		p.fail(p.tok().Span, "行の遷移に any は書けない。前がどのケースでもよければ、行の引数を絞り込まない。後のケースを言わないなら、as を書かない（put で、後のケースを約束しないなら as else）。"+removed)
	case p.got(token.Else):
		r.After.Else = true
	default:
		c := p.parseRowCase()
		r.After.Case = &c
	}
	r.After.Span = p.spanFrom(afterStart)
	switch p.tok().Kind {
	case token.ThinArrow:
		p.fail(p.tok().Span, "行の遷移の矢印（as <前> -> <後>）はなくなった。"+removed)
	case token.Comma, token.Pipe:
		p.fail(p.tok().Span, "行の遷移の as に書けるケースは、一つだけ（効果の後のケース）。"+removed)
	}
	r.Span = p.spanFrom(start)
	return r
}

func (p *parser) parseRowCase() ast.QualifiedName {
	if p.atIdent() {
		p.fail(p.tok().Span, fmt.Sprintf("行の遷移のケースは、分類の名前から書く（<分類>.%s。plugins/language/spec/grammar.hozo「exception / effect / read」）", p.tok().Text))
	}
	if !p.at(token.QualifiedName) {
		p.failExpected("行の遷移のケース（<分類>.<ケース> か、else）")
	}
	return p.parseQualifiedName()
}

// parseRead は read 宣言を読む。戻り値の妥当性（省略・void・never 不可）は意味解析（TYPE_REQ17）で検査する。
func (p *parser) parseRead(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.ReadDecl {
	p.expect(token.Read)
	p.expectFn("read")
	r := &ast.ReadDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	if !p.at(token.LParen) {
		p.fail(p.tok().Span, fmt.Sprintf("read fn %s の名前の後ろに、引数の括弧が要る（read fn %s(…): T reads 状態; と書く。plugins/language/spec/grammar.hozo「exception / effect / read」）", r.Name.Name, r.Name.Name))
	}
	r.Params = p.parseOpParams()
	p.failStateTouchingClause("read", r.Name.Name, "reads")
	if ret := p.parseFnType("read fn " + r.Name.Name); ret != nil {
		r.Return = ret
		r.Result = ret.Type
	}
	p.failStateTouchingClause("read", r.Name.Name, "reads")
	if !p.at(token.Reads) {
		p.failExpected(fmt.Sprintf("「reads 状態」（read fn %s(…): T reads 状態; と書く）", r.Name.Name))
	}
	p.advance()
	if !p.atName() {
		p.failExpected("読む状態の名前")
	}
	r.On = p.parseQualifiedName()
	if p.at(token.Comma) {
		p.fail(p.tok().Span, fmt.Sprintf("read fn %s が読む状態は、一つだけ（plugins/language/spec/grammar.hozo「exception / effect / read」）", r.Name.Name))
	}
	p.expect(token.Semicolon)
	r.Span = p.spanFrom(start)
	return r
}

func (p *parser) parseTransition() *ast.Transition {
	start := p.tok().Span.Start
	t := &ast.Transition{Of: p.parseQualifiedName()}
	p.expect(token.As)
	t.From = p.parseCaseSet()
	p.expect(token.ThinArrow)
	t.To = p.parseCaseSet()
	t.Span = p.spanFrom(start)
	return t
}

func (p *parser) parseCaseSet() *ast.CaseSet {
	start := p.tok().Span.Start
	c := &ast.CaseSet{}
	if p.got(token.Any) {
		c.Any = true
	} else {
		if !p.atIdent() {
			p.failExpected("遷移のケース（any かケース名）")
		}
		c.Cases = p.parseCaseList("遷移のケース", "effects C as A, B -> any", "exception / effect / read")
	}
	c.Span = p.spanFrom(start)
	return c
}

// parseCaseList は "," 区切りのケース並びを読む。"|" は SYN_REQ3 にして "," として回復する。
func (p *parser) parseCaseList(what, example, section string) []ast.Ident {
	cases := []ast.Ident{p.parseIdent()}
	for {
		if p.at(token.Pipe) {
			p.errorAt(p.tok().Span, fmt.Sprintf("%sの並びの区切りは「,」で、「|」ではない（%s と書く。plugins/language/spec/grammar.hozo「%s」）", what, example, section))
			p.advance()
		} else if !p.got(token.Comma) {
			return cases
		}
		cases = append(cases, p.parseIdent())
	}
}

// parseStateOpRef は字句の QualifiedName から末尾セグメントを StateOp として切り出す。
func (p *parser) parseStateOpRef() ast.StateOpRef {
	if !p.at(token.QualifiedName) {
		p.failExpected("「状態.操作」（操作は post / put / delete）")
	}
	qn := p.parseQualifiedName()
	last := qn.Last()
	ref := ast.StateOpRef{Span: qn.Span, OpSpan: last.Span}
	switch last.Name {
	case "post":
		ref.Op = ast.Post
	case "put":
		ref.Op = ast.Put
	case "delete":
		ref.Op = ast.Delete
	default:
		p.fail(last.Span, fmt.Sprintf("状態の操作は post / put / delete のどれかで、%s ではない", last.Name))
	}
	ref.State = ast.QualifiedName{
		Span:     source.Span{File: p.file, Start: qn.Span.Start, End: qn.Segments[len(qn.Segments)-2].Span.End},
		Segments: qn.Segments[:len(qn.Segments)-1],
	}
	return ref
}

func (p *parser) parseClassify(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.ClassifyDecl {
	p.expect(token.Classify)
	c := &ast.ClassifyDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent(), Cases: []*ast.ClassifyCase{}}
	p.expect(token.Of)
	if p.atTypeWord(token.NeverName) {
		c.Never, c.NeverSpan = true, p.advance().Span
		if p.at(token.Comma) {
			p.fail(p.tok().Span, "never は、ほかの対象と並べられない（対象のない分類は of never だけ。plugins/language/spec/grammar.hozo「classify」）")
		}
	} else if p.at(token.Any) && p.peek(1).Kind == token.Exception {
		start := p.advance().Span.Start
		p.advance()
		c.Exception, c.ExceptionSpan = true, p.spanFrom(start)
	} else {
		c.Of = p.parseClassifySubject()
	}
	p.expect(token.LBrace)
	p.parseMembers(func() {
		c.Cases = append(c.Cases, p.parseClassifyCase())
	})
	p.expect(token.RBrace)
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) parseClassifyCase() *ast.ClassifyCase {
	c := &ast.ClassifyCase{Doc: p.parseLeadingDoc()}
	start := p.tok().Span.Start
	if c.Doc != nil && p.at(token.RBrace) {
		p.fail(c.Doc.Span, "付く先のないドキュメンテーションコメント（plugins/language/spec/grammar.hozo「決めたこと」）")
	}
	c.Decorators, _ = p.parseDecorators()
	c.Decorators = docDecorators(c.Doc, c.Decorators)
	if p.at(token.DocComment) {
		p.fail(p.tok().Span, "ドキュメンテーションコメントは、デコレータより上に書く（plugins/language/spec/grammar.hozo「ファイルと宣言」）")
	}
	if p.at(token.Default) {
		p.fail(p.tok().Span, "名前のないケース default は書けない。ケースには名前を付ける（値がない側や、union の残りのアームなら <名前>: <対象> as else;。仕様が使わない場合は、宣言しない。plugins/language/spec/grammar.hozo「classify」）")
	}
	c.Name = p.parseIdent()
	if p.got(token.Colon) {
		c.As = append(c.As, p.parseCaseTyping())
		for p.got(token.Comma) {
			c.As = append(c.As, p.parseCaseTyping())
		}
	}
	p.expect(token.Semicolon)
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) parseCaseTyping() *ast.CaseTyping {
	start := p.tok().Span.Start
	if p.at(token.Any) && p.peek(1).Kind == token.Exception {
		p.advance()
		p.advance()
		t := &ast.CaseTyping{AnyException: true}
		p.expect(token.As)
		switch {
		case p.at(token.Else):
			t.Else, t.ElseSpan = true, p.advance().Span
		case p.at(token.None):
			p.fail(p.tok().Span, "例外の分類のケースに、as none は書けない（受けた例外に、「値がない」は、ない。plugins/language/spec/grammar.hozo「classify」）")
		default:
			t.Exceptions = append(t.Exceptions, p.parseQualifiedName())
			for p.got(token.Pipe) {
				t.Exceptions = append(t.Exceptions, p.parseQualifiedName())
			}
		}
		t.Span = p.spanFrom(start)
		return t
	}
	t := &ast.CaseTyping{Subject: p.parseType()}
	p.expect(token.As)
	switch {
	case p.at(token.Else):
		t.Else, t.ElseSpan = true, p.advance().Span
	case p.at(token.None):
		t.None, t.NoneSpan = true, p.advance().Span
	default:
		t.Type = p.parseType()
	}
	t.Span = p.spanFrom(start)
	return t
}

func (p *parser) parseClassifySubject() []ast.Type {
	var subject []ast.Type
	for {
		if p.at(token.LBrace) || p.at(token.Semicolon) {
			p.failExpected("分類の対象（型か op か状態の名前）")
		}
		subject = append(subject, p.parseType())
		if !p.got(token.Comma) {
			return subject
		}
	}
}

func (p *parser) parseDecoratorDecl(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator, marks coreMarks) *ast.DecoratorDecl {
	p.expect(token.Decorator)
	d := &ast.DecoratorDecl{Doc: doc, Decorators: decorators}
	if p.at(token.Fn) {
		d.Fn, d.FnSpan = true, p.advance().Span
	}
	d.Name = p.parseDecoratorName()
	if marks.entry != nil {
		d.Entry, d.EntrySpan = true, *marks.entry
	}
	if marks.hint != nil {
		d.Hint, d.HintSpan = true, *marks.hint
	}
	if marks.external != nil {
		p.errorAt(*marks.external, "@external はなくなった。fn の外で起きる例外は、節 outer throws で書く（decorator fn "+d.Name.Name+"(…): outer throws …。境界の入口なら、印 @entry を付ける。plugins/language/spec/grammar.hozo「decorator の宣言」）")
	}
	outerOld := func() {
		if marks.external == nil {
			return
		}
		for _, c := range d.Clauses {
			if t, ok := c.(*ast.ThrowsClause); ok {
				t.Outer = true
			}
		}
	}
	if marks.repeatable != nil {
		d.Repeatable = true
		d.RepeatableSpan = *marks.repeatable
	}
	d.Fakeable = marks.fakeable != nil
	if p.at(token.Assign) {
		if d.Fn {
			p.errorAt(d.FnSpan, "名前付きのデコレータに fn は書かない（decorator 名前 = 元(…); と書く。plugins/language/spec/grammar.hozo「decorator の宣言」）")
			d.Fn, d.FnSpan = false, source.Span{}
		}
		for _, mark := range decoratorMarks {
			if sp := *marks.slot(mark); sp != nil {
				p.errorAt(*sp, "名前付きのデコレータに @"+mark+" は付けられない（plugins/language/spec/grammar.hozo「decorator の宣言」）")
			}
		}
		d.Entry, d.EntrySpan, d.Hint, d.HintSpan, d.Fakeable = false, source.Span{}, false, source.Span{}, false
		aliasStart := p.advance().Span.Start
		alias := &ast.DecoratorAlias{Name: p.parseDecoratorRef()}
		alias.Args = p.parseArgs()
		alias.Span = p.spanFrom(aliasStart)
		d.Alias = alias
		p.expect(token.Semicolon)
		d.Span = p.spanFrom(start)
		return d
	}
	name := d.Name.Name
	if d.Fn {
		if !p.at(token.LParen) {
			p.fail(p.tok().Span, fmt.Sprintf("decorator fn の引数の「(」が要る。引数がなくても書く（decorator fn %s() と書く。plugins/language/spec/grammar.hozo「decorator の宣言」）", name))
		}
		d.Params, d.Wrapped = p.parseParams(true)
		p.parseDecoratorFnTail(d)
		outerOld()
		d.Span = p.spanFrom(start)
		return d
	}
	if d.Entry {
		p.errorAt(d.EntrySpan, "@entry を付けられるのは、関数に付けるデコレータ（decorator fn "+d.Name.Name+"(…)）だけ（plugins/language/spec/grammar.hozo「decorator の宣言」）")
		d.Entry, d.EntrySpan = false, source.Span{}
	}
	if p.at(token.LParen) {
		d.Params, _ = p.parseParams(false)
	}
	if !p.at(token.For) {
		p.errorAt(d.Name.Span, fmt.Sprintf("付ける先を書かない decorator %s … という書き方はなくなった。関数に付けるデコレータは decorator fn %s(…) と書き、そのほかは for で付ける先を書く（plugins/language/spec/grammar.hozo「decorator の宣言」）", name, name))
		d.Fn = true
		p.parseOldDecoratorClauses(d)
		outerOld()
		p.expect(token.Semicolon)
		d.Span = p.spanFrom(start)
		return d
	}
	forSpan := p.advance().Span
	d.For = append(d.For, p.parseTarget())
	for {
		if p.at(token.Pipe) {
			p.errorAt(p.tok().Span, "for の対象の並びの区切りは「,」で、「|」ではない（for model, state, op と書く。plugins/language/spec/grammar.hozo「decorator の宣言」）")
			p.advance()
		} else if !p.got(token.Comma) {
			break
		}
		d.For = append(d.For, p.parseTarget())
	}
	if len(d.For) == 1 && d.For[0] != nil && d.For[0].Kind == ast.TargetOp {
		p.errorAt(p.spanFrom(forSpan.Start), fmt.Sprintf("decorator %s for op … という書き方はなくなった。関数に付けるデコレータは decorator fn %s(…) と書く（節は「:」の後ろ。plugins/language/spec/grammar.hozo「decorator の宣言」）", name, name))
		d.Fn, d.For = true, nil
		if p.at(token.Colon) && p.peek(1).Kind == token.Ident && p.peek(1).Text == "implicit" && p.peek(2).Kind == token.Calls {
			p.advance()
		}
		p.parseOldDecoratorClauses(d)
		outerOld()
		p.expect(token.Semicolon)
		d.Span = p.spanFrom(start)
		return d
	}
	if p.atOuterThrows() {
		p.fail(p.tok().Span, fmt.Sprintf("for で付ける先を書いたデコレータは、節も本体も持てない。節と本体を書けるのは、関数に付けるデコレータ（decorator fn %s(…): 節 { … }）だけ（plugins/language/spec/grammar.hozo「decorator の宣言」）", name))
	}
	if p.at(token.Colon) && p.peek(1).Kind == token.Ident && p.peek(1).Text == "implicit" && p.peek(2).Kind == token.Calls {
		p.advance()
		for p.atImplicitCalls() {
			d.Clauses = append(d.Clauses, p.parseImplicitCallsClause())
		}
	}
	switch p.tok().Kind {
	case token.Throws, token.Catches, token.Reads, token.Effects, token.Colon, token.LBrace:
		p.fail(p.tok().Span, fmt.Sprintf("for で付ける先を書いたデコレータは、節も本体も持てない（書ける節は : implicit calls … だけ）。節と本体を書けるのは、関数に付けるデコレータ（decorator fn %s(…): 節 { … }）だけ（plugins/language/spec/grammar.hozo「decorator の宣言」）", name))
	}
	p.expect(token.Semicolon)
	d.Span = p.spanFrom(start)
	return d
}

func (p *parser) parseDecoratorFnTail(d *ast.DecoratorDecl) {
	name := d.Name.Name
	atClause := func() bool {
		switch p.tok().Kind {
		case token.Throws, token.Catches, token.Reads, token.Effects:
			return true
		}
		return p.atOuterThrows() || p.atImplicitCalls()
	}
	switch {
	case p.at(token.Colon):
		colon := p.advance().Span
		if !atClause() {
			switch p.tok().Kind {
			case token.Semicolon, token.LBrace:
				p.fail(colon, fmt.Sprintf("「:」の後ろに、節が要る。何も書かないなら、「:」も書かない（decorator fn %s(…); か decorator fn %s(…) { … } と書く。plugins/language/spec/grammar.hozo「decorator の宣言」）", name, name))
			}
			p.fail(p.tok().Span, "decorator fn に、戻り値は書かない。「:」の後ろは、節（throws / outer throws / catches / reads / effects）だけ（包んだ op の結果が、そのまま返る。plugins/language/spec/grammar.hozo「decorator の宣言」）")
		}
	case atClause():
		p.fail(p.tok().Span, fmt.Sprintf("「)」の後ろに、節を書くなら、「:」で始める（decorator fn %s(…): %s … と書く。plugins/language/spec/grammar.hozo「decorator の宣言」）", name, p.tok().Text))
	case p.at(token.For):
		p.fail(p.tok().Span, "decorator fn に for は書かない。fn が、付ける先（op）を言う（plugins/language/spec/grammar.hozo「decorator の宣言」）")
	}
	p.parseOldDecoratorClauses(d)
	switch p.tok().Kind {
	case token.Semicolon:
		p.advance()
	case token.LBrace:
		d.Body = p.parseBlock()
	case token.For:
		p.fail(p.tok().Span, "decorator fn に for は書かない。fn が、付ける先（op）を言う（plugins/language/spec/grammar.hozo「decorator の宣言」）")
	default:
		p.failExpected("「;」かデコレータの本体の「{」")
	}
}

func (p *parser) atOuterThrows() bool {
	return p.at(token.Ident) && p.tok().Text == "outer" && p.peek(1).Kind == token.Throws
}

func (p *parser) parseOldDecoratorClauses(d *ast.DecoratorDecl) {
	for {
		if p.atOuterThrows() {
			start := p.advance().Span.Start
			c := p.parseThrowsClause()
			c.Outer = true
			c.Span.Start = start
			d.Clauses = append(d.Clauses, c)
			continue
		}
		if p.atImplicitCalls() {
			d.Clauses = append(d.Clauses, p.parseImplicitCallsClause())
			continue
		}
		switch p.tok().Kind {
		case token.Throws:
			d.Clauses = append(d.Clauses, p.parseThrowsClause())
		case token.Catches:
			d.Clauses = append(d.Clauses, p.parseCatchesClause())
		case token.Reads:
			d.Clauses = append(d.Clauses, p.parseReadsClause())
		case token.Effects:
			d.Clauses = append(d.Clauses, p.parseEffectsClause())
		default:
			return
		}
	}
}

// parseParams はデコレータの引数並びを読む。
// fnParams が true（decorator fn）のときのみ先頭に包んだ関数の引数（name: fn）を許し、Params には入れず第 2 戻り値で返す。
func (p *parser) parseParams(fnParams bool) ([]*ast.Param, *ast.WrappedParam) {
	p.expect(token.LParen)
	params := []*ast.Param{}
	var wrapped *ast.WrappedParam
	first := true
	for !p.at(token.RParen) {
		start := p.tok().Span.Start
		param := &ast.Param{}
		if p.at(token.Ellipsis) {
			param.Rest, param.RestSpan = true, p.advance().Span
		}
		param.Name = p.parseIdent()
		p.expect(token.Colon)
		if p.at(token.Fn) {
			fnSpan := p.advance().Span
			switch {
			case !fnParams:
				p.fail(fnSpan, "for で付ける先を書いたデコレータは、包んだ関数の引数（"+param.Name.Name+": fn）を持てない。持てるのは、本体のある、関数に付けるデコレータ（decorator fn 名前("+param.Name.Name+": fn) { … }）だけ（plugins/language/spec/grammar.hozo「デコレータの本体」）")
			case param.Rest || !first:
				p.fail(fnSpan, "包んだ関数の引数（"+param.Name.Name+": fn）は、decorator fn の、最初の引数に、一つだけ書ける（plugins/language/spec/grammar.hozo「デコレータの本体」）")
			case p.at(token.Question) || p.at(token.LBracket):
				p.fail(p.tok().Span, "包んだ関数の引数の型 fn に、? も [] も付けられない（plugins/language/spec/grammar.hozo「デコレータの本体」）")
			}
			wrapped = &ast.WrappedParam{Span: p.spanFrom(start), Name: param.Name, FnSpan: fnSpan}
			first = false
			if !p.got(token.Comma) {
				break
			}
			continue
		}
		first = false
		param.Type = p.parseParamType()
		param.Span = p.spanFrom(start)
		if param.Rest {
			p.checkRestType(param)
		}
		params = append(params, param)
		if !p.got(token.Comma) {
			break
		}
		if param.Rest {
			p.fail(param.Span, fmt.Sprintf("残りの引数 ...%s は引数の並びの最後に一つだけ書ける（plugins/language/spec/grammar.hozo「decorator の宣言」）", param.Name.Name))
		}
	}
	p.expect(token.RParen)
	return params, wrapped
}

func (p *parser) checkRestType(param *ast.Param) {
	t := param.Type
	if t.Any != nil {
		if t.Optional {
			p.errorAt(t.Span, fmt.Sprintf("残りの引数 ...%s は省略可能にできない（0 個でも渡せる。plugins/language/spec/grammar.hozo「decorator の宣言」）", param.Name.Name))
			t.Optional = false
		}
		return
	}
	for i, typ := range t.Types {
		switch x := typ.(type) {
		case *ast.OptionalType:
			p.errorAt(x.Span, fmt.Sprintf("残りの引数 ...%s は省略可能にできない（0 個でも渡せる。plugins/language/spec/grammar.hozo「decorator の宣言」）", param.Name.Name))
			t.Types[i] = x.Elem
		case *ast.ArrayType:
			p.errorAt(x.Span, fmt.Sprintf("残りの引数 ...%s の型には、渡す値一つの型を書く（[] は付けない。plugins/language/spec/grammar.hozo「decorator の宣言」）", param.Name.Name))
			t.Types[i] = x.Elem
		}
	}
}

func (p *parser) parseParamType() *ast.ParamType {
	start := p.tok().Span.Start
	t := &ast.ParamType{}
	if p.at(token.Any) {
		t.Any = p.parseAnyType()
		// "any case of Order?" 末尾の ? は型側が読んだものを引数の省略可能印へ引き上げる。
		t.Optional = p.got(token.Question) || (t.Any.Case != nil && t.Any.Case.Optional)
	} else {
		t.Types = append(t.Types, p.parseType())
		for p.got(token.Pipe) {
			t.Types = append(t.Types, p.parseType())
		}
	}
	t.Span = p.spanFrom(start)
	return t
}

func (p *parser) parseAnyType() *ast.AnyType {
	start := p.expect(token.Any).Span.Start
	a := &ast.AnyType{}
	switch {
	case p.at(token.Exception):
		a.Kind = ast.AnyException
	case p.at(token.Effect):
		a.Kind = ast.AnyEffect
	case p.at(token.State):
		a.Kind = ast.AnyState
	case p.at(token.Op):
		a.Kind = ast.AnyOp
	case p.at(token.Model):
		a.Kind = ast.AnyModel
	case p.atCaseKind():
		a.Kind, a.Case = ast.AnyCase, p.parseCaseKind(true)
		a.Span = p.spanFrom(start)
		return a
	case p.atContextual("variant"):
		a.Kind = ast.AnyVariant
	case p.at(token.Classify):
		p.failClassifyKind()
	default:
		p.failExpected("any の種類（exception / effect / state / op / model / variant / case）")
	}
	p.advance()
	if p.got(token.On) {
		ref := p.parseStateOpRef()
		a.On = &ref
	}
	a.Span = p.spanFrom(start)
	return a
}

func (p *parser) parseTarget() *ast.Target {
	t := &ast.Target{Span: p.tok().Span}
	switch {
	case p.at(token.Op):
		t.Kind = ast.TargetOp
	case p.atCaseKind():
		t.Kind, t.Case = ast.TargetCase, p.parseCaseKind(false)
		t.Span = t.Case.Span
		return t
	case p.atContextual("field"):
		t.Kind = ast.TargetField
	case p.at(token.State):
		t.Kind = ast.TargetState
	case p.at(token.Exception):
		t.Kind = ast.TargetException
	case p.at(token.Scalar):
		t.Kind = ast.TargetScalar
	case p.at(token.Model):
		t.Kind = ast.TargetModel
	case p.at(token.Effect):
		t.Kind = ast.TargetEffect
		if p.peek(1).Kind == token.Fn {
			p.advance()
			t.Fn = true
		}
	case p.at(token.Read):
		t.Kind = ast.TargetRead
		if p.peek(1).Kind == token.Fn {
			p.advance()
			t.Fn = true
		}
	case p.atContextual("param"):
		t.Kind = ast.TargetParam
	case p.at(token.Union):
		t.Kind = ast.TargetUnion
	case p.at(token.Decorator):
		t.Kind = ast.TargetDecorator
	case p.at(token.Ambient):
		t.Kind = ast.TargetAmbient
	case p.at(token.Classify):
		if next := p.peek(1).Kind; next == token.Case || next == token.Of || next == token.Ident {
			p.failClassifyKind()
		}
		t.Kind = ast.TargetClassify
	default:
		p.failExpected("for の対象（op / field / state / exception / scalar / model / union / effect / read / param / classify / decorator / ambient / case）")
	}
	p.advance()
	t.Span = p.spanFrom(t.Span.Start)
	return t
}

func (p *parser) atCaseKind() bool { return p.at(token.Case) }

// parseCaseKind は分類ケースの絞り込みを読む。
// 対象型に省略可能型は書けないため、param == true（any の後ろ）では末尾の "?" を CaseKind.Optional として外す。
func (p *parser) parseCaseKind(param bool) *ast.CaseKind {
	start := p.expect(token.Case).Span.Start
	k := &ast.CaseKind{}
	end := p.spanFrom(start)
	if p.got(token.Of) {
		switch {
		case p.got(token.Any):
		case p.gotTypeWord(token.NeverName):
			k.Never = true
		default:
			k.Of = p.parseType()
			if opt, ok := k.Of.(*ast.OptionalType); ok && param {
				k.Of, k.Optional = opt.Elem, true
				end = source.Span{File: end.File, Start: start, End: opt.Elem.NodeSpan().End}
			}
			if optionalAtTop(k.Of) {
				p.fail(k.Of.NodeSpan(), "型で絞る形（case of 型）の対象に、省略可能な型は書けない。省略可能な型を対象にする分類のケースは、名前で絞る（case of 分類の名前）と書く（plugins/language/spec/grammar.hozo「decorator の宣言」）")
			}
		}
		if !k.Optional {
			end = p.spanFrom(start)
		}
	}
	k.Span = end
	return k
}

func optionalAtTop(t ast.Type) bool {
	switch x := t.(type) {
	case *ast.OptionalType:
		return true
	case *ast.ShapeType:
		return x.Shape == "nullable"
	}
	return false
}

func (p *parser) failClassifyKind() {
	p.fail(p.tok().Span, "分類そのもの（classify）を、引数の種類（any classify）には、まだ、書けない。分類のケースは、case of any（省略して case）、case of never、case of 分類の名前 と書く（classify … case は、なくした書き方。plugins/language/spec/grammar.hozo「decorator の宣言」）")
}

func (p *parser) parseThrowsClause() *ast.ThrowsClause {
	start := p.expect(token.Throws).Span.Start
	c := &ast.ThrowsClause{Exceptions: p.parseNameList("throws")}
	for p.at(token.Prevents) || p.at(token.Keeps) {
		c.Relations = append(c.Relations, p.parseRelation())
	}
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) parseRelation() *ast.Relation {
	start := p.tok().Span.Start
	r := &ast.Relation{}
	if p.got(token.Keeps) {
		r.Kind = ast.Keeps
	} else {
		p.expect(token.Prevents)
		r.Kind = ast.Prevents
	}
	if !p.at(token.Effects) {
		if p.atName() {
			p.fail(p.tok().Span, fmt.Sprintf("%s の目的語は「effects」だけ。効果の名前は書けない（plugins/language/spec/grammar.hozo「決めたこと」）", r.Kind))
		}
		p.failExpected("「effects」")
	}
	p.advance()
	r.Span = p.spanFrom(start)
	return r
}

func (p *parser) parseCatchesClause() *ast.CatchesClause {
	start := p.expect(token.Catches).Span.Start
	c := &ast.CatchesClause{Exceptions: p.parseNameList("catches")}
	switch p.tok().Kind {
	case token.Recovers:
		p.advance()
		c.Outcome = ast.Recovers
	case token.Halts:
		p.advance()
		c.Outcome = ast.Halts
		e := p.parseQualifiedName()
		c.Halts = &e
	case token.Ignores:
		p.advance()
		c.Outcome = ast.Ignores
	default:
		p.failExpected("catches の後の振る舞い（recovers / halts 効果 / ignores）")
	}
	c.Span = p.spanFrom(start)
	return c
}

// parseNameList は "," 区切りの名前並びを読む。"|" は SYN_REQ3 にして "," として回復する。
func (p *parser) parseNameList(clause string) []ast.QualifiedName {
	names := []ast.QualifiedName{p.parseQualifiedName()}
	for {
		if p.at(token.Pipe) {
			p.errorAt(p.tok().Span, fmt.Sprintf("%s の並びの区切りは「,」で、「|」ではない（%s A, B と書く。plugins/language/spec/grammar.hozo「op」）", clause, clause))
			p.advance()
		} else if !p.got(token.Comma) {
			return names
		}
		names = append(names, p.parseQualifiedName())
	}
}

func (p *parser) parseOp(start source.Offset, doc *ast.DocComment, decorators []*ast.Decorator) *ast.OpDecl {
	p.expect(token.Fn)
	o := &ast.OpDecl{Doc: doc, Decorators: decorators, Name: p.parseIdent()}
	o.Params = p.parseOpParams()
	o.Return = p.parseFnType("fn " + o.Name.Name)
	for {
		switch p.tok().Kind {
		case token.Effects:
			o.Clauses = append(o.Clauses, p.parseEffectsClause())
			continue
		case token.Reads:
			o.Clauses = append(o.Clauses, p.parseReadsClause())
			continue
		case token.Throws:
			o.Clauses = append(o.Clauses, p.parseThrowsClause())
			continue
		case token.Calls:
			o.Clauses = append(o.Clauses, p.parseCallsClause())
			continue
		case token.Catches:
			p.fail(p.tok().Span, "catches はデコレータの宣言にだけ書ける（plugins/language/spec/grammar.hozo「op」）")
		case token.On:
			p.fail(p.tok().Span, fmt.Sprintf("種類を書かない fn に on は書けない。状態を読み書きするのは、read fn と effect fn（read fn %s(…): T reads 状態;、effect fn %s(…): effects 状態.操作;。plugins/language/spec/grammar.hozo「関数の宣言」）", o.Name.Name, o.Name.Name))
		}
		break
	}
	switch p.tok().Kind {
	case token.Semicolon:
		p.advance()
	case token.LBrace:
		o.Body = p.parseBlock()
	default:
		p.failExpected("「;」か配線の「{」")
	}
	o.Span = p.spanFrom(start)
	return o
}

func (p *parser) parseEffectsClause() *ast.EffectsClause {
	start := p.expect(token.Effects).Span.Start
	c := &ast.EffectsClause{Effects: p.parseNameList("effects")}
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) parseCallsClause() *ast.CallsClause {
	start := p.expect(token.Calls).Span.Start
	c := &ast.CallsClause{Calls: p.parseNameList("calls")}
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) atImplicitCalls() bool {
	return p.atContextual("implicit") && p.peek(1).Kind == token.Calls
}

func (p *parser) parseImplicitCallsClause() *ast.ImplicitCallsClause {
	implicit := p.advance().Span
	p.expect(token.Calls)
	c := &ast.ImplicitCallsClause{ImplicitSpan: implicit, Calls: p.parseNameList("implicit calls")}
	c.Span = p.spanFrom(implicit.Start)
	return c
}

func (p *parser) parseReadsClause() *ast.ReadsClause {
	start := p.expect(token.Reads).Span.Start
	c := &ast.ReadsClause{Reads: p.parseNameList("reads")}
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) parseOpParams() []*ast.OpParam {
	p.expect(token.LParen)
	params := []*ast.OpParam{}
	for !p.at(token.RParen) {
		start := p.tok().Span.Start
		decorators, marks := p.parseDecorators()
		marks.each(func(mark string, span source.Span) {
			p.errorAt(span, "@"+mark+" は引数には書けない（plugins/language/spec/grammar.hozo「decorator の宣言」）")
		})
		param := &ast.OpParam{Decorators: decorators, Name: p.parseIdent()}
		p.expect(token.Colon)
		param.Type = p.parseType()
		param.Span = p.spanFrom(start)
		params = append(params, param)
		if !p.got(token.Comma) {
			break
		}
	}
	p.expect(token.RParen)
	return params
}

func (p *parser) parseReturnType() *ast.ReturnType {
	if p.atTypeWord(token.VoidName) {
		return &ast.ReturnType{Span: p.advance().Span, Void: true}
	}
	if p.atTypeWord(token.NeverName) {
		return &ast.ReturnType{Span: p.advance().Span, Never: true}
	}
	t := p.parseType()
	return &ast.ReturnType{Span: t.NodeSpan(), Type: t}
}

func (p *parser) parseType() ast.Type {
	start := p.tok().Span.Start
	var t ast.Type
	// 型の位置では単一セグメントの組み込み型名・形の語は名前解決を通さず常に組み込み型として読む。
	word := ""
	if p.at(token.Ident) && token.IsTypeName(p.tok().Text) {
		word = p.tok().Text
	}
	switch {
	case token.IsCoreTypeName(word):
		tok := p.advance()
		t = &ast.CoreType{Span: tok.Span, Name: tok.Text}
	case token.IsShapeName(word):
		shape := p.advance()
		p.expect(token.Less)
		st := &ast.ShapeType{Shape: shape.Text, ShapeSpan: shape.Span, Elem: p.parseType()}
		p.expect(token.Greater)
		st.Span = p.spanFrom(start)
		t = st
	case word == token.VoidName:
		p.fail(p.tok().Span, "void は op の戻り値の型にだけ書ける（plugins/language/spec/grammar.hozo「型」）")
	case word == token.NeverName:
		p.fail(p.tok().Span, "never は op の戻り値の型と、override のなくす印にだけ書ける（plugins/language/spec/grammar.hozo「型」）")
	case p.at(token.Ident), p.at(token.QualifiedName):
		if p.tok().Kind == token.Ident && p.tok().Text == "Record" && p.peek(1).Kind == token.Less {
			p.fail(p.tok().Span, "Record<K, V> という書き方はなくなった。キーが決まっていない構造は、インデックスの model を宣言して、その名前を書く（model 名前 { [キーの名前: K]: V; }。plugins/language/spec/grammar.hozo「model」）")
		}
		n := &ast.NamedType{Name: p.parseQualifiedName()}
		if p.at(token.Less) {
			p.fail(p.tok().Span, fmt.Sprintf("%s<T> という書き方はなくなった。分類のケースで絞り込んだ型は、T on %s と書く（<> は、list<T>、nullable<T>、single<T> だけのもの。plugins/language/spec/grammar.hozo「型」）", n.Name.String(), n.Name.String()))
		}
		n.Span = p.spanFrom(start)
		t = n
	case p.at(token.String), p.at(token.Int), p.at(token.Float), p.at(token.True), p.at(token.False):
		lit := p.parseLiteral()
		t = &ast.LiteralType{Span: lit.Span, Lit: lit}
	case p.at(token.Duration):
		p.fail(p.tok().Span, "期間のリテラルは、型の位置には書けない（リテラルの型は、文字列、整数、小数、真偽だけ。plugins/language/spec/grammar.hozo「型」）")
	case p.at(token.LBrace):
		p.fail(p.tok().Span, "その場で書く model はユニオンのアームと例外の値にだけ置ける（plugins/language/spec/grammar.hozo「決めたこと」）")
	case p.at(token.Fn):
		p.fail(p.tok().Span, "fn は、型ではない（関数を、値として渡す書き方は、ない）。型の位置に書けるのは、decorator fn の、最初の引数（包んだ関数の引数）だけ（plugins/language/spec/grammar.hozo「デコレータの本体」）")
	default:
		p.failExpected("型")
	}
	for {
		switch p.tok().Kind {
		case token.LBracket:
			p.advance()
			p.expect(token.RBracket)
			t = &ast.ArrayType{Span: p.spanFrom(start), Elem: t}
		case token.Question:
			p.advance()
			t = &ast.OptionalType{Span: p.spanFrom(start), Elem: t}
		case token.On:
			if p.noOnType && p.peek(1).Kind != token.QualifiedName {
				return t
			}
			return p.parseOnType(start, t)
		default:
			return t
		}
	}
}

// parseOnType は "T on C.K | C.K2" を読む（on の後ろに [] / ? は続けない）。
func (p *parser) parseOnType(start source.Offset, of ast.Type) ast.Type {
	t := &ast.OnType{Of: of, OnSpan: p.expect(token.On).Span}
	for {
		if p.atIdent() {
			p.fail(p.tok().Span, fmt.Sprintf("絞り込んだ型のケースは、分類の名前から書く（T on <分類>.%s。plugins/language/spec/grammar.hozo「型」）", p.tok().Text))
		}
		if !p.at(token.QualifiedName) {
			p.failExpected("絞り込んだ型のケース（T on <分類>.<ケース>）")
		}
		t.Cases = append(t.Cases, p.parseQualifiedName())
		if p.at(token.Comma) && p.peek(1).Kind == token.QualifiedName && p.peek(2).Kind != token.Colon && onTypeListEnd(p.peek(2).Kind) {
			p.fail(p.tok().Span, "絞り込んだ型の、いくつかのケースの区切りは「|」で、「,」ではない（T on C.A | C.B と書く。plugins/language/spec/grammar.hozo「型」）")
		}
		if !p.got(token.Pipe) {
			break
		}
	}
	switch p.tok().Kind {
	case token.LBracket, token.Question:
		p.fail(p.tok().Span, "on の後ろに [] と ? は続けられない。絞り込んだ型の並びは list<T on C.K>、省略可能は nullable<T on C.K> と書く（plugins/language/spec/grammar.hozo「型」）")
	case token.On:
		p.fail(p.tok().Span, "on は、一つの型に、一度だけ書ける（二つの分類の絞り込みを、同時に持つ型は、ない。plugins/language/spec/types.hozo「アームの中の対象の型」）")
	}
	t.Span = p.spanFrom(start)
	return t
}

// onTypeListEnd は "," 区切りケース誤記と引数並びの ","（次が "名前 :"）を見分けるための先読み判定。
func onTypeListEnd(k token.Kind) bool {
	switch k {
	case token.RParen, token.Comma, token.Pipe, token.Semicolon, token.Greater:
		return true
	}
	return false
}

func (p *parser) parseBlock() *ast.Block {
	start := p.expect(token.LBrace).Span.Start
	b := &ast.Block{Stmts: []ast.Stmt{}}
	p.parseMembers(func() {
		b.Stmts = append(b.Stmts, p.parseStmt(false)...)
	})
	p.expect(token.RBrace)
	b.Span = p.spanFrom(start)
	return b
}

// end は文末の ";" を読む（直前が "}" のときのみ省略可）。
func (p *parser) end() {
	if p.got(token.Semicolon) {
		return
	}
	if p.pos > 0 && p.toks[p.pos-1].Kind == token.RBrace {
		return
	}
	p.expect(token.Semicolon)
}

// parseStmt は文を読む（複数名 val は分割して返す）。arm == true（disjoint の単文アーム）では val と return を禁じる。
func (p *parser) parseStmt(arm bool) []ast.Stmt {
	start := p.tok().Span.Start
	switch p.tok().Kind {
	case token.Val:
		if arm {
			p.fail(p.tok().Span, "disjoint の、文の一つのアームに、val の宣言は書けない（宣言は、ブロックのアーム { … } の中に書く。plugins/language/spec/grammar.hozo「配線」）")
		}
		return p.parseVal()
	case token.Return:
		if arm {
			p.fail(p.tok().Span, "disjoint のアームに、return は書けない（plugins/language/spec/grammar.hozo「配線」）")
		}
		p.advance()
		s := &ast.ReturnStmt{Value: p.parseExpr()}
		p.end()
		s.Span = p.spanFrom(start)
		return []ast.Stmt{s}
	case token.Match:
		s := &ast.MatchStmt{Match: p.parseMatch()}
		p.end()
		s.Span = p.spanFrom(start)
		return []ast.Stmt{s}
	case token.Disjoint:
		if p.peek(1).Kind == token.For {
			return []ast.Stmt{p.parseFor()}
		}
		return []ast.Stmt{p.parseDisjoint()}
	case token.For:
		return []ast.Stmt{p.parseFor()}
	case token.Try:
		if arm {
			p.fail(p.tok().Span, "disjoint のアームに、try は書けない（plugins/language/spec/grammar.hozo「配線」）")
		}
		return []ast.Stmt{p.parseTry()}
	case token.Catch:
		p.fail(p.tok().Span, "catch は、try のブロックの直後にだけ書ける（try { … } catch (e) { … }。plugins/language/spec/grammar.hozo「配線」）")
	case token.Ident, token.QualifiedName:
		if p.at(token.Ident) {
			switch {
			case p.tok().Text == "const" && p.peek(1).Kind == token.Ident:
				p.fail(p.tok().Span, "const は、なくした書き方。val と書く: val 名前 = 式;（plugins/language/spec/grammar.hozo「配線」）")
			case p.peek(1).Kind == token.Assign:
				s := &ast.AssignStmt{Name: p.parseIdent()}
				p.expect(token.Assign)
				s.Value = p.parseExpr()
				p.end()
				s.Span = p.spanFrom(start)
				return []ast.Stmt{s}
			case p.peek(1).Kind == token.Collect:
				s := &ast.CollectStmt{Name: p.parseIdent()}
				p.expect(token.Collect)
				s.Value = p.parseExpr()
				p.end()
				s.Span = p.spanFrom(start)
				return []ast.Stmt{s}
			}
		}
		s := &ast.CallStmt{Call: p.parseCall()}
		p.end()
		s.Span = p.spanFrom(start)
		return []ast.Stmt{s}
	case token.DocComment:
		p.fail(p.tok().Span, "付く先のないドキュメンテーションコメント（plugins/language/spec/grammar.hozo「決めたこと」）")
	case token.Throw:
		p.fail(p.tok().Span, "throw を書けるのは、match のアームの本体と、catch のブロックとアームのブロックの最後の文だけ（plugins/language/spec/grammar.hozo「配線」）")
	case token.Semicolon:
		p.fail(p.tok().Span, "「何もしない文」は、ない。; は、文の終わりに、一つだけ書く（plugins/language/spec/grammar.hozo「配線」）")
	}
	if arm {
		p.failExpected("disjoint のアーム（ブロック { … } か、文の一つ: 値を入れる / 集める / 呼び出し / match / disjoint / for）")
	}
	p.failExpected("文（val / 値を入れる / 集める / return / 呼び出し / match / disjoint / for / try）")
	return nil
}

func (p *parser) parseVal() []ast.Stmt {
	start := p.expect(token.Val).Span.Start
	var out []ast.Stmt
	for {
		nameStart := p.tok().Span.Start
		if len(out) == 0 {
			nameStart = start
		}
		s := &ast.ValStmt{Name: p.parseIdent()}
		if p.got(token.Colon) {
			s.Type = p.parseType()
		}
		if p.at(token.Assign) {
			if len(out) > 0 {
				p.fail(p.tok().Span, "値と一緒に宣言する val は、一つの文に、一つ（val a = …; val b = …; と分ける。名前を並べられるのは、空の宣言だけ。plugins/language/spec/grammar.hozo「配線」）")
			}
			p.advance()
			s.Value = p.parseExpr()
			if p.at(token.Comma) {
				p.fail(p.tok().Span, "値と一緒に宣言する val は、一つの文に、一つ（val a = …; val b = …; と分ける。名前を並べられるのは、空の宣言だけ。plugins/language/spec/grammar.hozo「配線」）")
			}
			p.end()
			s.Span = p.spanFrom(start)
			s.Whole = s.Span
			return []ast.Stmt{s}
		}
		s.Span = p.spanFrom(nameStart)
		out = append(out, s)
		if !p.got(token.Comma) {
			break
		}
	}
	p.end()
	whole := p.spanFrom(start)
	for _, s := range out {
		s.(*ast.ValStmt).Whole = whole
	}
	return out
}

func (p *parser) parseDisjoint() ast.Stmt {
	kw := p.expect(token.Disjoint)
	s := &ast.DisjointStmt{Keyword: kw.Span}
	p.expect(token.LBrace)
	p.parseMembers(func() {
		armStart := p.tok().Span.Start
		arm := &ast.Arm{}
		if p.at(token.LBrace) {
			b := p.parseBlock()
			p.got(token.Semicolon)
			arm.Block, arm.Stmts = true, b.Stmts
		} else {
			arm.Stmts = p.parseStmt(true)
		}
		arm.Span = p.spanFrom(armStart)
		s.Arms = append(s.Arms, arm)
	})
	p.expect(token.RBrace)
	if len(s.Arms) < 2 {
		p.errorAt(kw.Span, "disjoint には、アームが二つ以上要る（plugins/language/spec/grammar.hozo「配線」）")
	}
	p.end()
	s.Span = p.spanFrom(kw.Span.Start)
	return s
}

func (p *parser) parseFor() ast.Stmt {
	start := p.tok().Span.Start
	s := &ast.ForStmt{Keyword: p.tok().Span}
	if p.got(token.Disjoint) {
		s.Disjoint = true
	}
	p.expect(token.For)
	p.expect(token.LParen)
	if !p.at(token.Val) {
		p.fail(p.tok().Span, "for の頭は (val 名前 of 並び) の形だけ（数を増やしながら回す形は、ない。plugins/language/spec/grammar.hozo「配線」）")
	}
	p.advance()
	s.Var = p.parseIdent()
	p.expect(token.Of)
	if p.atName() && p.peek(1).Kind == token.LParen {
		p.fail(p.tok().Span, "for の並びに、呼び出しは書けない（先に val に受ける: val xs = f(…); for (val x of xs) { … }。plugins/language/spec/grammar.hozo「配線」）")
	}
	s.Seq = p.parseAtom()
	p.expect(token.RParen)
	s.Body = p.parseBlock()
	p.end()
	s.Span = p.spanFrom(start)
	return s
}

func (p *parser) parseExpr() ast.Expr {
	if p.at(token.Match) {
		return p.parseMatch()
	}
	if p.atName() && p.peek(1).Kind == token.LParen {
		return p.parseCall()
	}
	if p.at(token.Throw) {
		p.fail(p.tok().Span, "throw を書けるのは、match のアームの本体と、catch のブロックとアームのブロックの最後の文だけ（plugins/language/spec/grammar.hozo「配線」）")
	}
	return p.parseAtom()
}

func (p *parser) parseCall() *ast.Call {
	start := p.tok().Span.Start
	c := &ast.Call{Callee: p.parseQualifiedName()}
	c.Args = p.parseCallArgs()
	c.Span = p.spanFrom(start)
	return c
}

func (p *parser) parseCallArgs() []ast.Atom {
	args := []ast.Atom{}
	p.expect(token.LParen)
	for !p.at(token.RParen) {
		if p.atName() && p.peek(1).Kind == token.LParen {
			p.fail(p.tok().Span, "呼び出しの引数に呼び出しは書けない。中間結果に val で名前を付ける")
		}
		args = append(args, p.parseAtom())
		if !p.got(token.Comma) {
			break
		}
	}
	p.expect(token.RParen)
	return args
}

func (p *parser) parseAtom() ast.Atom {
	start := p.tok().Span.Start
	value := p.parsePrimary()
	if !p.atCoalesce() {
		return value
	}
	p.advance()
	p.advance()
	fallback := p.parseAtom()
	return &ast.Coalesce{Span: p.spanFrom(start), Value: value, Fallback: fallback}
}

// atCoalesce は間に空白のない連続した "??" かを判定する。
func (p *parser) atCoalesce() bool {
	next := p.peek(1)
	return p.at(token.Question) && next.Kind == token.Question && next.Span.Start == p.tok().Span.End
}

func (p *parser) parsePrimary() ast.Atom {
	switch {
	case p.atName():
		qn := p.parsePath()
		return &ast.NameAtom{Span: qn.Span, Name: qn}
	case p.tok().Kind.IsLiteral():
		return p.parseLiteral()
	case p.at(token.None):
		return &ast.NoneAtom{Span: p.advance().Span}
	case p.at(token.LBrace):
		return p.parseRecordLit()
	case p.at(token.LBracket):
		return p.parseListLit()
	}
	p.failExpected("値（名前・リテラル・none・レコード・並び）")
	return nil
}

func (p *parser) parseListLit() *ast.ListLit {
	start := p.expect(token.LBracket).Span.Start
	l := &ast.ListLit{Items: []ast.Atom{}}
	for !p.at(token.RBracket) {
		l.Items = append(l.Items, p.parseAtom())
		if !p.got(token.Comma) {
			break
		}
	}
	p.expect(token.RBracket)
	l.Span = p.spanFrom(start)
	return l
}

// parseRecordLit はレコードリテラルを読む。キーは予約語可（FieldName）、値省略形 `{ item }` は Ident のみ。
func (p *parser) parseRecordLit() *ast.RecordLit {
	start := p.expect(token.LBrace).Span.Start
	p.openRecords++
	r := &ast.RecordLit{Fields: []*ast.RecordField{}}
	for !p.at(token.RBrace) {
		fstart := p.tok().Span.Start
		if p.tok().Kind.IsKeyword() && p.peek(1).Kind != token.Colon {
			p.fail(p.tok().Span, fmt.Sprintf("%s は予約語なので、値を省いた形（{ %s }）では書けない。その名前の束縛や引数は作れないので、{ %s: 値 } と書く（plugins/language/spec/grammar.hozo「配線」）", p.tok().Text, p.tok().Text, p.tok().Text))
		}
		f := &ast.RecordField{Name: p.parseFieldName()}
		if p.got(token.Colon) {
			f.Value = p.parseAtom()
		}
		f.Span = p.spanFrom(fstart)
		r.Fields = append(r.Fields, f)
		if !p.got(token.Comma) {
			break
		}
	}
	p.expect(token.RBrace)
	p.openRecords--
	r.Span = p.spanFrom(start)
	return r
}

// parseMatch は match 式を読む（対象・分類の整合は MATCH_REQ7 で検査）。
// else アームの後ろのアームは誤りにして捨て、先頭の else アームは誤りにしつつ残す。
func (p *parser) parseMatch() *ast.Match {
	start := p.expect(token.Match).Span.Start
	m := &ast.Match{}
	if !p.at(token.LParen) {
		p.fail(p.tok().Span, "match の頭は、全体を、丸括弧で囲む: match (x by C) { … }（丸括弧のない頭は、なくした書き方。plugins/language/spec/grammar.hozo「配線」）")
	}
	p.advance()
	if !p.at(token.By) {
		m.Subject = p.parseAtom()
	}
	p.expect(token.By)
	// by の後ろの単一語 list / nullable は常に組み込み分類として読む。
	switch {
	case p.atTypeWord("list"), p.atTypeWord("nullable"):
		t := p.advance()
		m.Classifier = ast.QualifiedName{Span: t.Span, Segments: []ast.Ident{{Span: t.Span, Name: t.Text}}}
		m.Builtin = true
	case p.atTypeWord("single"):
		p.fail(p.tok().Span, "single は標準の分類ではないので、match の by には書けない（標準の分類は list と nullable。plugins/language/spec/check.hozo「標準の分類」）")
	default:
		m.Classifier = p.parseQualifiedName()
	}
	p.expect(token.RParen)
	p.expect(token.LBrace)
	sawElse := false
	m.Dropped = p.parseMembers(func() {
		arm := p.parseMatchArm()
		head := source.Span{File: arm.Span.File, Start: arm.Span.Start, End: arm.Span.Start}
		switch {
		case sawElse:
			head.End = p.armHeadEnd(arm)
			p.errorAt(head, "else のアームの後ろに、アームは書けない（else は、最後に一つだけ。plugins/language/spec/grammar.hozo「配線」）")
			return
		case arm.Else && len(m.Arms) == 0:
			p.errorAt(arm.ElseSpan, "else のアームは、ケースを名前で並べたアームの後ろに書く（else は「ほかのケースのすべて」。plugins/language/spec/grammar.hozo「配線」）")
		}
		sawElse = sawElse || arm.Else
		m.Arms = append(m.Arms, arm)
	})
	closing := p.expect(token.RBrace)
	if len(m.Arms) == 0 && !m.Dropped {
		p.errorAt(closing.Span, "match にはアームが一つ以上要る（plugins/language/spec/grammar.hozo「配線」）")
	}
	m.Span = p.spanFrom(start)
	return m
}

func (p *parser) armHeadEnd(a *ast.MatchArm) source.Offset {
	if a.Else {
		return a.ElseSpan.End
	}
	if n := len(a.Cases); n > 0 {
		return a.Cases[n-1].Span.End
	}
	return a.Span.End
}

func (p *parser) parseThrow() *ast.Throw {
	tstart := p.expect(token.Throw).Span.Start
	t := &ast.Throw{Exception: p.parseQualifiedName()}
	if p.at(token.LParen) {
		open := p.tok().Span
		t.Args = p.parseCallArgs()
		if len(t.Args) == 0 {
			p.errorAt(source.Span{File: open.File, Start: open.Start, End: p.prevEnd()}, fmt.Sprintf("引数のない例外は括弧を書かない（throw %s と書く。plugins/language/spec/grammar.hozo「配線」）", t.Exception.String()))
		}
	}
	t.Span = p.spanFrom(tstart)
	return t
}

func (p *parser) parseTry() ast.Stmt {
	kw := p.expect(token.Try)
	s := &ast.TryStmt{Keyword: kw.Span}
	s.Body = p.parseBlock()
	if !p.at(token.Catch) {
		p.failExpected("catch（try のブロックの後ろには、catch (e) { … } が要る。plugins/language/spec/grammar.hozo「配線」）")
	}
	cstart := p.advance().Span.Start
	p.expect(token.LParen)
	s.Name = p.parseIdent()
	if p.got(token.By) {
		if p.atTypeWord("list") || p.atTypeWord("nullable") {
			p.fail(p.tok().Span, "catch (e by …) の分類は、例外の分類（classify … of any exception）。標準の分類は書けない（plugins/language/spec/grammar.hozo「配線」）")
		}
		name := p.parseQualifiedName()
		s.By = &name
	}
	p.expect(token.RParen)
	if s.By != nil {
		p.expect(token.LBrace)
		sawElse := false
		s.Dropped = p.parseMembers(func() {
			arm := p.parseMatchArm()
			switch {
			case sawElse:
				head := source.Span{File: arm.Span.File, Start: arm.Span.Start, End: p.armHeadEnd(arm)}
				p.errorAt(head, "else のアームの後ろに、アームは書けない（else は、最後に一つだけ。plugins/language/spec/grammar.hozo「配線」）")
				return
			case arm.Else && len(s.Arms) == 0:
				p.errorAt(arm.ElseSpan, "else のアームは、ケースを名前で並べたアームの後ろに書く（else は「ほかのケースのすべて」。plugins/language/spec/grammar.hozo「配線」）")
			}
			sawElse = sawElse || arm.Else
			s.Arms = append(s.Arms, arm)
		})
		closing := p.expect(token.RBrace)
		if len(s.Arms) == 0 && !s.Dropped {
			p.errorAt(closing.Span, "catch (e by 分類) にはアームが一つ以上要る（plugins/language/spec/grammar.hozo「配線」）")
		}
	} else {
		s.Catch = p.parseThrowingBlock("catch のブロック")
	}
	s.CatchSpan = p.spanFrom(cstart)
	p.end()
	s.Span = p.spanFrom(kw.Span.Start)
	return s
}

// parseThrowingBlock は末尾文にのみ throw を許すブロック（CatchBlock / ArmBlock）を読む。
func (p *parser) parseThrowingBlock(what string) *ast.Block {
	bstart := p.expect(token.LBrace).Span.Start
	b := &ast.Block{Stmts: []ast.Stmt{}}
	p.parseMembers(func() {
		if p.at(token.Throw) {
			tstart := p.tok().Span.Start
			t := &ast.ThrowStmt{Throw: p.parseThrow()}
			p.expect(token.Semicolon)
			t.Span = p.spanFrom(tstart)
			if !p.at(token.RBrace) {
				p.fail(t.Span, fmt.Sprintf("throw の文は、%sの最後にだけ書ける（下の文が、評価されない。plugins/language/spec/grammar.hozo「配線」）", what))
			}
			b.Stmts = append(b.Stmts, t)
			return
		}
		b.Stmts = append(b.Stmts, p.parseStmt(false)...)
	})
	p.expect(token.RBrace)
	b.Span = p.spanFrom(bstart)
	return b
}

// atRecordLit はアーム本体の "{" がレコードリテラルか ArmBlock かを先読みで判別する。
func (p *parser) atRecordLit() bool {
	next := p.peek(1)
	if next.Kind == token.RBrace {
		return true
	}
	if next.Kind != token.Ident && !next.Kind.IsKeyword() {
		return false
	}
	switch p.peek(2).Kind {
	case token.Colon, token.Comma, token.RBrace:
		return true
	}
	return false
}

func (p *parser) parseMatchArm() *ast.MatchArm {
	start := p.tok().Span.Start
	a := &ast.MatchArm{}
	switch {
	case p.at(token.Default):
		p.errorAt(p.tok().Span, "default のアームは書けない。受けるケースを名前で並べるか、最後のアームを else => … と書く（else は、並べなかったケースのすべてを受ける。plugins/language/spec/grammar.hozo「配線」）")
		a.Else, a.ElseSpan = true, p.advance().Span
	case p.at(token.Else):
		a.Else, a.ElseSpan = true, p.advance().Span
	default:
		a.Cases = p.parseCaseList("アームのケース", "A, B => …", "配線")
	}
	p.expect(token.Arrow)
	switch {
	case p.at(token.Throw):
		a.Body = p.parseThrow()
	case p.atName() && p.peek(1).Kind == token.LParen:
		a.Body = p.parseCall()
	case p.at(token.LBrace) && !p.atRecordLit():
		bstart := p.tok().Span.Start
		b := &ast.ArmBlock{Block: p.parseThrowingBlock("アームのブロック")}
		b.Span = p.spanFrom(bstart)
		a.Body = b
	case p.atName(), p.tok().Kind.IsLiteral(), p.at(token.None), p.at(token.LBrace):
		a.Body = p.parseAtom()
	case p.at(token.Match), p.at(token.For), p.at(token.Disjoint), p.at(token.Try):
		p.fail(p.tok().Span, fmt.Sprintf("アームの本体に、ブロックで囲まずに %s は書けない（{ … } で囲む。plugins/language/spec/grammar.hozo「配線」）", p.tok().Text))
	default:
		p.failExpected("アームの本体（呼び出しか値か throw かブロック）")
	}
	p.expect(token.Semicolon)
	a.Span = p.spanFrom(start)
	return a
}

func (p *parser) parseIdent() ast.Ident {
	if p.at(token.QualifiedName) {
		p.fail(p.tok().Span, fmt.Sprintf("ここには修飾しない識別子を書く: %s", p.tok().Text))
	}
	if p.tok().Kind.IsKeyword() {
		p.fail(p.tok().Span, fmt.Sprintf("%s は予約語で、識別子には使えない（plugins/language/spec/grammar.hozo「予約語」）", p.tok().Text))
	}
	t := p.expect(token.Ident)
	return ast.Ident{Span: t.Span, Name: t.Text}
}

func (p *parser) parseFieldName() ast.Ident {
	if p.tok().Kind.IsKeyword() {
		t := p.advance()
		return ast.Ident{Span: t.Span, Name: t.Text}
	}
	if p.at(token.QualifiedName) {
		p.fail(p.tok().Span, fmt.Sprintf("ここには修飾しない識別子を書く: %s", p.tok().Text))
	}
	if !p.at(token.Ident) {
		p.failExpected("フィールド名")
	}
	t := p.advance()
	return ast.Ident{Span: t.Span, Name: t.Text}
}

// parseQualifiedName は QualifiedName を読む。lexName は 2 セグメント目以降の予約語も連結するためここで弾く。
func (p *parser) parseQualifiedName() ast.QualifiedName {
	if !p.atName() {
		if p.tok().Kind.IsKeyword() {
			p.fail(p.tok().Span, fmt.Sprintf("%s は予約語で、名前には使えない（plugins/language/spec/grammar.hozo「予約語」）", p.tok().Text))
		}
		p.failExpected("名前")
	}
	qn := splitName(p.tok(), p.file)
	for _, seg := range qn.Segments[1:] {
		if _, isKeyword := token.Keywords[seg.Name]; isKeyword {
			p.fail(seg.Span, fmt.Sprintf("%s は予約語で、名前には使えない（予約語を書けるのはフィールド名の位置だけ。plugins/language/spec/grammar.hozo「予約語」）", seg.Name))
		}
	}
	p.advance()
	return qn
}

func (p *parser) parseDecoratorName() ast.Ident {
	if p.tok().Kind.IsKeyword() {
		t := p.advance()
		return ast.Ident{Span: t.Span, Name: t.Text}
	}
	if p.at(token.QualifiedName) {
		p.fail(p.tok().Span, fmt.Sprintf("ここには修飾しない識別子を書く: %s", p.tok().Text))
	}
	if !p.at(token.Ident) {
		p.failExpected("デコレータの名前")
	}
	t := p.advance()
	return ast.Ident{Span: t.Span, Name: t.Text}
}

// parseDecoratorRef は DecoratorRef を読む（末尾セグメントおよび単一語では予約語も可: @db.list, @effects）。
func (p *parser) parseDecoratorRef() ast.QualifiedName {
	if p.tok().Kind.IsKeyword() {
		t := p.advance()
		return ast.QualifiedName{Span: t.Span, Segments: []ast.Ident{{Span: t.Span, Name: t.Text}}}
	}
	if !p.atName() {
		p.failExpected("デコレータの名前")
	}
	qn := splitName(p.tok(), p.file)
	for i, seg := range qn.Segments {
		if i == 0 || i == len(qn.Segments)-1 {
			continue
		}
		if _, isKeyword := token.Keywords[seg.Name]; isKeyword {
			p.fail(seg.Span, fmt.Sprintf("%s は予約語で、名前には使えない（デコレータを指す名前で予約語を書けるのは、最後の要素だけ。plugins/language/spec/grammar.hozo「識別子」）", seg.Name))
		}
	}
	p.advance()
	return qn
}

// parsePath は値のパスを読む（先頭は Ident、2 セグメント目以降は予約語可の FieldName）。
func (p *parser) parsePath() ast.QualifiedName {
	if !p.atName() {
		if p.tok().Kind.IsKeyword() {
			p.fail(p.tok().Span, fmt.Sprintf("%s は予約語で、名前には使えない（plugins/language/spec/grammar.hozo「予約語」）", p.tok().Text))
		}
		p.failExpected("名前")
	}
	return splitName(p.advance(), p.file)
}

func splitName(t token.Token, file source.FileID) ast.QualifiedName {
	qn := ast.QualifiedName{Span: t.Span}
	off := t.Span.Start
	for _, seg := range strings.Split(t.Text, ".") {
		end := off + source.Offset(len(seg))
		qn.Segments = append(qn.Segments, ast.Ident{Span: source.Span{File: file, Start: off, End: end}, Name: seg})
		off = end + 1
	}
	return qn
}

func (p *parser) parseLiteral() *ast.Literal {
	t := p.tok()
	lit := &ast.Literal{Span: t.Span, Raw: t.Text}
	switch t.Kind {
	case token.String:
		lit.Kind = ast.StringLit
		s, err := unquote(t.Text)
		if err != nil {
			p.fail(t.Span, err.Error())
		}
		lit.Str = s
	case token.Int:
		lit.Kind = ast.IntLit
		n, err := strconv.ParseInt(t.Text, 10, 64)
		if err != nil {
			p.failLiteral(t.Span, "整数が 64 ビットに収まらない: "+t.Text)
		}
		lit.Int = n
	case token.Float:
		lit.Kind = ast.FloatLit
		f, err := strconv.ParseFloat(t.Text, 64)
		if err != nil {
			p.fail(t.Span, "小数として読めない: "+t.Text)
		}
		lit.Float = f
	case token.True, token.False:
		lit.Kind = ast.BoolLit
		lit.Bool = t.Kind == token.True
	case token.Duration:
		lit.Kind = ast.DurationLit
		d, err := parseDuration(t.Text)
		if err != nil {
			p.failLiteral(t.Span, err.Error())
		}
		lit.Duration = d
	default:
		p.failExpected("リテラル")
	}
	p.advance()
	return lit
}
