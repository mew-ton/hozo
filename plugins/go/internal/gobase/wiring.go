package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ptrHelper は使用時のみ wiring.go 末尾に出力するポインタ化ヘルパー（GO_REQ8）。
const ptrHelper = "func ptr[T any](v T) *T { return &v }\n"

func (e *emitter) genWiring() *fileGen {
	any := false
	for _, os := range e.shape.Ops {
		any = any || os.Place == golang.Wiring || hasBodied(os)
	}
	if !any {
		return nil
	}
	f := e.newFile(fileWiring, true)
	for _, os := range e.shape.Ops {
		if os.Place == golang.Wiring {
			b := newBody(e, f, os)
			b.gen()
		}
		for i, l := range os.Layers {
			if l.Bodied {
				e.genWrap(f, os, i)
			}
		}
	}
	if f.usesPtr {
		f.print(ptrHelper)
	}
	return f
}

func through(os golang.OpShape) string {
	if hasBodied(os) {
		return "デコレータ"
	}
	return "継ぎ目"
}

func hasBodied(os golang.OpShape) bool {
	for _, l := range os.Layers {
		if l.Bodied {
			return true
		}
	}
	return false
}

const wrapResult = "result"

// wrapStatements は値を返す op 向けに、デコレータ本体の包んだ関数呼び出し結果を result へ受けて末尾 return する形へ変換する（GO_REQ11）。
func wrapStatements(stmts []ir.Statement, o *ir.Op) []ir.Statement {
	if o.Returns == nil || ir.IsNever(o.Returns) {
		return stmts
	}
	name := wrapResult
	ir.WalkStatements(stmts, func(s ir.Statement) {
		if v, ok := s.(ir.ValStmt); ok && v.Name == name {
			name += "_"
		}
	})
	proceeds := func(m ir.Match) bool {
		for _, a := range m.Arms {
			if c, ok := a.Body.(ir.CallExpr); ok && c.Call.IsProceed() {
				return true
			}
		}
		return false
	}
	out := make([]ir.Statement, 0, len(stmts)+1)
	held := false
	for i, st := range stmts {
		last := i == len(stmts)-1
		var expr ir.Expr
		var span ir.Span
		switch x := st.(type) {
		case ir.CallStmt:
			if x.Call.IsProceed() {
				expr, span = ir.CallExpr{Call: x.Call}, x.Span
			}
		case ir.MatchStmt:
			if proceeds(x.Match) {
				expr, span = ir.MatchExpr{Match: x.Match}, x.Span
			}
		case ir.TryStmt:
			// try { next(); ... } では try 前に result を宣言し try 内で代入する（GO_REQ8）
			if len(x.Body) > 0 {
				if cs, isCall := x.Body[0].(ir.CallStmt); isCall && cs.Call.IsProceed() {
					body := append([]ir.Statement{ir.AssignStmt{Name: name, Expr: ir.CallExpr{Call: cs.Call}, Span: cs.Span}}, x.Body[1:]...)
					x.Body = body
					out = append(out, ir.ValStmt{Name: name, Type: o.Returns, Span: x.Span}, x)
					held = true
					continue
				}
			}
		}
		switch {
		case expr == nil:
			out = append(out, st)
		case last:
			out = append(out, ir.ReturnStmt{Expr: expr, Span: span})
		default:
			out = append(out, ir.ValStmt{Name: name, Type: o.Returns, Expr: expr, Span: span})
			held = true
		}
	}
	if held {
		out = append(out, ir.ReturnStmt{Expr: ir.AtomExpr{Atom: ir.NameAtom{Path: []string{name}}}})
	}
	return out
}

// genWrap は本体付きデコレータの外側メソッドを生成する（GO_REQ11）。
func (e *emitter) genWrap(f *fileGen, os golang.OpShape, i int) {
	o := e.op(os.FQN)
	l := os.Layers[i]
	dec, ok := golang.OpDecorator(e.p, l.Decorator)
	if o == nil || !ok || dec.Body == nil {
		e.errorf(codeInternal, os.FQN, "op %s に付いたデコレータ %s の本体が Program にない（生成器の不具合）", os.FQN, l.Decorator)
		return
	}
	syn := *o
	syn.Body = &ir.Wiring{Statements: wrapStatements(dec.Body.Statements, o)}
	b := newBodyOf(e, f, os, &syn)
	b.owner = l.Method
	b.proceed = e.layerCall(f, os, o, i+1)
	b.decoratorArgs(dec, l.Args, os.FQN, l.Decorator)
	b.block(syn.Body.Statements)
	if !b.terminated && b.ret == nil {
		b.line("return nil")
	}
	inner := e.implExpr(os)
	if i+1 < len(os.Layers) {
		inner = "@" + os.Layers[i+1].Decorator
	}
	f.print(comment(l.Method + " は op " + o.Name + " に付いた @" + l.Decorator + " の外側（デコレータの本体）。包んだ関数の呼び出しが、内側（" + inner + "）を呼ぶ。"))
	params, results := golang.Signature(o, f.im, e.reserved)
	f.printf("func (o *ops) %s {\n%s}\n\n", method(l.Method, params, results), b.buf.String())
	e.genCallWraps(f, b)
}

