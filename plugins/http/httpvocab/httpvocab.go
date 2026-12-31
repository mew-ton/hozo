// Package httpvocab は語彙 http の言語非依存な読み解きと検査（HTTP_REQ*）を行う。
package httpvocab

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/languagevocab"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// Namespace は語彙 http の名前空間。
const Namespace = "http"

// 読むデコレータの FQN（@http.retry は印のみのため読まない）。
const (
	Get       = "http.get"
	Post      = "http.post"
	Put       = "http.put"
	Patch     = "http.patch"
	Delete    = "http.delete"
	PathField = "http.path"
	Header    = "http.header"
	Query     = "http.query"
	Body      = "http.body"
	HeaderObj = "http.headerObj"
	QueryObj  = "http.queryObj"
	BodyObj   = "http.bodyObj"
	Required  = "http.required"
	Default   = "http.default"
	Status    = "http.status"
	// BadRequestAs は例外を http.BadRequest 形式で返す印（HTTP_REQ5）。
	BadRequestAs = "http.badRequest"
)

// 診断コード（HTTP_REQ7〜HTTP_REQ27）。
const (
	CodeExport     = "HTTP_REQ7"  // 経路のデコレータの付いた op に export がない
	CodeParams     = "HTTP_REQ8"  // 経路の op の引数が、0 個でも、フィールドを持つ model 一つでもない
	CodePlace      = "HTTP_REQ9"  // 入力の model のフィールドが、場所の七つのデコレータのどれも持たない、または二つ以上持つ
	CodeFieldType  = "HTTP_REQ10" // パスかヘッダかクエリから読むフィールド（全体の形なら、その model のフィールド）の型が受け付けられない
	CodeJSON       = "HTTP_REQ11" // 本文、結果、@http.status を持つ例外の引数の型に、通信に出せない union がある
	CodeGetBody    = "HTTP_REQ12" // @http.get か @http.delete の op の入力が、本文のデコレータ（@http.body、@http.bodyObj）のフィールドを持つ
	CodePath       = "HTTP_REQ13" // パスが / で始まらない、または { か } がパスの中の値 {<名前>} になっていない
	CodeDuplicate  = "HTTP_REQ14" // 一つの名前空間の中に、同じメソッドとパスの経路が二つある
	CodeWholeType  = "HTTP_REQ15" // 全体の形を付けたフィールドの型が、フィールドを持つ model でない
	CodeWholeMix   = "HTTP_REQ16" // 一つの場所に、全体の形が二つ以上ある、または、全体の形と項目の形の両方がある
	CodeNoItem     = "HTTP_REQ17" // @http.required か @http.default の付いたフィールドが、項目の形を持たない
	CodeOptional   = "HTTP_REQ18" // @http.required か @http.default の付いたフィールドの型が、省略可能
	CodeBoth       = "HTTP_REQ19" // 一つのフィールドに、@http.required と @http.default の両方がある
	CodeDefault    = "HTTP_REQ20" // @http.default のリテラルが、フィールドの型に渡せない
	CodeConstraint = "HTTP_REQ21" // @http.default の値が、フィールドの制約（@valid.*）に合わない
	CodeLiteral    = "HTTP_REQ22" // 本文の項目のフィールドの型が、リテラルの型そのもの（項目を、リテラルの型で読む形を、まだ決めていない）
	CodeShapeBoth  = "HTTP_REQ23" // 一つの例外に、@http.status と @http.badRequest の両方がある
	CodeBadStatus  = "HTTP_REQ24" // @http.badRequest のステータスが、400 から 499 までにない
	CodeTemplate   = "HTTP_REQ25" // @http.badRequest の文言の中の {<名前>} が、例外の、型が string の引数を指していない（括弧の閉じ忘れを含む）
	CodeResult     = "HTTP_REQ26" // 経路の op の結果の型が、JSON にできない
	CodePathParam  = "HTTP_REQ27" // パスの中の値と、@http.path のフィールドが、一対一でない
)

// Place は入力フィールドを読む HTTP リクエスト上の場所。
type Place int

const (
	InHeader Place = iota + 1
	InQuery
	InBody
	InPath
)

// Word は違反 path の先頭に使う通信上の場所名（HTTP_REQ6）。
func (p Place) Word() string {
	return [...]string{"", "header", "query", "body", "path"}[p]
}

func (p Place) label() string {
	return [...]string{"", "ヘッダ", "クエリ", "本文", "パス"}[p]
}

var readers = map[string]struct {
	place Place
	whole bool
}{
	PathField: {InPath, false},
	Header:    {InHeader, false},
	Query:     {InQuery, false},
	Body:      {InBody, false},
	HeaderObj: {InHeader, true},
	QueryObj:  {InQuery, true},
	BodyObj:   {InBody, true},
}

// Input は入力 model フィールド 1 つの読み方。
type Input struct {
	Field     *ir.Field
	Decorator string
	Place     Place
	Whole     bool
	Name      string
	Required  bool
	Default   ir.Literal
}

// Location は通信上の場所表記（`<場所>.<名前>` または `<場所>`）。
func (in *Input) Location() string {
	if in.Whole {
		return in.Place.Word()
	}
	return in.Place.Word() + "." + in.Name
}