// decoratorArgs は、デコレータ dec の値の引数を、適用の引数 args のリテラルで、本体の名前に置く。at と decorator は、診断の文の、付け先とデコレータ。
func (b *bodyGen) decoratorArgs(dec *ir.Decorator, args []ir.Arg, at, decorator string) {
	e, f := b.e, b.f
	for _, p := range dec.Params {
		tp, isType := p.Type.(ir.TypeParam)
		if !isType || len(tp.Types) != 1 || p.Rest {
			continue
		}
		typ := tp.Types[0]
		if p.Optional {
			typ = ir.OptionalType{Of: typ}
		}
		expr := "nil"
		for _, a := range args {
			if a.Param != p.Name {
				continue
			}
			if lv, isLit := a.Value.(ir.LiteralValue); isLit {
				expr = f.literal(lv.Literal, typ)
			} else {
				e.errorf(codeInternal, at, "%s に付いた @%s の引数 %s が、リテラルでない（本体のあるデコレータの、値の引数に渡せるのは、リテラルだけ）", at, decorator, p.Name)
			}
		}
		b.scopes[0].vars[p.Name] = local{expr: expr, typ: typ}
	}
}

type local struct {
	expr string
	typ  ir.Type
}

type scope struct {
	vars   map[string]local  // Hozo の名前（引数・val・for の変数） → Go の変数
	states map[string]string // 状態の FQN → その値を読んだ Go の変数
	err    bool              // このブロックで、err を作る文（…, err := …）を、もう書いたか
}

// override は match アーム内の対象絞り込み情報（GO_REQ8）。
type override struct {
	name  string   // 対象が束縛か引数なら、その名前
	state string   // 対象が状態なら、その FQN
	path  []string // 対象のパス
	typ   ir.Type  // アームの中での型
	value string   // 対象を値として使う位置の式
	base  string   // 対象を先頭に持つ、より長いパスの、先頭の式
	// lit はリテラル型アームに絞られた際のリテラル値。
	lit ir.Literal
	// late は対象使用箇所で式を遅延生成する関数（配列の要素変換ループやアーム内状態読み直しに使用）。
	late    func(subject string) (value, base string, lit ir.Literal)
	subject string
	// check はアーム冒頭に置く述語不一致チェック呼び出し（used=true のアームにのみ出力）。
	check string
	used  *bool
}

type matchMode int

const (
	modeReturn matchMode = iota // return match …
	modeConst                   // val x = match …
	modeStmt                    // match …;
	modeAssign                  // x = match …（var x は、空の宣言の所に、もう、ある）
)

type bodyGen struct {
	e  *emitter
	f  *fileGen
	op *ir.Op
	os golang.OpShape

	buf    *strings.Builder
	depth  int
	scopes []*scope
	// taken はメソッド内で使用済みの Go 識別子集合。
	taken     map[string]bool
	overrides []override
	// pinned は現在のアーム内で再読み込みしない状態 FQN（match 対象やアーム冒頭で読んだ絞り込み状態: GO_REQ8）。
	pinned map[string]bool
	vn, kn int

	ret        ir.Type // 配線の戻り値の型（void なら nil）
	terminated bool
	// proceed は本体付きデコレータ外側メソッドでの内側層呼び出し式。
	proceed string
	// owner は、この本体を出すメソッドの名前。layered は、本体のある層を持つ呼び出しを、ここまでに数えた数。wraps は、その外側のメソッド
	owner   string
	layered int
	wraps   []callWrap
	catches []catchVar
	// ambients は、例外の本体で、ambient の値の FQN から、それを受け取る引数の名前へ（例外を作る関数は、値を引数で受け取る）。
	ambients map[string]string
}

// catchVar は catch ブロックの例外変数情報（GO_REQ8）。
type catchVar struct {
	name, err, exc string
}

func (b *bodyGen) catchOf(name string) (catchVar, bool) {
	for i := len(b.catches) - 1; i >= 0; i-- {
		if b.catches[i].name == name {
			return b.catches[i], true
		}
	}
	return catchVar{}, false
}

func newBody(e *emitter, f *fileGen, os golang.OpShape) *bodyGen {
	return newBodyOf(e, f, os, e.op(os.FQN))
}

func newBodyOf(e *emitter, f *fileGen, os golang.OpShape, o *ir.Op) *bodyGen {
	b := &bodyGen{e: e, f: f, op: o, os: os, buf: &strings.Builder{}, depth: 1, taken: map[string]bool{}}
	if o.Returns != nil && !ir.IsNever(o.Returns) {
		b.ret = o.Returns
	}
	b.push()
	for _, p := range o.Params {
		name := golang.LocalName(p.Name, e.reserved)
		b.scopes[0].vars[p.Name] = local{expr: name, typ: p.Type}
		b.taken[name] = true
	}
	// val / for 変数名は自動生成変数より先に予約する
	ir.WalkStatements(o.Body.Statements, func(s ir.Statement) {
		switch c := s.(type) {
		case ir.ValStmt:
			b.taken[golang.LocalName(c.Name, e.reserved)] = true
		case ir.ForStmt:
			b.taken[golang.LocalName(c.Var, e.reserved)] = true
		case ir.TryStmt:
			b.taken[golang.LocalName(c.Catch.Name, e.reserved)] = true
		}
	})
	return b
}

func (b *bodyGen) push() {
	b.scopes = append(b.scopes, &scope{vars: map[string]local{}, states: map[string]string{}})
}

func (b *bodyGen) pop() { b.scopes = b.scopes[:len(b.scopes)-1] }

func (b *bodyGen) line(s string) {
	b.buf.WriteString(strings.Repeat("\t", b.depth) + s + "\n")
	b.terminated = false
	if strings.Contains(s, ", err := ") && !strings.HasPrefix(s, "if ") {
		b.scopes[len(b.scopes)-1].err = true
	}
}

// needErr は未宣言の err に対する `x, err = ...` の前に `var err error` を置く（GO_REQ8）。
func (b *bodyGen) needErr() {
	for _, sc := range b.scopes {
		if sc.err {
			return
		}
	}
	b.line("var err error")
	b.scopes[len(b.scopes)-1].err = true
}