// Route は HTTP 経路 1 件の解析結果。
type Route struct {
	Op           *ir.Op
	Method, Path string
	Model        *ir.Model
	Inputs       []Input
}

func (r *Route) HasBody() bool {
	for i := range r.Inputs {
		if r.Inputs[i].Place == InBody {
			return true
		}
	}
	return false
}

type Union = languagevocab.Union

type Arm = languagevocab.Arm

func LiteralJSON(lit ir.Literal) string { return languagevocab.LiteralJSON(lit) }

type ExceptionStatus struct {
	Exception *ir.Exception
	Code      int64
}

// Reader は仕様の HTTP 経路・入力・通信 union を解析する（model と union は各 1 回のみ検査）。
type Reader struct {
	p       *ir.Program
	read    map[string][]Input
	unions  []*Union
	unionOf map[string]*wireUnion
	consts  []*ir.Model
	constOf map[string]bool

	errs []plugin.Diagnostic
	seen map[string]bool
}

type wireUnion struct {
	decl    *ir.Union
	ok      *Union
	problem string
}

func NewReader(p *ir.Program) *Reader {
	return &Reader{p: p, read: map[string][]Input{}, unionOf: map[string]*wireUnion{}, constOf: map[string]bool{}, seen: map[string]bool{}}
}

// Check は全名前空間の経路と例外応答形式を検査して診断（HTTP_REQ*）を返す。
func Check(p *ir.Program) []plugin.Diagnostic {
	r := NewReader(p)
	if p != nil {
		for i := range p.Namespaces {
			r.Routes(p.Namespaces[i].Name, nil)
		}
		for i := range p.Namespaces {
			for _, d := range p.Namespaces[i].Decls {
				if x, ok := ir.As[ir.Exception](d); ok {
					r.checkExceptionShape(x)
				}
			}
		}
	}
	return r.Errors()
}

// checkExceptionShape は @http.status / @http.badRequest の整合を検査する（HTTP_REQ23〜25）。
func (r *Reader) checkExceptionShape(x *ir.Exception) {
	var status, bad *ir.Application
	for i := range x.Decorators {
		switch x.Decorators[i].Decorator {
		case Status:
			status = &x.Decorators[i]
		case BadRequestAs:
			bad = &x.Decorators[i]
		}
	}
	if bad == nil {
		return
	}
	if status != nil {
		r.errorf(CodeShapeBoth, x.Name, "例外 %s に、@%s と @%s の両方が付いている（通信の上の形は、どちらか一つ）", x.Name, Status, BadRequestAs)
	}
	if l, ok := argLiteral(bad, "code"); ok {
		if n, ok := l.(ir.IntLiteral); ok && (n.Value < 400 || n.Value > 499) {
			r.errorf(CodeBadStatus, x.Name, "例外 %s の @%s のステータス %d が、400 から 499 までにない（op を呼ぶ前の失敗と同じ形で返すのは、要求の側の誤り）", x.Name, BadRequestAs, n.Value)
		}
	}
	message, ok := stringArg(bad, "message")
	if !ok {
		return
	}
	text := map[string]bool{}
	// 文言に差し込めるのは例外の形の string フィールド（HTTP_REQ5）
	for _, f := range r.p.ShapeFields(x) {
		if c, ok := r.coreOf(f.Type); ok && c == ir.CoreString {
			text[f.Name] = true
		}
	}
	for i := 0; i < len(message); i++ {
		switch message[i] {
		case '}':
			r.errorf(CodeTemplate, x.Name, "例外 %s の @%s の文言 %q の %d バイト目の } が、開いていない", x.Name, BadRequestAs, message, i+1)
		case '{':
			end := strings.IndexAny(message[i+1:], "{}")
			if end < 0 || message[i+1+end] == '{' {
				r.errorf(CodeTemplate, x.Name, "例外 %s の @%s の文言 %q の %d バイト目の { が、閉じていない", x.Name, BadRequestAs, message, i+1)
				continue
			}
			name := message[i+1 : i+1+end]
			if !text[name] {
				r.errorf(CodeTemplate, x.Name, "例外 %s の @%s の文言 %q の {%s} が、例外の、型が string の引数を指していない", x.Name, BadRequestAs, message, name)
			}
			i += 1 + end
		}
	}
}

func (r *Reader) Errors() []plugin.Diagnostic { return r.errs }

// Unions は解析済み経路の本文・結果・@http.status 例外に現れる通信可能な union 一覧（初出順）。
func (r *Reader) Unions() []*Union { return r.unions }

// LiteralModels は解析済み経路の通信型に現れるリテラル型フィールド付き model 一覧（初出順）。
func (r *Reader) LiteralModels() []*ir.Model { return r.consts }

func (r *Reader) errorf(code, at, format string, args ...any) {
	d := plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)}
	key := d.Code + "\x00" + ir.Val(d.At) + "\x00" + d.Message
	if r.seen[key] {
		return
	}
	r.seen[key] = true
	r.errs = append(r.errs, d)
}

func display(t ir.Type) string {
	if t == nil {
		return ""
	}
	return ir.Text(t)
}
