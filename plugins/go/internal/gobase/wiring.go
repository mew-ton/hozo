package gobase

import (
	"reflect"
	"slices"
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは wiring.go（plugins/go/spec/go.hozo の Requirement.GO_REQ8）: 単位の対象の配線ごとに、ops のメソッドを一つ。
// 実行の順序は行の順で、並列にはしない。継ぎ目を持つ配線は、メソッドの名前が中身の名前（`loginBody`）になる。
// 配線も、配線が呼ぶもの（op、read、効果、分類の判定関数）も、最初の引数に ctx を取り、最後の戻り値に error を返す
// （同「op の形」）: 呼び出しには、いつも ctx を渡し、失敗は、いつも error で返す。panic は出さない。

// ptrHelper は、値をポインタにする補助（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」）。wiring.go が使っていれば、その末尾に一つだけ出す。
const ptrHelper = "func ptr[T any](v T) *T { return &v }\n"

// genWiring は定義のパッケージの wiring.go。単位の対象の配線がなければ nil。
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
		// 本体のあるデコレータの外側（plugins/go/spec/go.hozo の Requirement.GO_REQ11）: 適用ごとに、メソッド一つ。書かれた順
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

// through は、op の中身を包むものの呼び名: 層が、継ぎ目だけなら「継ぎ目」、本体のあるデコレータを含めば「デコレータ」。
func through(os golang.OpShape) string {
	if hasBodied(os) {
		return "デコレータ"
	}
	return "継ぎ目"
}

// hasBodied は、op が、本体のあるデコレータの層を持つか。
func hasBodied(os golang.OpShape) bool {
	for _, l := range os.Layers {
		if l.Bodied {
			return true
		}
	}
	return false
}

// wrapResult は、本体のあるデコレータの外側で、包んだ関数の呼び出しの結果を受ける val の名前（plugins/go/spec/go.hozo の Requirement.GO_REQ11）。
const wrapResult = "result"

// wrapStatements は、デコレータの本体の文を、値を返す op の配線として書ける形に、直す: 包んだ関数の呼び出し（か、包んだ関数の呼び出しのアームを
// 持つ match）が、最後の文なら、その return にする。後ろに文が続くなら、結果を val に受けて、最後に、その val を return する。
// 値を返さない op では、何も変えない。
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
			// try { next(); … }: 結果の val を、try の前に、空で宣言し、try のブロックの中で入れる（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「例外を受ける文」）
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

// genWrap は、op os に付いた、本体のあるデコレータ（os.Layers[i]）の外側のメソッド（plugins/go/spec/go.hozo の Requirement.GO_REQ11）。
// 本体を、op の配線として書く。包んだ関数の呼び出し は、内側の層を、op の引数のまま呼ぶ。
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
	b.proceed = e.layerCall(f, os, o, i+1)
	// デコレータの、値の引数: 適用に書いたリテラルを、その場に書く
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
		for _, a := range l.Args {
			if a.Param != p.Name {
				continue
			}
			if lv, isLit := a.Value.(ir.LiteralValue); isLit {
				expr = f.literal(lv.Literal, typ)
			} else {
				e.errorf(codeInternal, os.FQN, "op %s に付いた @%s の引数 %s が、リテラルでない（本体のあるデコレータの、値の引数に渡せるのは、リテラルだけ）", os.FQN, l.Decorator, p.Name)
			}
		}
		b.scopes[0].vars[p.Name] = local{expr: expr, typ: typ}
	}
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
}

// local は、配線の中の名前（引数、束縛）一つ: Go の式と、その値の型。
type local struct {
	expr string
	typ  ir.Type
}

// scope は、Go のブロック一つで宣言した変数。
type scope struct {
	vars   map[string]local  // Hozo の名前（引数・val・for の変数） → Go の変数
	states map[string]string // 状態の FQN → その値を読んだ Go の変数
	err    bool              // このブロックで、err を作る文（…, err := …）を、もう書いたか
}

// override は、match のアームの中の、絞り込まれた対象（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「絞り込んだ値」）。
type override struct {
	name  string   // 対象が束縛か引数なら、その名前
	state string   // 対象が状態なら、その FQN
	path  []string // 対象のパス
	typ   ir.Type  // アームの中での型
	value string   // 対象を値として使う位置の式
	base  string   // 対象を先頭に持つ、より長いパスの、先頭の式
	// lit は、対象が、リテラルの型のアームに絞られたとき（variant）の、そのリテラル。value は、そのリテラルの式
	// （当てはめる型のない形）。そうでなければ nil。
	lit ir.Literal
	// late は、value と base と lit を、対象を使う所で作る絞り込み（nil なら、上の三つを、そのまま使う）: 対象の式 subject を
	// 受けて、作る。subject が "" なら、対象が状態で、使う所で読んだ値（アームのブロックの中の文は、状態を、文ごとに読む）。
	late    func(subject string) (value, base string, lit ir.Literal)
	subject string
	// check は、アームの頭に置く、述語の食い違いを止める文の、パッケージ runtime の関数の呼び出し（narrowCheck。パッケージの名前を
	// 除く。置かないなら ""）。used は、アームの本体が、対象を
	// 使ったか（その文を置くのは、使ったアームだけ）。
	check string
	used  *bool
}

// matchMode は match の使われ方。
type matchMode int

const (
	modeReturn matchMode = iota // return match …
	modeConst                   // val x = match …
	modeStmt                    // match …;
	modeAssign                  // x = match …（var x は、空の宣言の所に、もう、ある）
)

// bodyGen は配線の op 一つの本体を作る。
type bodyGen struct {
	e  *emitter
	f  *fileGen
	op *ir.Op
	os golang.OpShape

	buf    *strings.Builder
	depth  int
	scopes []*scope
	// taken は、このメソッドの中で使った Go の識別子（引数、束縛、生成した変数）。生成する変数は、これと当たらない名前にする。
	taken     map[string]bool
	overrides []override
	// pinned は、今のアームの中で、読み直さない状態（FQN）: match が読んだ値を使う状態（対象の状態）と、枝の頭で読んだ、絞り込んだ状態
	// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「状態の参照」。決定 GO_ADR23）。
	pinned map[string]bool
	vn, kn int

	ret ir.Type // 配線の戻り値の型（void なら nil）
	// terminated は、直前に書いた文が、関数を抜ける文（return）か。
	terminated bool
	// proceed は、本体のあるデコレータの外側を書いているときの、包んだ関数の呼び出しの式（内側の層の呼び出し）。配線の本体では空。
	proceed string
	// catches は、今、中にいる catch のブロック（外から内へ）。
	catches []catchVar
}

// catchVar は、catch のブロック一つ（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「例外を受ける文」）: 仕様の、受けた例外の名前（name）と、
// 受けた失敗の変数（err。error）、仕様の例外として取り出した変数（exc。runtime.Exception）。
type catchVar struct {
	name, err, exc string
}

// catchOf は、受けた例外 name の catch のブロック（いちばん内側）。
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

// newBodyOf は、op o の形（引数と戻り値）のメソッドの中身を、o.Body の文から書く bodyGen。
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
	// val と for の変数の名前は、生成する変数（状態を読んだ値、途中の値）より先に押さえる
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

// line は、今の字下げで一行書く。err を作る文（…, err := …）なら、今のブロックで、err が見えるようになる。
func (b *bodyGen) line(s string) {
	b.buf.WriteString(strings.Repeat("\t", b.depth) + s + "\n")
	b.terminated = false
	if strings.Contains(s, ", err := ") && !strings.HasPrefix(s, "if ") {
		b.scopes[len(b.scopes)-1].err = true
	}
}

// needErr は、`x, err = <呼び出し>` の前に呼ぶ: err が、まだ、見えていなければ、`var err error` を置く
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「文」）。
func (b *bodyGen) needErr() {
	for _, sc := range b.scopes {
		if sc.err {
			return
		}
	}
	b.line("var err error")
	b.scopes[len(b.scopes)-1].err = true
}

// fresh は base を元に、まだ使っていない Go の識別子を作る（当たれば、当たらなくなるまで末尾に _ を足す）。
func (b *bodyGen) fresh(base string) string {
	name := golang.LocalName(base, b.e.reserved)
	for b.taken[name] {
		name += "_"
	}
	b.taken[name] = true
	return name
}

// temp は途中の値の変数 v0、v1、…（メソッドの中の通し番号）。kind は分類の判定の結果 k0、k1、…。引数名、束縛名、先に作った
// 変数と、import するパッケージの名前（b.e.reserved）に当たる番号は、飛ばす。
func (b *bodyGen) temp() string {
	for {
		name := "v" + strconv.Itoa(b.vn)
		b.vn++
		if !b.taken[name] && !b.e.reserved[name] {
			b.taken[name] = true
			return name
		}
	}
}

func (b *bodyGen) kind() string {
	for {
		name := "k" + strconv.Itoa(b.kn)
		b.kn++
		if !b.taken[name] && !b.e.reserved[name] {
			b.taken[name] = true
			return name
		}
	}
}

func (b *bodyGen) lookupVar(name string) (local, bool) {
	for i := len(b.scopes) - 1; i >= 0; i-- {
		if l, ok := b.scopes[i].vars[name]; ok {
			return l, true
		}
	}
	return local{}, false
}

func (b *bodyGen) stateVar(fqn string) (string, bool) {
	for i := len(b.scopes) - 1; i >= 0; i-- {
		if v, ok := b.scopes[i].states[fqn]; ok {
			return v, true
		}
	}
	return "", false
}

// zeroPrefix は、失敗や「返らない」ときの return の、値の部分: `<零値>, `。戻り値がなければ ""。
func (b *bodyGen) zeroPrefix() string {
	if b.ret == nil {
		return ""
	}
	return b.f.zero(b.ret) + ", "
}

// returnErr は `return <零値>, <errExpr>`。どの配線も error を返すので、返す先は、いつもある。
func (b *bodyGen) returnErr(errExpr string) {
	b.line("return " + b.zeroPrefix() + errExpr)
	b.terminated = true
}

// fail は失敗の扱い: `if err != nil { return <零値>, err }`（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「呼び出し」）。
func (b *bodyGen) fail() {
	b.line("if err != nil {")
	b.depth++
	b.returnErr("err")
	b.depth--
	b.line("}")
}

// gen は、メソッド一つを書く。
func (b *bodyGen) gen() {
	e, o := b.e, b.op
	b.block(o.Body.Statements)
	if !b.terminated && b.ret == nil {
		b.line("return nil") // 本体の終わり（戻り値のない配線）
	}
	name := b.os.Method
	if b.os.Body != "" {
		// 継ぎ目を持つ配線は、中身の名前のメソッド。op のコメントは、Ops のメソッドにだけ書く
		name = b.os.Body
		b.f.print(comment(name + " は op " + o.Name + " の中身（配線の本体）。外側の " + b.os.Method + " が、" + through(b.os) + "を通して呼ぶ。"))
	} else {
		b.f.print(opComment(o))
	}
	params, results := golang.Signature(o, b.f.im, e.reserved)
	b.f.printf("func (o *ops) %s {\n%s}\n\n", method(name, params, results), b.buf.String())
}

// ---- 型 ----

// strip は case を外す（絞り込みは Go の型にしない）。
func strip(t ir.Type) ir.Type {
	for {
		c, ok := t.(ir.CaseType)
		if !ok {
			return t
		}
		t = c.Of
	}
}

// modelOf は、型 t（case を外したもの）が model への ref なら、その model。
func (e *emitter) modelOf(t ir.Type) *ir.Model {
	if r, ok := strip(t).(ir.RefType); ok {
		m, _ := ir.As[ir.Model](e.lookup(r.Target))
		return m
	}
	return nil
}

func fieldOf(m *ir.Model, name string) *ir.Field {
	for i := range m.Fields {
		if m.Fields[i].Name == name {
			return &m.Fields[i]
		}
	}
	return nil
}

// optionalModel は、型 t が optional(model) なら、その中の型。
func (e *emitter) optionalModel(t ir.Type) (ir.Type, bool) {
	if o, ok := strip(t).(ir.OptionalType); ok && e.modelOf(o.Of) != nil {
		return o.Of, true
	}
	return nil, false
}

// isPointer は、型 t の Go の型がポインタか（optional で、中身が nil を持てない型）。
func (e *emitter) isPointer(t ir.Type) bool {
	o, ok := strip(t).(ir.OptionalType)
	return ok && !golang.IsNillable(o.Of, e.p)
}

// nilable は、型 t の Go の型が nil を持てるか（optional、array、インデックスの model、union）。
func (e *emitter) nilable(t ir.Type) bool {
	if _, ok := strip(t).(ir.OptionalType); ok {
		return true
	}
	return golang.IsNillable(t, e.p)
}

// sameGo は、二つの型の Go の型が同じか。
func (b *bodyGen) sameGo(s, t ir.Type) bool { return b.e.goKey(s) == b.e.goKey(t) }

// fits は、型 s の値を、型 t の位置に、式を変えずに置けるか: Go の型が同じで、包む必要もない（present が ""）。
func (b *bodyGen) fits(s, t ir.Type) bool { return b.sameGo(s, t) && b.e.present(s, t) == "" }

// present は、型 from の値を、型 to の位置に置くとき、空の値を「なし」にしないために包む、パッケージ runtime の関数の名前
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の「型をそろえる」の、T → optional(T) で、T が array かインデックスの
// model の行。決定 GO_ADR20）: to が optional(array) か、省略可能なインデックスの model で、from が省略可能でないとき。ほかは ""。
func (e *emitter) present(from, to ir.Type) string {
	if from == nil || to == nil {
		return ""
	}
	topt, ok := strip(to).(ir.OptionalType)
	if !ok {
		return ""
	}
	if _, fromOpt := strip(from).(ir.OptionalType); fromOpt {
		return ""
	}
	return e.presentOf(topt.Of)
}

// presentOf は、省略可能でない型 t の値を、省略可能な位置に置くとき、包む関数の名前: array なら PresentList、インデックスの model
// なら PresentIndex。ほかは ""。
func (e *emitter) presentOf(t ir.Type) string {
	switch x := strip(t).(type) {
	case ir.ArrayType:
		return "PresentList"
	case ir.RefType:
		if e.p.IndexOf(x) != nil {
			return "PresentIndex"
		}
	}
	return ""
}

// wrapPresent は、式 expr を、パッケージ runtime の関数 fn（present の答え）で包む。fn が "" か、expr が複合リテラル（<型>{…}。nil に
// ならない）なら、そのまま。
func (b *bodyGen) wrapPresent(fn, expr string, t ir.Type) string {
	if fn == "" || strings.HasPrefix(expr, b.f.goType(t)+"{") {
		return expr
	}
	return b.f.im.Add(runtimePath, "runtime") + "." + fn + "(" + expr + ")"
}

// goKey は、型 t の Go の型を見分ける文字列（GoType と同じ形で、ref は FQN のまま。import を足さない）。
func (e *emitter) goKey(t ir.Type) string {
	switch x := t.(type) {
	case nil, ir.NeverType:
		return ""
	case ir.CoreType:
		return ir.Text(x.Name)
	case ir.RefType:
		return x.Target
	case ir.OptionalType:
		if golang.IsNillable(x.Of, e.p) {
			return e.goKey(x.Of)
		}
		return "*" + e.goKey(x.Of)
	case ir.ArrayType:
		return "[]" + e.goKey(x.Of)
	case ir.CaseType:
		return e.goKey(x.Of)
	case ir.LiteralType:
		return e.goKey(ir.LiteralCore(x.Literal)) // Go の型は、対応する核の型
	}
	return ""
}

// assignable は、S の値を T の位置に渡せるか（main/spec/types.hozo「互換」の規則のうち、型どうしのもの）。match の型を決めるのに使う。
func (e *emitter) assignable(s, t ir.Type) bool {
	if s == nil || t == nil {
		return false
	}
	if ir.TypeEqual(s, t) {
		return true
	}
	if c, ok := s.(ir.CaseType); ok { // 規則 4、5
		if tc, ok := t.(ir.CaseType); ok {
			if tc.Classify != c.Classify || !ir.TypeEqual(tc.Of, c.Of) {
				return false
			}
			for _, k := range c.Cases {
				found := false
				for _, tk := range tc.Cases {
					found = found || tk == k
				}
				if !found {
					return false
				}
			}
			return true
		}
		return e.assignable(c.Of, t)
	}
	switch tt := t.(type) {
	case ir.OptionalType: // 規則 2
		if so, ok := s.(ir.OptionalType); ok {
			return e.assignable(so.Of, tt.Of)
		}
		return e.assignable(s, tt.Of)
	case ir.ArrayType: // 規則 6
		if sa, ok := s.(ir.ArrayType); ok {
			return e.assignable(sa.Of, tt.Of)
		}
	}
	if r, ok := s.(ir.RefType); ok { // 規則 11
		if sc, isScalar := ir.As[ir.Scalar](e.lookup(r.Target)); isScalar {
			return e.assignable(sc.Base, t)
		}
	}
	return false
}

// ---- 値（Atom） ----

// atomKeyMatches は、絞り込み ov が、名前 name（か状態 state）のパス path の先頭に当たるか。
func (ov *override) matches(name, state string, path []string) bool {
	if ov.name != name || ov.state != state || len(ov.path) > len(path) {
		return false
	}
	for i, seg := range ov.path {
		if path[i] != seg {
			return false
		}
	}
	return true
}

// narrowedFor は、名前 name（か状態 state）のパス path に掛かる絞り込みのうち、最も長いもの。
func (b *bodyGen) narrowedFor(name, state string, path []string) *override {
	var best *override
	for i := range b.overrides {
		ov := &b.overrides[i]
		if ov.matches(name, state, path) && (best == nil || len(ov.path) >= len(best.path)) {
			best = ov
		}
	}
	return best
}

// ref は、名前の Atom（束縛・引数か、状態）とパスを、Go の式とその型にする。途中に省略可能な model があれば、文の前に途中の値を作る
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の「省略可能を通るパス」）。emit が false なら、型だけを求める（コードを書かない）。
func (b *bodyGen) ref(name, state string, path []string, emit bool) (string, ir.Type) {
	expr, typ, _ := b.refLiteral(name, state, path, emit)
	return expr, typ
}

// refLiteral は ref と同じ。加えて、式が、リテラルの型で値が決まるもの（リテラルの型のフィールドを読む式と、リテラルの型の
// アームに絞られた対象。plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の「リテラルの型のフィールド」、「match」の variant）なら、そのリテラルを返す。
// そのとき、式は、当てはめる型のない形のリテラルの式（当てはめる型に合わせるのは、atom）。
func (b *bodyGen) refLiteral(name, state string, path []string, emit bool) (string, ir.Type, ir.Literal) {
	var expr string
	var typ ir.Type
	var lit ir.Literal
	rest := path
	if ov := b.narrowedFor(name, state, path); ov != nil {
		if emit && ov.used != nil {
			*ov.used = true
		}
		rest = path[len(ov.path):]
		typ = ov.typ
		value, base, vlit := ov.value, ov.base, ov.lit
		if ov.late != nil && emit {
			subject := ov.subject
			if subject == "" {
				subject, _ = b.stateVar(state)
			}
			value, base, vlit = ov.late(subject)
		}
		expr = base
		if len(rest) == 0 {
			expr, lit = value, vlit
		}
	} else if state != "" {
		v, _ := b.stateVar(state)
		expr = v
		if st, ok := ir.As[ir.State](b.e.lookup(state)); ok {
			typ = st.Type
		}
	} else {
		l, ok := b.lookupVar(name)
		if !ok {
			l = local{expr: golang.LocalName(name, b.e.reserved)}
		}
		expr, typ = l.expr, l.typ
	}
	for i, seg := range rest {
		if inner, ok := b.e.optionalModel(typ); ok {
			expr, typ = b.optionalPath(expr, inner, rest[i:], emit)
			return expr, typ, nil
		}
		m := b.e.modelOf(typ)
		if m == nil {
			return expr, nil, nil
		}
		fd := fieldOf(m, seg)
		if fd == nil {
			return expr, nil, nil
		}
		typ = fd.Type
		if lt, ok := fd.Type.(ir.LiteralType); ok {
			// リテラルの型のフィールド: 構造体に項目がない。値は、型が言う
			expr, lit = b.f.literal(lt.Literal, nil), lt.Literal
			continue
		}
		expr += "." + golang.FieldName(seg)
	}
	return expr, typ, lit
}

// optionalPath は、省略可能な model の値 x（中の型は inner）の先のフィールド rest を読む。式の型は optional(<フィールドの型>) で、
// 文の前に `var v<n> …; if x != nil { v<n> = ptr(x.F) }` を置く。残りのパスが、さらに省略可能な model を通るなら、入れ子にする。
func (b *bodyGen) optionalPath(x string, inner ir.Type, rest []string, emit bool) (string, ir.Type) {
	conds := []string{x + " != nil"}
	expr, typ := x, inner
	for i, seg := range rest {
		m := b.e.modelOf(typ)
		if m == nil {
			return expr, nil
		}
		fd := fieldOf(m, seg)
		if fd == nil {
			return expr, nil
		}
		typ = fd.Type
		if lt, ok := fd.Type.(ir.LiteralType); ok {
			expr = b.f.literal(lt.Literal, nil) // リテラルの型のフィールド: 項目がない。値は、型が言う
		} else {
			expr += "." + golang.FieldName(seg)
		}
		if i < len(rest)-1 {
			if in, ok := b.e.optionalModel(typ); ok {
				conds = append(conds, expr+" != nil")
				typ = in
			}
		}
	}
	result := ir.Optional(strip(typ))
	if !emit {
		return "", result
	}
	v := b.temp()
	b.line("var " + v + " " + b.f.goType(result))
	for _, c := range conds {
		b.line("if " + c + " {")
		b.depth++
	}
	if fn := b.e.presentOf(typ); fn != "" {
		// 省略可能でない array かインデックスの model: 途中の値があれば、空の値を「なし」にしない（決定 GO_ADR20）
		b.line(v + " = " + b.wrapPresent(fn, expr, typ))
	} else if b.e.nilable(typ) {
		b.line(v + " = " + expr)
	} else {
		b.line(v + " = " + b.f.ptr(expr))
	}
	for range conds {
		b.depth--
		b.line("}")
	}
	return v, result
}

// literal は、リテラル lit を、型 target の位置に書く Go の式（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の literal の行と「型をそろえる」）。
// target が省略可能で、Go の型がポインタなら `ptr(<型>(<リテラル>))`。target が nil（位置の型が決まらない）なら、リテラルの型の値。
func (f *fileGen) literal(lit ir.Literal, target ir.Type) string {
	if opt, ok := target.(ir.OptionalType); ok {
		inner := f.literal(lit, opt.Of)
		if golang.IsNillable(opt.Of, f.e.p) {
			return inner
		}
		if _, isDuration := lit.(ir.DurationLiteral); isDuration {
			return f.ptr(inner) // すでに型の付いた式
		}
		return f.ptr(f.goType(opt.Of) + "(" + inner + ")")
	}
	if c, ok := target.(ir.CaseType); ok {
		return f.literal(lit, c.Of)
	}
	if isUnknown(target) {
		return f.literal(lit, nil) // any に入れる値は、型の付いた式（整数は int64）
	}
	switch x := lit.(type) {
	case ir.StringLiteral:
		return strconv.Quote(x.Value)
	case ir.IntLiteral:
		if target == nil {
			return "int64(" + strconv.FormatInt(x.Value, 10) + ")"
		}
		return strconv.FormatInt(x.Value, 10)
	case ir.FloatLiteral:
		s := strconv.FormatFloat(x.Value, 'g', -1, 64)
		if !strings.ContainsAny(s, ".e") {
			s += ".0"
		}
		return s
	case ir.BooleanLiteral:
		return strconv.FormatBool(x.Value)
	case ir.DurationLiteral:
		typ := ""
		if _, isRef := target.(ir.RefType); isRef {
			typ = f.goType(target) // Duration が元の scalar
		} else {
			typ = f.goType(ir.Duration())
		}
		return typ + "(" + strconv.FormatInt(int64(x.Duration()), 10) + ")"
	}
	return "nil"
}

// literalType は、リテラルの型（対応する核の型）。
func literalType(l ir.Literal) ir.Type {
	switch l.(type) {
	case ir.StringLiteral:
		return ir.String()
	case ir.IntLiteral:
		return ir.Int()
	case ir.FloatLiteral:
		return ir.Float()
	case ir.BooleanLiteral:
		return ir.Boolean()
	case ir.DurationLiteral:
		return ir.Duration()
	}
	return nil
}

// atomType は Atom の型（コードを書かない）。none とレコードリテラルは nil。
func (b *bodyGen) atomType(a ir.Atom) ir.Type {
	switch x := a.(type) {
	case ir.NameAtom:
		if len(x.Path) == 0 {
			return nil
		}
		_, t := b.ref(x.Path[0], "", x.Path[1:], false)
		return t
	case ir.StateAtom:
		_, t := b.ref("", x.State, x.Path, false)
		return t
	case ir.LiteralAtom:
		return literalType(x.Literal)
	case ir.ListAtom:
		return x.Type
	case ir.CoalesceAtom:
		return x.Type
	case ir.AmbientAtom:
		return b.e.ambientType(x.Ambient, x.Path)
	case ir.CaughtAtom:
		return b.e.caughtType(x)
	}
	return nil
}

// atom は Atom を Go の式にする（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」）。target は、その値を渡す位置の型（当てはめる型。決まらなければ nil）。
// 戻り値は、式と、値の型（当てはめる前の型。none とレコードリテラルは target）。
func (b *bodyGen) atom(a ir.Atom, target ir.Type) (string, ir.Type) {
	switch x := a.(type) {
	case ir.NameAtom:
		if len(x.Path) == 0 {
			return "nil", nil
		}
		expr, t, lit := b.refLiteral(x.Path[0], "", x.Path[1:], true)
		if lit != nil {
			return b.f.literal(lit, target), t
		}
		return b.convert(expr, t, target), t
	case ir.StateAtom:
		expr, t, lit := b.refLiteral("", x.State, x.Path, true)
		if lit != nil {
			return b.f.literal(lit, target), t
		}
		return b.convert(expr, t, target), t
	case ir.LiteralAtom:
		return b.f.literal(x.Literal, target), literalType(x.Literal)
	case ir.NoneAtom:
		return "nil", target
	case ir.RecordAtom:
		return b.record(&x, target, nil, nil), target
	case ir.ListAtom:
		return b.list(&x), x.Type
	case ir.CoalesceAtom:
		return b.convert(b.coalesce(&x), x.Type, target), x.Type
	case ir.AmbientAtom:
		t := b.e.ambientType(x.Ambient, x.Path)
		return b.convert(b.ambient(&x, t), t, target), t
	case ir.CaughtAtom:
		t := b.e.caughtType(x)
		return b.convert(b.caught(&x, t), t, target), t
	}
	return "nil", nil
}

// list は並びのリテラル（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の list の行）: List.type のスライスのリテラル。
// 要素は、要素の型を当てはめる型にして書く（arm があれば union に入れる）。空なら <型>{}。
func (b *bodyGen) list(x *ir.ListAtom) string {
	var elem ir.Type
	if arr, ok := strip(x.Type).(ir.ArrayType); ok {
		elem = arr.Of
	}
	items := make([]string, len(x.Items))
	for i := range x.Items {
		items[i] = b.placed(x.Items[i].Value, elem, x.Items[i].Arm, nil, nil)
	}
	return b.f.goType(x.Type) + "{" + strings.Join(items, ", ") + "}"
}

// coalesce は `value ?? fallback`（同「値」の coalesce の行）: 文の前に、途中の値 v<n> と、value が nil かで分ける if を置く。式は v<n>。
func (b *bodyGen) coalesce(x *ir.CoalesceAtom) string {
	value, vt := b.atom(x.Value, nil)
	value = b.simple(value)
	v := b.temp()
	b.line("var " + v + " " + b.f.goType(x.Type))
	b.line("if " + value + " != nil {")
	b.depth++
	inner := x.Type
	if o, ok := strip(vt).(ir.OptionalType); ok {
		inner = o.Of
	}
	if _, resultOptional := strip(x.Type).(ir.OptionalType); !resultOptional && !golang.IsNillable(inner, b.e.p) {
		b.line(v + " = *" + value)
	} else {
		b.line(v + " = " + value)
	}
	b.depth--
	b.line("} else {")
	b.depth++
	b.line(v + " = " + b.placed(x.Fallback, x.Type, x.Arm, nil, nil))
	b.depth--
	b.line("}")
	return v
}

// ambient は ambient の参照（同「値」の ambient の行。決定 GO_ADR20）: 型のパッケージの、人が書いた名前と、パス。
func (b *bodyGen) ambient(x *ir.AmbientAtom, _ ir.Type) string {
	name := golang.FieldName(short(x.Ambient))
	if b.e.layout.HasTypes && !b.f.inTypes {
		name = b.f.im.Add(b.e.layout.TypesPath, b.e.layout.TypesName) + "." + name
	}
	for _, p := range x.Path {
		name += "." + golang.FieldName(p)
	}
	return name
}

// caught は受けた例外の値 e.f（同「値」の caught の行）: 文の前に、途中の値 v<n> と、受けた例外の型の switch を置く。式は v<n>。
func (b *bodyGen) caught(x *ir.CaughtAtom, t ir.Type) string {
	cv, ok := b.catchOf(x.Name)
	if !ok {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、受けた例外 %s の値が、catch のブロックの外にある（検査を通った IR には来ないはずの形）", b.op.Name, x.Name)
		return "nil"
	}
	v := b.temp()
	b.line("var " + v + " " + b.f.goType(t))
	xv := b.fresh("x")
	path := ""
	for _, p := range x.Path {
		path += "." + golang.FieldName(p)
	}
	b.line("switch " + xv + " := " + cv.exc + ".(type) {")
	for _, exc := range x.Exceptions {
		b.line("case " + b.f.goType(ir.Ref(exc)) + ":")
		b.depth++
		b.line(v + " = " + xv + path)
		b.depth--
	}
	b.line("}")
	delete(b.taken, xv)
	return v
}

// armOf は、union に入れる位置の arm（plugins/language/spec/ir-spec.hozo「配線」の ArmRef）が指す、union と、そのアームの Go の型。
func (b *bodyGen) armOf(ref *ir.ArmRef) (*ir.Union, armType, bool) {
	if u, ok := ir.As[ir.Union](b.e.lookup(ref.Union)); ok {
		for _, a := range b.e.armTypes(u) {
			if a.name == ref.Arm {
				return u, a, true
			}
		}
	}
	b.e.errorf(codeInternal, b.op.Name, "op %s の配線が、値を入れる union %s のアーム %s が Program にない（検査を通った IR には来ないはずの形）", b.op.Name, ref.Union, ref.Arm)
	return nil, armType{}, false
}

// enter は、アーム a（union u のもの）の型の式 expr を、u の位置に入れる式（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の「union に入れる」）:
// マーカーを生やした構造体のアームは、式のまま。包む型のアームは、`<Union><アーム名>{Value: <式>}`。リテラルの型のアームは、
// `<Union><アーム名>{}`（式は、使わない: 値は、型で決まっている）。
func (b *bodyGen) enter(u *ir.Union, a armType, expr string) string {
	if !a.wrapped {
		return expr
	}
	if a.literal != nil {
		return b.e.armGoType(b.f, u, a) + "{}"
	}
	return b.e.armGoType(b.f, u, a) + "{Value: " + expr + "}"
}

// placed は、Atom a を、型 target の位置に置く式。位置が arm を持てば、当てはめる型は、そのアームの型で、式を、union に入れる
// （同「union に入れる」）。path と bounds は、レコードリテラルの中の、bind で埋まる位置（record）。
func (b *bodyGen) placed(a ir.Atom, target ir.Type, arm *ir.ArmRef, path []string, bounds []boundValue) string {
	value := func(t ir.Type) string {
		if r, ok := a.(ir.RecordAtom); ok {
			return b.record(&r, t, path, bounds)
		}
		expr, _ := b.atom(a, t)
		return expr
	}
	if arm == nil {
		return value(target)
	}
	u, at, ok := b.armOf(arm)
	if !ok {
		return "nil"
	}
	if at.literal != nil {
		return b.enter(u, at, "") // アームの型の式は、書かない
	}
	return b.enter(u, at, value(at.typ))
}

// entered は、arm を持つ文（val、値を入れる文、集める文、return）の式 ex を、union に入れた式にする（同「union に入れる」）:
// 呼び出しと match は、アームの型の途中の値 v<n> に受けてから、入れる。
func (b *bodyGen) entered(ex ir.Expr, arm *ir.ArmRef) string {
	u, at, ok := b.armOf(arm)
	if !ok {
		return "nil"
	}
	switch ex := ex.(type) {
	case ir.CallExpr:
		var states []string
		statesOfCall(&ex.Call, &states)
		b.read(states, nil)
		ci := b.call(&ex.Call)
		v := b.temp()
		b.line(v + ", err := " + ci.expr)
		b.fail()
		if at.literal != nil {
			b.line("_ = " + v) // 受けた値は、使わない
			return b.enter(u, at, "")
		}
		return b.enter(u, at, b.convert(v, ci.ret, at.typ))
	case ir.AtomExpr:
		var states []string
		statesOfAtom(ex.Atom, &states)
		b.read(states, nil)
		return b.placed(ex.Atom, nil, arm, nil, nil)
	case ir.MatchExpr:
		v := b.temp()
		b.matchInto(&ex.Match, v, at.typ)
		if at.literal != nil {
			b.line("_ = " + v) // 受けた値は、使わない
		}
		return b.enter(u, at, v)
	}
	return "nil"
}

// convert は、型 from の式 expr を、型 to の位置に渡す式にする（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の「型をそろえる」）。
// Go の型が同じなら、そのまま。array の要素をそろえる必要があれば、文の前にループを置く。
func (b *bodyGen) convert(expr string, from, to ir.Type) string {
	if fn := b.e.present(from, to); fn != "" {
		// 省略可能でない array かインデックスの model → 省略可能: 中の型でそろえてから、nil を、空の値にする
		inner := strip(to).(ir.OptionalType).Of
		return b.wrapPresent(fn, b.convert(expr, from, inner), inner)
	}
	if from == nil || to == nil || b.sameGo(from, to) {
		return expr
	}
	from, to = strip(from), strip(to)
	if lt, ok := from.(ir.LiteralType); ok {
		from = ir.LiteralCore(lt.Literal) // リテラルの型の値の Go の型は、対応する核の型
	}
	if topt, ok := to.(ir.OptionalType); ok {
		if fopt, fromOpt := from.(ir.OptionalType); fromOpt {
			if isUnknown(topt.Of) && !golang.IsNillable(fopt.Of, b.e.p) {
				// *T → any: nil のポインタを、any に包まない（「なし」は、any の nil）
				src, dst := b.simple(expr), b.temp()
				b.line("var " + dst + " any")
				b.line("if " + src + " != nil {")
				b.depth++
				b.line(dst + " = *" + src)
				b.depth--
				b.line("}")
				return dst
			}
			if golang.IsNillable(fopt.Of, b.e.p) {
				// 中の Go の型が、そのまま「なし」を持つ（スライスなど）: 中の型どうしで、そろえる（array は、nil を nil のまま写す）
				return b.convert(expr, fopt.Of, topt.Of)
			}
			// 省略可能な scalar → 省略可能な元の型: ポインタの型のまま変える（決定 GO_ADR23）
			return "(" + b.f.goType(to) + ")(" + expr + ")"
		}
		inner := b.convert(expr, from, topt.Of)
		if golang.IsNillable(topt.Of, b.e.p) {
			return inner
		}
		return b.f.ptr(inner)
	}
	if isUnknown(to) {
		return expr // 規則 15: Go の any に、そのまま代入できる
	}
	switch tt := to.(type) {
	case ir.ArrayType:
		if fa, ok := from.(ir.ArrayType); ok {
			src := b.simple(expr)
			return b.convertEach(src, to, "len("+src+")", func(dst, src, idx, el string) {
				b.line(dst + "[" + idx + "] = " + b.convert(el, fa.Of, tt.Of))
			})
		}
	case ir.CoreType:
		if fc, ok := from.(ir.CoreType); ok && fc.Name == ir.CoreInt && tt.Name == ir.CoreFloat {
			return "float64(" + expr + ")"
		}
	}
	if r, ok := from.(ir.RefType); ok {
		if _, isScalar := ir.As[ir.Scalar](b.e.lookup(r.Target)); isScalar {
			return b.f.goType(to) + "(" + expr + ")" // scalar → その元の型（規則 11）
		}
	}
	return expr
}

// isUnknown は t が核の型 unknown か（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の unknown の行）。
func isUnknown(t ir.Type) bool {
	c, ok := t.(ir.CoreType)
	return ok && c.Name == ir.CoreUnknown
}

// simple は、式 expr が名前かパスでなければ（呼び出しなど）、途中の値に束縛して、その名前を返す。
func (b *bodyGen) simple(expr string) string {
	if strings.ContainsAny(expr, "(&{ ") {
		v := b.temp()
		b.line(v + " := " + expr)
		return v
	}
	return expr
}

// convertEach は、同じ長さのスライス（同じキーのマップ）を作り、要素ごとにそろえて写すループを置く。値が nil なら nil のまま。
func (b *bodyGen) convertEach(src string, to ir.Type, length string, assign func(dst, src, idx, el string)) string {
	dst := b.temp()
	goTo := b.f.goType(to)
	b.line("var " + dst + " " + goTo)
	b.line("if " + src + " != nil {")
	b.depth++
	b.line(dst + " = make(" + goTo + ", " + length + ")")
	idx, el := b.fresh("i"), b.fresh("e")
	b.line("for " + idx + ", " + el + " := range " + src + " {")
	b.depth++
	assign(dst, src, idx, el)
	b.depth--
	b.line("}")
	// ループの変数は、ループの中だけの名前。次のループが同じ名前を使える
	delete(b.taken, idx)
	delete(b.taken, el)
	b.depth--
	b.line("}")
	return dst
}

// ---- bind で埋まる位置と、レコードリテラル ----

// boundValue は、bind で埋まる位置一つ: パス（引数名から）と、読んだ状態の値。
type boundValue struct {
	path []string
	expr string
	typ  ir.Type // 状態の型
}

func hasPrefix(path, prefix []string) bool {
	if len(prefix) > len(path) {
		return false
	}
	for i := range prefix {
		if path[i] != prefix[i] {
			return false
		}
	}
	return true
}

// record は、レコードリテラル rec（書かれていない引数なら nil）を、当てはめる model の構造体リテラルにする
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」の record の行、「bind で埋まる位置」の 3 と 4）。並びは model のフィールドの順。書かれていない
// フィールド（省略可能なフィールドだけ）は書かず、零値のまま。当てはめる型が省略可能なら `&<型>{…}`。
// path は、引数名からこの値までのパス、bounds は bind で埋まる位置。
func (b *bodyGen) record(rec *ir.RecordAtom, target ir.Type, path []string, bounds []boundValue) string {
	m := b.e.modelOf(target)
	inner := strip(target)
	optional := false
	if o, ok := inner.(ir.OptionalType); ok {
		optional, inner = true, o.Of
		m = b.e.modelOf(inner)
	}
	if m == nil {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線: レコードリテラルを当てはめる model が決まらない（検査を通った IR には来ないはずの形）", b.op.Name)
		return "nil"
	}
	written := map[string]*ir.RecordField{}
	if rec != nil {
		for i := range rec.Fields {
			written[rec.Fields[i].Name] = &rec.Fields[i]
		}
	}
	var fields []string
	for i := range m.Fields {
		fd := &m.Fields[i]
		if isLiteralType(fd.Type) {
			continue // リテラルの型のフィールド: 構造体に項目がない。書いた値が合うことは、検査が確かめている
		}
		fpath := append(append([]string{}, path...), fd.Name)
		var exact *boundValue
		below := false
		for j := range bounds {
			if len(bounds[j].path) == len(fpath) && hasPrefix(bounds[j].path, fpath) {
				exact = &bounds[j]
			} else if hasPrefix(bounds[j].path, fpath) {
				below = true
			}
		}
		value := ""
		switch {
		case exact != nil: // bind で埋まる位置: 読んだ値を書く
			value = b.convert(exact.expr, exact.typ, fd.Type)
		case written[fd.Name] != nil:
			value = b.placed(written[fd.Name].Value, fd.Type, written[fd.Name].Arm, fpath, bounds)
		case below: // 書かれていないフィールドの中に、bind で埋まる位置がある
			value = b.record(nil, fd.Type, fpath, bounds)
		}
		if value != "" {
			fields = append(fields, golang.FieldName(fd.Name)+": "+value)
		}
	}
	lit := b.f.goType(inner) + "{" + strings.Join(fields, ", ") + "}"
	if optional && m.Index == nil {
		// インデックスの model は、省略可能でも、マップのまま（nil が「なし」）: & を付けない
		return "&" + lit
	}
	return lit
}

// ---- 状態の参照 ----

// statesOfAtom は、Atom が名前で読む状態（出てきた順）を out に足す。
func statesOfAtom(a ir.Atom, out *[]string) {
	switch x := a.(type) {
	case ir.StateAtom:
		addUnique(out, x.State)
	case ir.RecordAtom:
		for _, fd := range x.Fields {
			statesOfAtom(fd.Value, out)
		}
	case ir.ListAtom:
		for _, it := range x.Items {
			statesOfAtom(it.Value, out)
		}
	case ir.CoalesceAtom:
		statesOfAtom(x.Value, out)
		statesOfAtom(x.Fallback, out)
	}
}

// statesOfCall は、呼び出しが読む状態: 引数に名前で書いた状態と、bind で埋まる位置の状態。
func statesOfCall(c *ir.Call, out *[]string) {
	for _, a := range c.Args {
		statesOfAtom(a.Value, out)
	}
	for _, bp := range c.Bound {
		addUnique(out, bp.State)
	}
}

func addUnique(out *[]string, s string) {
	for _, x := range *out {
		if x == s {
			return
		}
	}
	*out = append(*out, s)
}

// read は、状態を、状態の単位の Get で読む（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「状態の参照」）。読むのは、その状態を使う文の直前。
// 変数の名前は、状態の名前（先頭を小文字に。当たれば末尾に _）。同じ状態をもう一度読むときは、同じ変数に = で代入する。
// skip は、読まない状態（match が読んだ値を使うもの）。
func (b *bodyGen) read(states []string, skip map[string]bool) {
	for _, fqn := range states {
		if skip[fqn] || b.pinned[fqn] {
			continue
		}
		u, ok := b.e.units[fqn]
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線が読む状態 %s が、名前空間 %s の状態の単位でない（検査を通った IR には来ないはずの形）", b.op.Name, fqn, b.e.view.Viewer)
			continue
		}
		get := "o." + u.Param + ".Get(ctx)"
		if v, declared := b.stateVar(fqn); declared {
			b.line(v + ", err = " + get)
		} else {
			name := short(fqn)
			v = b.fresh(strings.ToLower(name[:1]) + name[1:])
			b.scopes[len(b.scopes)-1].states[fqn] = v
			b.line(v + ", err := " + get)
		}
		b.fail()
	}
}

// ---- 呼び出し ----

// callInfo は、呼び出し一つを Go にしたもの。呼ぶ先は、どれも、最後の戻り値に error を返す。
type callInfo struct {
	expr  string
	ret   ir.Type // 呼ぶ先の戻り値の型（void と never の op と、効果は nil）
	never bool    // 「返らない」呼び出し（never を返す op）
}

// target は、呼び出しの先（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「呼び出し」の表の行）を、同じ形のメソッドの呼び出しとして見たもの:
// op か、read か、効果（宣言したものと、直に呼ぶ組み込みの効果）。どれも、最初の引数に ctx を取り、最後の戻り値に error を返す。
type target struct {
	recv   string       // メソッドの前: `o.`（同じ名前空間の op）、`o.<名前空間の引数名>.`、`o.<状態の単位の引数名>.`
	method string       // メソッドの名前
	params []ir.OpParam // ctx の後ろの引数の並び（Op.params、Read.params、Effect.params。直に呼ぶ組み込みの効果は、value 一つか、なし）
	ret    ir.Type      // 戻り値の型（void と never の op と、効果は nil）
	never  bool         // never を返す op か
	isOp   bool         // op か（bind で埋まる位置を持つのは、op の呼び出しだけ）
}

// targetOf は、呼び出し c の先。Program にないもの、状態の単位が N にないもの（検査を通った IR には来ない）は、GO-INTERNAL で false。
func (b *bodyGen) targetOf(c *ir.Call) (target, bool) {
	if _, ok := c.Callee.(ir.ProceedCallee); ok {
		// デコレータの本体の 包んだ関数の呼び出し: 内側の層。形は、op のまま（式は call が作る）
		t := target{never: ir.IsNever(b.op.Returns)}
		if b.op.Returns != nil && !t.never {
			t.ret = b.op.Returns
		}
		return t, true
	}
	return b.e.calleeTarget(c.Callee, b.op.Name)
}

// calleeTarget は、呼ぶ先 callee（op か、read か、効果）を、配線の本体の呼び出しの先として見たもの。owner は、呼ぶ op の FQN
// （診断に使う）。配線の本体と、calls の op の口の実装（plugins/go/spec/go.hozo の Requirement.GO_REQ7 の「calls の op」）が使う。
func (e *emitter) calleeTarget(callee ir.Callee, owner string) (target, bool) {
	unit := func(fqn string) (string, bool) {
		u, ok := e.units[fqn]
		if !ok {
			e.errorf(codeInternal, owner, "op %s の配線が呼ぶ %s の宛先の状態 %s が、名前空間 %s の状態の単位でない（検査を通った IR には来ないはずの形）", owner, callee, fqn, e.view.Viewer)
			return "", false
		}
		return "o." + u.Param + ".", true
	}
	switch callee := callee.(type) {
	case ir.OpCallee:
		o := e.op(callee.Op)
		if o == nil {
			break
		}
		t := target{recv: "o.", method: golang.MethodName(o.Name), params: o.Params, isOp: true, never: ir.IsNever(o.Returns)}
		if ns := e.declNS[o.Name]; ns != e.view.Viewer {
			t.recv = "o." + e.fields.deps[ns] + "."
		}
		if o.Returns != nil && !t.never {
			t.ret = o.Returns
		}
		return t, true
	case ir.ReadCallee:
		// read は、読む状態の単位の問い合わせ（read を呼べるのは、宣言した名前空間の配線だけ。NS_REQ5）
		r := e.read(callee.Read)
		u, placed := e.unitOf[callee.Read]
		if r == nil || !placed {
			break
		}
		return target{recv: "o." + u.Param + ".", method: golang.MethodName(r.Name), params: r.Params, ret: r.Returns}, true
	case ir.EffectCallee:
		switch fx := callee.Effect.(type) {
		case ir.NamedEffect:
			// 効果は、宛先の単位の命令
			x := e.effect(fx.Effect)
			u, placed := e.unitOf[fx.Effect]
			if x == nil || !placed {
				break
			}
			return target{recv: "o." + u.Param + ".", method: golang.MethodName(x.Name), params: x.Params}, true
		case ir.DirectEffect:
			// 直に呼ぶ組み込みの効果は、その状態の単位の、形で決まる命令。値を取る操作の引数は、状態の要素の型の value 一つ
			st, ok := ir.As[ir.State](e.lookup(fx.State))
			if !ok {
				break
			}
			recv, ok := unit(fx.State)
			if !ok {
				return target{}, false
			}
			t := target{recv: recv, method: golang.BuiltinMethod(ir.Text(fx.Operation))}
			if golang.BuiltinTakesValue(ir.Text(fx.Operation)) {
				t.params = []ir.OpParam{{Name: ir.DirectEffectParam, Type: st.Element}}
			}
			return t, true
		}
	}
	e.errorf(codeInternal, owner, "op %s の配線が呼ぶ %v が Program にないか、その状態の単位が名前空間 %s にない（検査を通った IR には来ないはずの形）", owner, callee, e.view.Viewer)
	return target{}, false
}

// call は、呼び出しの式を作る（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「呼び出し」、Requirement.GO_REQ8 の「bind で埋まる位置」）。呼ぶ先が op でも、read でも、効果でも、
// 同じ形のメソッドの呼び出しになる。bind で埋まる位置の状態は、先に read で読んであること。
func (b *bodyGen) call(c *ir.Call) callInfo {
	e := b.e
	t, ok := b.targetOf(c)
	if !ok {
		return callInfo{expr: "nil"}
	}
	if c.IsProceed() {
		return callInfo{expr: b.proceed, ret: t.ret, never: t.never}
	}
	var bounds []boundValue
	if t.isOp { // bind は、read と効果の引数を埋めない
		for _, bp := range c.Bound {
			st, ok := ir.As[ir.State](e.lookup(bp.State))
			v, read := b.stateVar(bp.State)
			if !ok || !read || len(bp.Path) == 0 {
				continue
			}
			bounds = append(bounds, boundValue{path: bp.Path, expr: v, typ: st.Type})
		}
	}
	args := []string{"ctx"}
	for _, p := range t.params {
		var written ir.Atom
		var into *ir.ArmRef
		for i := range c.Args {
			if c.Args[i].Param == p.Name {
				written, into = c.Args[i].Value, c.Args[i].Arm
			}
		}
		var whole *boundValue
		below := false
		for i := range bounds {
			if bounds[i].path[0] != p.Name {
				continue
			}
			if len(bounds[i].path) == 1 {
				whole = &bounds[i]
			} else {
				below = true
			}
		}
		arg := ""
		switch {
		case whole != nil: // 位置が引数そのもの
			arg = b.convert(whole.expr, whole.typ, p.Type)
		case written != nil:
			arg = b.placed(written, p.Type, into, []string{p.Name}, bounds)
		case below: // 渡されていない引数の中のフィールド
			arg = b.record(nil, p.Type, []string{p.Name}, bounds)
		default: // 渡されていない省略可能な引数
			arg = "nil"
		}
		args = append(args, arg)
	}
	return callInfo{expr: t.recv + t.method + "(" + strings.Join(args, ", ") + ")", ret: t.ret, never: t.never}
}

// throwValue は、アームの本体の `throw E`、`throw E(<値>, …)` が作る例外の値（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「アームの本体」）:
// 例外の構造体のリテラル。フィールドは例外の引数（Exception.params の順）で、いつもすべて書く。値は、引数の型を当てはめる型にして
// 「値」の規則で書く。渡されていない省略可能な引数は nil。
func (b *bodyGen) throwValue(t *ir.ThrowBody) string {
	if t.Caught != nil {
		// throw e: 受けた失敗を、包み直さずに返す
		cv, ok := b.catchOf(ir.Val(t.Caught))
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線の throw %s が、catch のブロックの外にある（検査を通った IR には来ないはずの形）", b.op.Name, ir.Val(t.Caught))
			return "nil"
		}
		return cv.err
	}
	typ := b.f.goType(ir.Ref(t.Exception))
	x, ok := ir.As[ir.Exception](b.e.lookup(t.Exception))
	if !ok {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線が投げる %s が Program にない（検査を通った IR には来ないはずの形）", b.op.Name, t.Exception)
		return "nil"
	}
	var fields, args []string
	for _, p := range x.Params {
		value := "nil"
		for i := range t.Args {
			if t.Args[i].Param == p.Name {
				value = b.placed(t.Args[i].Value, p.Type, t.Args[i].Arm, nil, nil)
			}
		}
		fields = append(fields, golang.FieldName(p.Name)+": "+value)
		args = append(args, value)
	}
	if x.Shape != nil && x.Body != nil {
		// 形と本体を持つ例外は、作る関数で作る（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」。決定 GO_ADR20）
		ctor := "New" + typ
		if i := strings.LastIndex(typ, "."); i >= 0 {
			ctor = typ[:i+1] + "New" + typ[i+1:]
		}
		return ctor + "(" + strings.Join(args, ", ") + ")"
	}
	return typ + "{" + strings.Join(fields, ", ") + "}"
}

// ---- 文 ----

// usesName は、文の列のどこかで、名前 name（束縛名か引数名）が参照されているか。
func usesName(stmts []ir.Statement, name string) bool {
	var inAtom func(a ir.Atom) bool
	inAtom = func(a ir.Atom) bool {
		switch x := a.(type) {
		case ir.NameAtom:
			return len(x.Path) > 0 && x.Path[0] == name
		case ir.RecordAtom:
			for _, fd := range x.Fields {
				if inAtom(fd.Value) {
					return true
				}
			}
		}
		return false
	}
	inCall := func(c *ir.Call) bool {
		for _, a := range c.Args {
			if inAtom(a.Value) {
				return true
			}
		}
		return false
	}
	inMatch := func(m *ir.Match) bool {
		if a := m.SubjectAtom(); a != nil && inAtom(a) {
			return true
		}
		for _, arm := range m.Arms {
			switch body := arm.Body.(type) {
			case ir.CallExpr:
				if inCall(&body.Call) {
					return true
				}
			case ir.AtomExpr:
				if inAtom(body.Atom) {
					return true
				}
			case ir.ThrowBody:
				for _, a := range body.Args {
					if inAtom(a.Value) {
						return true
					}
				}
			}
		}
		return false
	}
	inExpr := func(x ir.Expr) bool {
		switch y := x.(type) {
		case ir.CallExpr:
			return inCall(&y.Call)
		case ir.MatchExpr:
			return inMatch(&y.Match)
		case ir.AtomExpr:
			return inAtom(y.Atom)
		}
		return false
	}
	used := false
	ir.WalkStatements(stmts, func(s ir.Statement) {
		if used {
			return
		}
		if f, ok := s.(ir.ForStmt); ok {
			used = inAtom(f.Of)
			return
		}
		if t, ok := s.(ir.ThrowStmt); ok {
			for _, a := range t.Throw.Args {
				if inAtom(a.Value) {
					used = true
				}
			}
			return
		}
		if x, ok := ir.StatementExpr(s); ok {
			used = inExpr(x)
		}
	})
	return used
}

// bind は、束縛名 name を、型 typ の Go の変数として、今のブロックに足す。
func (b *bodyGen) bind(name string, typ ir.Type) string {
	goName := golang.LocalName(name, b.e.reserved)
	b.taken[goName] = true
	b.scopes[len(b.scopes)-1].vars[name] = local{expr: goName, typ: typ}
	return goName
}

// stmt は文一つ。rest は、同じブロックの、後ろの文（val が読まれるかの判定）。
func (b *bodyGen) stmt(s ir.Statement, rest []ir.Statement) {
	switch x := s.(type) {
	case ir.ValStmt:
		if x.Expr == nil {
			// 空の宣言: var x T
			name := b.bind(x.Name, x.Type)
			b.line("var " + name + " " + b.f.goType(x.Type))
			b.markUnused(name, x.Name, rest)
			return
		}
		if x.Arm != nil {
			// union に入れる: var x <union の Go の型> = <包んだ式>
			expr := b.entered(x.Expr, x.Arm)
			name := b.bind(x.Name, x.Type)
			b.line("var " + name + " " + b.f.goType(x.Type) + " = " + expr)
			b.markUnused(name, x.Name, rest)
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			ci := b.call(&ex.Call)
			if x.Type != nil && ci.ret != nil && !b.fits(ci.ret, x.Type) {
				// 型を書いた val で、型をそろえる
				v := b.temp()
				b.line(v + ", err := " + ci.expr)
				b.fail()
				name := b.bind(x.Name, x.Type)
				b.line(name + " := " + b.convert(v, ci.ret, x.Type))
				b.markUnused(name, x.Name, rest)
				return
			}
			name := b.bind(x.Name, ci.ret)
			b.line(name + ", err := " + ci.expr)
			b.fail()
			b.markUnused(name, x.Name, rest)
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			// 型を書いた val で、型を付けて宣言する場合（Requirement.GO_REQ8 の「文」の表の val x = 値 の行）: 値をそのまま置けない
			// （fits でない）か、atomType が型を返さない（レコードリテラルと none）
			if at := b.atomType(ex.Atom); x.Type != nil && (at == nil || !b.fits(at, x.Type)) {
				expr, _ := b.atom(ex.Atom, x.Type)
				name := b.bind(x.Name, x.Type)
				b.line("var " + name + " " + b.f.goType(x.Type) + " = " + expr)
				b.markUnused(name, x.Name, rest)
				return
			}
			expr, typ := b.atom(ex.Atom, nil)
			name := b.bind(x.Name, typ)
			b.line(name + " := " + expr)
			b.markUnused(name, x.Name, rest)
		case ir.MatchExpr:
			b.match(&ex.Match, modeConst, x.Name, x.Type, rest)
		}
	case ir.AssignStmt:
		l, ok := b.lookupVar(x.Name)
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線が、宣言のない val %s に値を入れている（検査を通った IR には来ないはずの形）", b.op.Name, x.Name)
			return
		}
		if x.Arm != nil {
			b.line(l.expr + " = " + b.entered(x.Expr, x.Arm))
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			ci := b.call(&ex.Call)
			if ci.ret != nil && l.typ != nil && !b.fits(ci.ret, l.typ) {
				v := b.temp()
				b.line(v + ", err := " + ci.expr)
				b.fail()
				b.line(l.expr + " = " + b.convert(v, ci.ret, l.typ))
				return
			}
			b.needErr()
			b.line(l.expr + ", err = " + ci.expr)
			b.fail()
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			expr, _ := b.atom(ex.Atom, l.typ)
			b.line(l.expr + " = " + expr)
		case ir.MatchExpr:
			b.match(&ex.Match, modeAssign, x.Name, l.typ, nil)
		}
	case ir.CollectStmt:
		l, ok := b.lookupVar(x.Name)
		if !ok {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線が、宣言のない val %s に集めている（検査を通った IR には来ないはずの形）", b.op.Name, x.Name)
			return
		}
		var elem ir.Type
		if arr, isArray := strip(l.typ).(ir.ArrayType); isArray {
			elem = arr.Of
		}
		if x.Arm != nil {
			b.line(l.expr + " = append(" + l.expr + ", " + b.entered(x.Expr, x.Arm) + ")")
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			ci := b.call(&ex.Call)
			v := b.temp()
			b.line(v + ", err := " + ci.expr)
			b.fail()
			value := v
			if elem != nil && ci.ret != nil {
				value = b.convert(v, ci.ret, elem)
			}
			b.line(l.expr + " = append(" + l.expr + ", " + value + ")")
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			expr, _ := b.atom(ex.Atom, elem)
			b.line(l.expr + " = append(" + l.expr + ", " + expr + ")")
		case ir.MatchExpr:
			// v<n> に、val v<n> = match と同じに受けてから、集める
			v := b.temp()
			b.matchInto(&ex.Match, v, elem)
			b.line(l.expr + " = append(" + l.expr + ", " + v + ")")
		}
	case ir.ReturnStmt:
		if x.Arm != nil {
			b.returnValue(b.entered(x.Expr, x.Arm))
			return
		}
		switch ex := x.Expr.(type) {
		case ir.CallExpr:
			var states []string
			statesOfCall(&ex.Call, &states)
			b.read(states, nil)
			b.returnCall(b.call(&ex.Call))
		case ir.AtomExpr:
			var states []string
			statesOfAtom(ex.Atom, &states)
			b.read(states, nil)
			expr, _ := b.atom(ex.Atom, b.ret)
			b.returnValue(expr)
		case ir.MatchExpr:
			b.match(&ex.Match, modeReturn, "", nil, nil)
		}
	case ir.CallStmt:
		var states []string
		statesOfCall(&x.Call, &states)
		b.read(states, nil)
		b.callStmt(b.call(&x.Call))
	case ir.MatchStmt:
		b.match(&x.Match, modeStmt, "", nil, nil)
	case ir.DisjointStmt:
		// 直列に出す: // disjoint の一行と、一つの Go のブロック。ブロックのアームは、Go のブロック。文の一つのアームは、その文のまま
		b.line("// disjoint")
		b.line("{")
		b.depth++
		b.push()
		for _, arm := range x.Arms {
			if !arm.Block && len(arm.Statements) == 1 {
				b.stmt(arm.Statements[0], nil)
				continue
			}
			b.line("{")
			b.depth++
			b.push()
			b.block(arm.Statements)
			b.pop()
			b.depth--
			b.line("}")
		}
		b.pop()
		b.depth--
		b.line("}")
	case ir.TryStmt:
		b.tryStmt(x)
	case ir.ThrowStmt:
		var states []string
		for i := range x.Throw.Args {
			statesOfAtom(x.Throw.Args[i].Value, &states)
		}
		b.read(states, nil)
		b.returnErr(b.throwValue(&x.Throw))
	case ir.ForStmt:
		var states []string
		statesOfAtom(x.Of, &states)
		b.read(states, nil)
		seq, _ := b.atom(x.Of, nil)
		if x.Disjoint {
			b.line("// disjoint")
		}
		if usesName(x.Body, x.Var) {
			v := golang.LocalName(x.Var, b.e.reserved)
			b.line("for _, " + v + " := range " + seq + " {")
			b.depth++
			b.push()
			b.scopes[len(b.scopes)-1].vars[x.Var] = local{expr: v, typ: x.VarType}
		} else {
			b.line("for range " + seq + " {")
			b.depth++
			b.push()
		}
		b.block(x.Body)
		b.pop()
		b.depth--
		b.line("}")
	}
}

// tryStmt は、例外を受ける文（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「例外を受ける文」）: try のブロックを、その場で呼ぶ関数にして、その失敗を、
// catch のブロックで受ける。受けるのは、仕様の例外（runtime.Exception）だけで、そうでない失敗は、そのまま返す。
func (b *bodyGen) tryStmt(x ir.TryStmt) {
	caught := b.fresh("caught")
	b.line("// try")
	// 関数は、基底が出すほかの関数と同じに、ctx を取り、error を返す（plugins/go/spec/go.hozo の Requirement.GO_REQ6）
	b.line("if " + caught + " := func(ctx " + b.f.im.Add("context", "context") + ".Context) error {")
	b.depth++
	b.push()
	ret := b.ret
	b.ret = nil // 関数の戻り値は error だけ: 失敗の扱いは return err
	b.block(x.Body)
	if !b.terminated {
		b.line("return nil")
	}
	b.ret = ret
	b.pop()
	b.depth--
	b.line("}(ctx); " + caught + " != nil {")
	b.depth++
	b.push()
	// 受けた例外の名前は、val と同じに、先に押さえてある（newBodyOf）。見えている名前と当たらない（WIRE_REQ4）
	exc := golang.LocalName(x.Catch.Name, b.e.reserved)
	b.line("// catch (" + x.Catch.Name + ")")
	b.line("var " + exc + " " + b.f.im.Add(runtimePath, "runtime") + ".Exception")
	b.line("if !" + b.f.im.Add("errors", "errors") + ".As(" + caught + ", &" + exc + ") {")
	b.depth++
	b.returnErr(caught)
	b.depth--
	b.line("}")
	b.catches = append(b.catches, catchVar{name: x.Catch.Name, err: caught, exc: exc})
	b.block(x.Catch.Body)
	b.catches = b.catches[:len(b.catches)-1]
	b.pop()
	b.depth--
	b.line("}")
}

// caughtSwitch は、受けた例外の match（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「例外を受ける文」）: 型の switch。アームごとに case 一つで、そのアームが
// 受けるケースの例外の型を、分類の宣言の順に並べる。残りのケースを受けるアームは default。残りのケースがない分類では、
// default は、受けた失敗を、そのまま返す。mode、x、t は、アームの本体の使われ方（matchSwitch と同じ）。
func (b *bodyGen) caughtSwitch(m *ir.Match, cs ir.CaughtSubject, mode matchMode, x string, t ir.Type) {
	cv, ok := b.catchOf(cs.Name)
	c, isClassify := ir.As[ir.Classify](b.e.lookup(m.Classify))
	if !ok || !isClassify {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、受けた例外 %s の match が、catch のブロックの外にあるか、分類 %s が Program にない（検査を通った IR には来ないはずの形）", b.op.Name, cs.Name, m.Classify)
		return
	}
	b.line("switch " + cv.exc + ".(type) {")
	hasDefault := false
	for i := range m.Arms {
		a := &m.Arms[i]
		var types []string
		rest := false
		for _, k := range c.Cases {
			if !slices.Contains(a.Cases, k.Name) {
				continue
			}
			rest = rest || (k.Rest != nil && *k.Rest)
			for _, exc := range k.Exceptions {
				types = append(types, b.f.goType(ir.Ref(exc)))
			}
		}
		switch {
		case rest:
			hasDefault = true
			b.line("default: // " + armCasesText(a))
		case len(types) == 0:
			continue
		default:
			b.line("case " + strings.Join(types, ", ") + ": // " + armCasesText(a))
		}
		b.depth++
		b.push()
		b.read(armStates(a), nil)
		b.armBody(nil, a, mode, x, t)
		b.pop()
		b.depth--
	}
	if !hasDefault {
		b.line("default:")
		b.depth++
		b.returnErr(cv.err)
		b.depth--
	}
	b.line("}")
}

// block は、ブロック一つの文の並びを書く。
func (b *bodyGen) block(stmts []ir.Statement) {
	for i, s := range stmts {
		b.stmt(s, stmts[i+1:])
	}
}

// markUnused は、束縛が下の行で使われていなければ `_ = x` を足す（WIRE_REQ8 は warning。Go は、使わない変数をコンパイルしない）。
func (b *bodyGen) markUnused(goName, hozoName string, rest []ir.Statement) {
	if !usesName(rest, hozoName) {
		b.line("_ = " + goName)
	}
}

// returnValue は `return <値>, nil`。
func (b *bodyGen) returnValue(expr string) {
	b.line("return " + expr + ", nil")
	b.terminated = true
}

// returnNever は、「返らない」呼び出しの文と return: `return <零値>, <呼び出し>`。
func (b *bodyGen) returnNever(ci callInfo) {
	b.returnErr(ci.expr)
}

// returnCall は `return 呼び出し`（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「文」）: 型をそろえる必要がなければ `return <呼び出し>`（戻り値の並びは、
// 呼ぶ先も、この配線も `(T, error)`）。型をそろえる必要があれば、v<n> に束縛して失敗の扱いを置いてから
// `return <そろえた値>, nil`。
func (b *bodyGen) returnCall(ci callInfo) {
	switch {
	case ci.never:
		b.returnNever(ci)
	case ci.ret == nil || b.ret == nil:
		// 値のない呼び出し（検査を通った IR では、return には来ない）
		b.callStmt(ci)
		b.line("return nil")
		b.terminated = true
	case b.fits(ci.ret, b.ret):
		b.line("return " + ci.expr)
		b.terminated = true
	default:
		v := b.temp()
		b.line(v + ", err := " + ci.expr)
		b.fail()
		b.returnValue(b.convert(v, ci.ret, b.ret))
	}
}

// callStmt は `呼び出し;`: `if err := <呼び出し>; err != nil { return <零値>, err }`。値を返す op なら、値を捨てる
// （`if _, err := …`）。
func (b *bodyGen) callStmt(ci callInfo) {
	if ci.never {
		b.returnNever(ci)
		return
	}
	lhs := "err"
	if ci.ret != nil {
		lhs = "_, err"
	}
	b.line("if " + lhs + " := " + ci.expr + "; err != nil {")
	b.depth++
	b.returnErr("err")
	b.depth--
	b.line("}")
}

// ---- match ----

// subjectText は、match の対象の、仕様に書いたままのパス（コメント用）。
func subjectText(a ir.Atom) string {
	switch x := a.(type) {
	case ir.NameAtom:
		return strings.Join(x.Path, ".")
	case ir.StateAtom:
		return strings.Join(append([]string{short(x.State)}, x.Path...), ".")
	case ir.LiteralAtom:
		switch l := x.Literal.(type) {
		case ir.StringLiteral:
			return strconv.Quote(l.Value)
		case ir.IntLiteral:
			return strconv.FormatInt(l.Value, 10)
		case ir.FloatLiteral:
			return strconv.FormatFloat(l.Value, 'g', -1, 64)
		case ir.BooleanLiteral:
			return strconv.FormatBool(l.Value)
		}
	case ir.NoneAtom:
		return "none"
	}
	return "{…}"
}

// matchPlan は、match 一つの分け方（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「分け方」の表）。
type matchPlan struct {
	m        *ir.Match
	classify *ir.Classify // 標準の分類なら nil
	// form は分け方: "nil"（`if <対象> != nil`）、"len"（`if len(<対象>) != 0`）、"type"（`switch <対象>.(type)`）、
	// "value"（述語で決まる値の分類・op の分類）、"state"（述語で決まる状態の分類）、"bool"（`if <対象>`）、
	// "optbool"（三つに分ける形。対象の型が boolean?）。
	form string
	// 対象
	subject     string   // Go の式
	subjectType ir.Type  // 対象の型（アームの外での型）
	key         override // 対象の名前・状態・パス（絞り込みを掛ける相手）。対象が名前でない Atom なら、どれも空
	hasKey      bool
	// subjectState は、match が読んだ値を使う状態（対象が状態のとき）。アームの中では読み直さない。
	subjectState string
	// freshState は、対象の状態を、この match のために新しい変数に読んだか（どの枝も書かないときに `_ =` を足すため）。
	freshState bool
}

// armCasesText は、アームが受けるケースの名前（`, ` でつなぐ）。else のアームも、受けるケースの名前
// （plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」: else のアームは、受けるケースを名前で並べたアームと、同じコードになる）。
func armCasesText(a *ir.MatchArm) string {
	return strings.Join(a.Cases, ", ")
}

// plan は、match の分け方と対象を決め、対象を読む（状態なら Get、名前でない Atom なら v<n> に束縛）。
func (b *bodyGen) plan(m *ir.Match) *matchPlan {
	e := b.e
	p := &matchPlan{m: m}
	switch {
	case m.Classify == ir.ClassifyNullable:
		p.form = "nil"
	case m.Classify == ir.ClassifyList:
		p.form = "len"
	default:
		c, ok := ir.As[ir.Classify](e.lookup(m.Classify))
		if !ok {
			e.errorf(codeInternal, b.op.Name, "op %s の配線の match の分類 %s が Program にない", b.op.Name, m.Classify)
			return nil
		}
		p.classify = c
		_, isState := c.SubjectStates()
		switch {
		case c.DecidedBy == ir.DecidedPredicate && isState:
			p.form = "state"
		case c.DecidedBy == ir.DecidedPredicate:
			p.form = "value"
		default:
			p.form = "nil"
			for _, cs := range c.Cases {
				if len(cs.As) > 0 && cs.As[0].By == ir.NarrowVariant {
					p.form = "type"
				}
				if len(cs.As) > 0 && cs.As[0].By == ir.NarrowLiteral {
					p.form = "bool" // 対象が boolean の値
					if _, optional := strip(c.SubjectType()).(ir.OptionalType); optional {
						p.form = "optbool" // 対象が boolean?（状態の分類は、GO_REQ23 が断っている）
					}
				}
			}
		}
	}
	switch s := m.Subject.(type) {
	case ir.ValueSubject:
		var states []string
		statesOfAtom(s.Atom, &states)
		switch a := s.Atom.(type) {
		case ir.NameAtom:
			p.subject, p.subjectType = b.ref(a.Path[0], "", a.Path[1:], true)
			p.key, p.hasKey = override{name: a.Path[0], path: a.Path[1:]}, true
		case ir.StateAtom:
			_, declared := b.stateVar(a.State)
			b.read(states, nil)
			p.freshState = !declared
			p.subject, p.subjectType = b.ref("", a.State, a.Path, true)
			p.key, p.hasKey = override{state: a.State, path: a.Path}, true
			p.subjectState = a.State
		default:
			// 対象が名前でない Atom（リテラル、レコードリテラル、none）なら、v<n> に束縛してから分ける
			var target ir.Type
			if p.classify != nil {
				target = p.classify.SubjectType()
			}
			b.read(states, nil)
			expr, typ := b.atom(s.Atom, target)
			if target == nil {
				target = typ
			}
			if target == nil {
				e.errorf(codeInternal, b.op.Name, "op %s の配線の match の対象の型が決まらない", b.op.Name)
				return nil
			}
			v := b.temp()
			if _, isRecord := s.Atom.(ir.RecordAtom); isRecord {
				b.line(v + " := " + expr) // 構造体リテラルが型を持つ
			} else {
				b.line("var " + v + " " + b.f.goType(target) + " = " + expr)
			}
			p.subject, p.subjectType = v, target
		}
	case ir.ClassifyOwnedSubject:
		if p.form == "state" {
			break
		}
		// 型で決まる状態の分類: 対象の状態を読んでから、その値を対象にして分ける
		states, _ := p.classify.SubjectStates()
		if len(states) != 1 {
			e.errorf(codeInternal, b.op.Name, "op %s の配線の match の、型で決まる状態の分類 %s の対象が一つでない", b.op.Name, m.Classify)
			return nil
		}
		_, declared := b.stateVar(states[0])
		b.read(states, nil)
		p.freshState = !declared
		p.subject, p.subjectType = b.ref("", states[0], nil, true)
		p.key, p.hasKey = override{state: states[0]}, true
		p.subjectState = states[0]
	}
	return p
}

// narrowBy は、アーム a の、対象（状態の分類なら状態 state）の絞り込みの種類。標準の分類は presence。
func (p *matchPlan) narrowBy(a *ir.MatchArm, state string) ir.NarrowBy {
	if p.classify == nil {
		return ir.NarrowPresence
	}
	for _, name := range a.Cases {
		if cs := p.classify.Case(name); cs != nil {
			for _, as := range cs.As {
				if ir.Val(as.State) == state || as.State == nil {
					return as.By
				}
			}
		}
	}
	return nil
}

// narrow は、アーム a の中での絞り込みを b.overrides に足す（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「絞り込んだ値」）。
// 戻り値は、枝の頭のコメントの「<対象> は <型>」の部分（絞り込まれなければ ""）。
func (b *bodyGen) narrow(p *matchPlan, a *ir.MatchArm) string {
	var texts []string
	for _, n := range a.Narrowed {
		ov := override{typ: n.Type}
		var subject string
		var from ir.Type
		text := ""
		read := true
		if n.State != nil { // 状態の分類での match
			st, ok := ir.As[ir.State](b.e.lookup(ir.Val(n.State)))
			if !ok {
				continue
			}
			subject, read = b.stateVar(ir.Val(n.State))
			ov.state, from = ir.Val(n.State), st.Type
			text = short(ir.Val(n.State))
		} else {
			if !p.hasKey {
				continue // 対象が名前でない Atom なら、絞り込みは何にも掛からない
			}
			ov.name, ov.state, ov.path = p.key.name, p.key.state, p.key.path
			subject, from = p.subject, p.subjectType
			text = subjectText(p.m.SubjectAtom())
		}
		// ケースで絞っただけで、もとの型が同じアームは、Go の型が変わらないので、コメントに書かない
		if golang.TypeDisplay(n.Type) != golang.TypeDisplay(from) {
			texts = append(texts, text+" は "+golang.TypeDisplay(n.Type))
		}
		by := p.narrowBy(a, ir.Val(n.State))
		narrowedType := n.Type
		late := func(subject string) (value, base string, lit ir.Literal) {
			return b.narrowedValue(p, subject, from, narrowedType, by)
		}
		if read {
			// まだ読んでいない状態（read が偽）は、アームが使わない: 確かめの文は、要らない
			ov.check, ov.used = b.narrowCheck(p, a, subject, from, narrowedType, by), new(bool)
		}
		if read && b.narrowLoops(from, narrowedType, by) {
			// 並びを、scalar の並びに絞り込む: 式一つでは変えられないので、対象を使う所ごとに、その文の前に、ループを置く（決定 GO_ADR23）
			ov.value, ov.base, ov.subject, ov.late = subject, subject, subject, late
		} else if read {
			ov.value, ov.base, ov.lit = late(subject)
		} else {
			// アームに入る所では、この状態を、まだ読んでいない（式のアームが使っていないか、アームのブロックの文が、文ごとに読む）:
			// 絞り込んだ値の式は、使う所で読んだ値から作る
			ov.late = late
		}
		b.overrides = append(b.overrides, ov)
	}
	return strings.Join(texts, "、")
}

// narrowCheck は、アーム a の頭に置く、述語の食い違いを止める文（同「絞り込んだ値」の「述語が、宣言と食い違うケースを返した
// とき」。決定 GO_ADR23）: 型 from の対象（式 subject）を、型 to に絞り込むアームで、値の形で判る食い違い（省略可能を外すのに、
// 値がない。union を、アームの型に絞り込むのに、別のアーム）を、パッケージ runtime の関数で確かめる。戻り値は、その関数の
// 呼び出し（パッケージの名前を除く: import は、文を置くときに足す）。置かないなら ""。
// 置くのは、食い違いが届くアームだけ: 述語で決まる状態の分類と、絞り込みの種類が predicate の、値の分類・op の分類（型で決まる
// 絞り込みのケースは、判定関数が、値を確かめてから述語を呼ぶ）。
func (b *bodyGen) narrowCheck(p *matchPlan, a *ir.MatchArm, subject string, from, to ir.Type, by ir.NarrowBy) string {
	if p.form != "state" && !(p.form == "value" && by == ir.NarrowPredicate) {
		return ""
	}
	inner := strip(from)
	o, fromOpt := inner.(ir.OptionalType)
	if fromOpt {
		inner = o.Of
	}
	if _, toOpt := strip(to).(ir.OptionalType); toOpt {
		return "" // 省略可能を外さない絞り込みは、値の形で判らない
	}
	names := strconv.Quote(p.m.Classify) + ", " + strconv.Quote(armCasesText(a))
	if u := b.e.unionOf(from); u != nil && !b.sameGo(inner, to) {
		if arm, ok := b.e.variantArm(u, strip(to), p.m.Classify); ok {
			return "MustNarrowTo[" + b.e.armGoType(b.f, u, arm) + "](" + subject + ", " + names + ")"
		}
	}
	if fromOpt {
		return "MustNarrow(" + subject + " != nil, " + names + ")"
	}
	return ""
}

// narrowedValue は、アームの中で、型 from の対象（式 subject）を、型 to に絞り込んだ値の式（同「絞り込んだ値」）: 対象を値として使う
// 位置の式 value と、対象を先頭に持つ、より長いパスの、先頭の式 base。リテラルの型のアームに絞られたなら、そのリテラル lit。
func (b *bodyGen) narrowedValue(p *matchPlan, subject string, from, to ir.Type, by ir.NarrowBy) (value, base string, lit ir.Literal) {
	value, base = subject, subject
	if b.sameGo(from, to) {
		return value, base, nil
	}
	// predicate の絞り込みが、省略可能な union を、アームの型に絞り込む（Page? を Title に）ときも、式は variant と同じ（決定 GO_ADR23）
	unionArm := false
	if by == ir.NarrowPredicate {
		if o, ok := strip(from).(ir.OptionalType); ok && b.e.unionOf(from) != nil {
			_, stillOptional := strip(to).(ir.OptionalType)
			unionArm = !stillOptional && !b.sameGo(o.Of, to)
		}
	}
	switch {
	// 残りのケースで対象の型が変わるのは、残りのアームがちょうど一つの variant だけで、式は variant と同じ
	case by == ir.NarrowVariant, by == ir.NarrowElse, unionArm:
		if u := b.e.unionOf(from); u != nil {
			// アームを探すのは、絞り込みを捨てた、もとの型で（アームの中の対象の型は case(C, Ks, <アームの型>)）
			if arm, ok := b.e.variantArm(u, strip(to), p.m.Classify); ok {
				value = subject + ".(" + b.e.armGoType(b.f, u, arm) + ")"
				if arm.wrapped {
					value += ".Value"
				}
				if arm.literal != nil {
					// リテラルの型のアーム: 包む型は、値を持たない。対象は、そのリテラルの式
					value, lit = b.f.literal(arm.literal, nil), arm.literal
				}
				base = value
			}
		}
	default: // presence と predicate
		e := subject
		inner := strip(from)
		if o, ok := inner.(ir.OptionalType); ok {
			if _, stillOptional := strip(to).(ir.OptionalType); !stillOptional {
				inner = o.Of
				if b.e.isPointer(from) {
					e = "*" + subject
				}
			}
		}
		value = e
		if b.narrowLoops(from, to, by) {
			value = b.narrowConvert(e, inner, to)
			base = value
		} else if !b.sameGo(inner, to) {
			// Go の型が違えば `<絞り込んだ型>(<…>)`（string を Email に）
			// 省略可能を外さない絞り込み（string? を Email? に）は、ポインタの型のまま変える: `(*Email)(<対象>)`（決定 GO_ADR23）
			goTo := b.f.goType(to)
			if strings.HasPrefix(goTo, "*") {
				goTo = "(" + goTo + ")"
			}
			value = goTo + "(" + e + ")"
			base = value
		}
	}
	return value, base, nil
}

// narrowLoops は、型 from の対象を、型 to に絞り込んだ値を作るのに、ループが要るか: presence か predicate の絞り込みで、Go の型が違い、
// 絞り込んだ型が（省略可能を外して）並び（同「絞り込んだ値」の predicate の行。決定 GO_ADR23）。
func (b *bodyGen) narrowLoops(from, to ir.Type, by ir.NarrowBy) bool {
	if by == ir.NarrowVariant || by == ir.NarrowElse || b.sameGo(from, to) {
		return false
	}
	t := strip(to)
	if o, ok := t.(ir.OptionalType); ok {
		t = strip(o.Of)
	}
	_, isArray := t.(ir.ArrayType)
	return isArray
}

// narrowConvert は、型 from の式 expr を、絞り込んだ型 to の値にする: scalar は `<型>(<式>)`、省略可能な scalar は `(*<型>)(<式>)`、
// 並びは、文の前に、要素ごとに変えるループを置く（nil は nil のまま。同「絞り込んだ値」の predicate の行。決定 GO_ADR23）。
// convert の逆の向き（元の型から、それを元にする scalar へ）。
func (b *bodyGen) narrowConvert(expr string, from, to ir.Type) string {
	if b.sameGo(from, to) {
		return expr
	}
	from, to = strip(from), strip(to)
	fopt, fromOpt := from.(ir.OptionalType)
	topt, toOpt := to.(ir.OptionalType)
	switch {
	case fromOpt && toOpt:
		if golang.IsNillable(fopt.Of, b.e.p) {
			return b.narrowConvert(expr, fopt.Of, topt.Of)
		}
		return "(" + b.f.goType(to) + ")(" + expr + ")"
	case fromOpt:
		if !golang.IsNillable(fopt.Of, b.e.p) {
			expr = "*" + expr
		}
		return b.narrowConvert(expr, fopt.Of, to)
	}
	if ta, ok := to.(ir.ArrayType); ok {
		if fa, ok := from.(ir.ArrayType); ok {
			src := b.simple(expr)
			return b.convertEach(src, to, "len("+src+")", func(dst, src, idx, el string) {
				b.line(dst + "[" + idx + "] = " + b.narrowConvert(el, fa.Of, ta.Of))
			})
		}
	}
	return b.f.goType(to) + "(" + expr + ")"
}

// armStates は、アームの本体が読む状態（match が読んだ値を使うものを除く）。
func armStates(a *ir.MatchArm) []string {
	var states []string
	switch body := a.Body.(type) {
	case ir.CallExpr:
		statesOfCall(&body.Call, &states)
	case ir.AtomExpr:
		statesOfAtom(body.Atom, &states)
	case ir.ThrowBody:
		for _, arg := range body.Args {
			statesOfAtom(arg.Value, &states)
		}
	}
	return states
}

// armType は、アームの本体の型（main/spec/types.hozo「match の型」の 1）: 値のある呼び出し（op か read）はその戻り値、名前の Atom は
// その型（そのアームの絞り込みを掛けた後）、リテラルはその型。それ以外（返らない、値がない、none、レコードリテラル）は nil。
func (b *bodyGen) armType(p *matchPlan, a *ir.MatchArm) ir.Type {
	var body any = a.Body
	if blk, ok := a.Body.(ir.BlockBody); ok {
		// ブロックは、値の式の型（呼び出しか、値）
		body = blk.Value
	}
	switch body := body.(type) {
	case ir.CallExpr:
		switch callee := body.Call.Callee.(type) {
		case ir.OpCallee:
			if o := b.e.op(callee.Op); o != nil && o.Returns != nil && !ir.IsNever(o.Returns) {
				return o.Returns
			}
		case ir.ReadCallee:
			if r := b.e.read(callee.Read); r != nil {
				return r.Returns
			}
		}
	case ir.AtomExpr:
		saved := b.overrides
		for _, n := range a.Narrowed {
			if n.State != nil {
				b.overrides = append(b.overrides, override{state: ir.Val(n.State), typ: n.Type})
			} else if p.hasKey {
				b.overrides = append(b.overrides, override{name: p.key.name, state: p.key.state, path: p.key.path, typ: n.Type})
			}
		}
		t := b.atomType(body.Atom)
		b.overrides = saved
		return t
	}
	return nil
}

// matchType は、`const x = match …` の match の型（main/spec/types.hozo「match の型」）。
func (b *bodyGen) matchType(p *matchPlan) ir.Type {
	var typed, literals []ir.Type
	hasNone := false
	for i := range p.m.Arms {
		a := &p.m.Arms[i]
		if _, none := a.Body.(ir.NoneBody); none {
			hasNone = true
			continue
		}
		var body any = a.Body
		if blk, ok := a.Body.(ir.BlockBody); ok {
			body = blk.Value
		}
		if ae, ok := body.(ir.AtomExpr); ok {
			switch ae.Atom.(type) {
			case ir.NoneAtom:
				hasNone = true
				continue
			case ir.LiteralAtom:
				literals = append(literals, b.armType(p, a))
				continue
			}
		}
		if t := b.armType(p, a); t != nil {
			typed = append(typed, t)
		}
	}
	var t ir.Type
	for _, cand := range typed { // 型の決まった本体のうち、ほかのすべてが渡せる型（アームの順で最初のもの）
		ok := true
		for _, other := range typed {
			ok = ok && b.e.assignable(other, cand)
		}
		if ok {
			t = cand
			break
		}
	}
	if t == nil { // そういう型がなければ、絞り込みを捨てた型で、同じことをする（main/spec/types.hozo「match の型」の 5.1）
		for _, cand := range typed {
			ok := true
			for _, other := range typed {
				ok = ok && b.e.assignable(strip(other), strip(cand))
			}
			if ok {
				t = strip(cand)
				break
			}
		}
	}
	if t == nil && len(typed) > 0 {
		t = typed[0]
	}
	if t == nil && len(literals) > 0 {
		t = literals[0]
	}
	if t == nil {
		return nil
	}
	if hasNone {
		return ir.Optional(t)
	}
	return t
}

// armBody は、アームの本体を書く（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「アームの本体」の表）。x は、`const x = match` の変数（その型は t）。
func (b *bodyGen) armBody(p *matchPlan, a *ir.MatchArm, mode matchMode, x string, t ir.Type) {
	if b.armEntered(a, a.Body, mode, x) {
		return
	}
	switch body := a.Body.(type) {
	case ir.BlockBody:
		// ブロック: 文を「文」の表のまま書き、値の式を、呼び出しか値の本体と同じに書く（値がなければ、文だけ）。
		// val が読まれるかの判定（markUnused）には、値の式も、後ろの文として含める
		all := body.Statements
		if body.Value != nil {
			all = append(append([]ir.Statement(nil), body.Statements...), ir.ArmValueStmt{Expr: body.Value, Span: a.Span})
		}
		for i, st := range body.Statements {
			b.stmt(st, all[i+1:])
		}
		if body.Value == nil || mode == modeStmt {
			return
		}
		var states []string
		switch v := body.Value.(type) {
		case ir.CallExpr:
			statesOfCall(&v.Call, &states)
		case ir.AtomExpr:
			statesOfAtom(v.Atom, &states)
		case ir.MatchExpr:
			switch mode {
			case modeReturn:
				b.match(&v.Match, modeReturn, "", nil, nil)
			case modeConst:
				if b.matchNever(&v.Match) {
					// どのアームも「返らない」match は、値を持たない: x に入れずに、return match と同じに書く（決定 GO_ADR23。
					// 文の match として書くと、内側のアームのブロックの value が、落ちる）
					b.match(&v.Match, modeReturn, "", nil, nil)
					return
				}
				tmp := b.temp()
				b.matchInto(&v.Match, tmp, t)
				b.line(x + " = " + tmp)
			}
			return
		}
		b.read(states, nil)
		if b.armEntered(a, body.Value, mode, x) {
			return
		}
		b.armValue(body.Value, mode, x, t)
	default:
		b.armValue(a.Body, mode, x, t)
	}
}

// matchNever は、match m の、どのアームも「返らない」か: throw、never を返す op の呼び出し、「返らない」ブロック（`BlockBody.never`）。
func (b *bodyGen) matchNever(m *ir.Match) bool {
	for i := range m.Arms {
		switch body := m.Arms[i].Body.(type) {
		case ir.ThrowBody:
		case ir.BlockBody:
			if !body.Never {
				return false
			}
		case ir.CallExpr:
			if tg, ok := b.targetOf(&body.Call); !ok || !tg.never {
				return false
			}
		default:
			return false
		}
	}
	return true
}

// armEntered は、受ける側の型が union の match（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「値」）で、アームの値（本体か、
// ブロックの値の式）を、アームの arm で入れる。入れたら真。arm がないか、値が呼び出しか値でなければ、何も書かずに偽。
func (b *bodyGen) armEntered(a *ir.MatchArm, value any, mode matchMode, x string) bool {
	if a.Arm == nil || (mode != modeReturn && mode != modeConst) {
		return false
	}
	switch v := value.(type) {
	case ir.CallExpr:
		if tg, ok := b.targetOf(&v.Call); ok && !tg.never {
			b.assignOrReturn(mode, x, b.entered(ir.CallExpr{Call: v.Call}, a.Arm))
			return true
		}
	case ir.AtomExpr:
		b.assignOrReturn(mode, x, b.placed(v.Atom, nil, a.Arm, nil, nil))
		return true
	}
	return false
}

// armValue は、アームの本体のうち、ブロックでないもの（呼び出し、値、none、throw）か、ブロックの値の式（呼び出しか値）を書く。
func (b *bodyGen) armValue(body any, mode matchMode, x string, t ir.Type) {
	switch body := body.(type) {
	case ir.CallExpr:
		ci := b.call(&body.Call)
		switch {
		case ci.never:
			b.returnNever(ci)
		case mode == modeReturn:
			b.returnCall(ci)
		case mode == modeConst:
			if ci.ret == nil {
				b.callStmt(ci)
				return
			}
			v := b.temp()
			b.line(v + ", err := " + ci.expr)
			b.fail()
			b.line(x + " = " + b.convert(v, ci.ret, t))
		default:
			b.callStmt(ci)
		}
	case ir.AtomExpr:
		switch mode {
		case modeReturn:
			expr, _ := b.atom(body.Atom, b.ret)
			b.returnValue(expr)
		case modeConst:
			if _, none := body.Atom.(ir.NoneAtom); none {
				return
			}
			expr, _ := b.atom(body.Atom, t)
			b.line(x + " = " + expr)
		}
	case ir.NoneBody:
		if mode == modeReturn {
			b.returnValue("nil")
		}
	case ir.ThrowBody:
		b.returnErr(b.throwValue(&body))
	}
}

// branch は、アーム一つを、枝（if の枝、後ろに続く部分、else の枝、switch の節）の中身として書き、そのテキストを返す。
// withComment なら、頭に、ケースの名前のコメントを書く（switch の節には書かない）。中身がなければ ""。
func (b *bodyGen) branch(p *matchPlan, a *ir.MatchArm, mode matchMode, x string, t ir.Type, withComment bool) (text string, terminated bool) {
	saved, savedOverrides := b.buf, b.overrides
	b.buf = &strings.Builder{}
	b.push()
	// アームの本体だけが使う状態は、そのアームの枝の中で読む。match が読んだ値を使う状態は、アームの中の、どの文でも、読み直さない
	savedPinned := b.pinned
	b.pinned = map[string]bool{}
	for s := range savedPinned {
		b.pinned[s] = true
	}
	if p.subjectState != "" {
		b.pinned[p.subjectState] = true
	}
	states := armStates(a)
	// 絞り込んだ状態（述語で決まる状態の分類。アームが使うものだけ）は、枝の頭で、先に、一つずつ読む。checkAt は、その状態の
	// 確かめの文を置く所（その Get の、すぐ後ろ。決定 LANG_ADR102: アームの本体だけが使う状態を読むより前）
	checkAt := map[string]int{}
	for _, n := range a.Narrowed {
		if s := ir.Val(n.State); s != "" && !b.pinned[s] && (slices.Contains(states, s) || usesState(reflect.ValueOf(a.Body), s)) {
			b.read([]string{s}, nil)
			b.pinned[s] = true
			checkAt[s] = b.buf.Len()
		}
	}
	b.read(states, nil)
	narrowed := b.narrow(p, a)
	b.terminated = false
	b.armBody(p, a, mode, x, t)
	terminated = b.terminated
	// 本体が、絞り込んだ対象を使ったアームは、頭に、述語の食い違いを止める文を置く（決定 GO_ADR23）: 対象が状態なら、その Get の
	// 後ろ。そのほか（引数や val の値と、match の前に読んだ状態）は、枝の、最初の文。後ろから差し込む（前の位置が、ずれない）
	arm := b.overrides[len(savedOverrides):]
	for i := len(arm) - 1; i >= 0; i-- {
		ov := arm[i]
		if ov.check == "" || !*ov.used {
			continue
		}
		at := checkAt[ov.state] // なければ 0
		body := b.buf.String()
		b.buf = &strings.Builder{}
		b.buf.WriteString(body[:at] + strings.Repeat("\t", b.depth) + b.f.im.Add(runtimePath, "runtime") + "." + ov.check + "\n" + body[at:])
	}
	b.pop()
	text = b.buf.String()
	b.buf, b.overrides, b.pinned = saved, savedOverrides, savedPinned
	if text != "" && withComment {
		head := armCasesText(a)
		if narrowed != "" {
			head += ": " + narrowed
		}
		text = strings.Repeat("\t", b.depth) + "// " + head + "\n" + text
	}
	return text, terminated
}

// usesState は、値 v（アームの本体）の中に、状態 fqn を名前で読む Atom があるか。
func usesState(v reflect.Value, fqn string) bool {
	switch v.Kind() {
	case reflect.Interface, reflect.Pointer:
		return !v.IsNil() && usesState(v.Elem(), fqn)
	case reflect.Slice, reflect.Array:
		for i := 0; i < v.Len(); i++ {
			if usesState(v.Index(i), fqn) {
				return true
			}
		}
	case reflect.Struct:
		if a, ok := v.Interface().(ir.StateAtom); ok {
			return a.State == fqn
		}
		for i := 0; i < v.NumField(); i++ {
			if v.Type().Field(i).IsExported() && usesState(v.Field(i), fqn) {
				return true
			}
		}
	}
	return false
}

// armFor は、ケース name を受けるアーム（MatchArm.cases。else のアームも、受けるケースを cases に持つ）。なければ nil。
func armFor(m *ir.Match, name string) *ir.MatchArm {
	for i := range m.Arms {
		for _, c := range m.Arms[i].Cases {
			if c == name {
				return &m.Arms[i]
			}
		}
	}
	return nil
}

// classificationError は、分類の誤りの値（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「分類の誤りの枝」「switch の形」）。
func (b *bodyGen) classificationError(classify string) string {
	return "&" + b.f.im.Add(runtimePath, "runtime") + ".ClassificationError{Classify: " + strconv.Quote(classify) + "}"
}

// errorBranch は、分類の誤りの枝（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「分類の誤りの枝」）の中身のテキスト:
// `return <零値>, &runtime.ClassificationError{Classify: "<分類の FQN>"}` の一行。枝の頭のコメントは書かない。
func (b *bodyGen) errorBranch(classify string) string {
	saved, terminated := b.buf, b.terminated
	b.buf = &strings.Builder{}
	b.returnErr(b.classificationError(classify))
	text := b.buf.String()
	b.buf, b.terminated = saved, terminated
	return text
}

// match は match を書く（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」）: 分類の種類ごとの分け方と、使われ方ごとのアームの本体の組み合わせ。
//
// mode が modeConst（val x = match）なら、分ける前に `var x <型>` を置く。modeAssign（x = match）なら、置かない
// （空の宣言の所に、もう、ある）。typ は、val の型（書いた型か、解決した型）。nil なら、match の型。
func (b *bodyGen) match(m *ir.Match, mode matchMode, bindName string, typ ir.Type, rest []ir.Statement) {
	if cs, caught := m.Subject.(ir.CaughtSubject); caught {
		// 受けた例外の match（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「例外を受ける文」）
		x := ""
		if mode == modeConst || mode == modeAssign {
			if typ == nil {
				b.e.errorf(codeInternal, b.op.Name, "op %s の配線の `val %s = match` の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name, bindName)
				return
			}
			if mode == modeAssign {
				l, _ := b.lookupVar(bindName)
				x = l.expr
			} else {
				x = golang.LocalName(bindName, b.e.reserved)
				b.taken[x] = true
			}
		}
		b.line("// match (" + cs.Name + " by " + m.Classify + ")")
		inner := mode
		if mode == modeConst {
			b.line("var " + x + " " + b.f.goType(typ))
		}
		if mode == modeAssign {
			inner = modeConst
		}
		b.caughtSwitch(m, cs, inner, x, typ)
		if mode == modeConst {
			b.scopes[len(b.scopes)-1].vars[bindName] = local{expr: x, typ: typ}
			b.markUnused(x, bindName, rest)
		}
		return
	}
	p := b.plan(m)
	if p == nil {
		return
	}
	x := ""
	t := typ
	if mode == modeConst || mode == modeAssign {
		if t == nil {
			t = b.matchType(p)
		}
		if t == nil {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線の `val %s = match` の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name, bindName)
			return
		}
		if mode == modeAssign {
			l, _ := b.lookupVar(bindName)
			x = l.expr
		} else {
			x = golang.LocalName(bindName, b.e.reserved)
			b.taken[x] = true
		}
	}
	b.matchHead(m)
	if mode == modeConst {
		b.line("var " + x + " " + b.f.goType(t))
	}
	inner := mode
	if mode == modeAssign {
		inner = modeConst // アームの本体は、val x = match と同じ（x に入れる）
	}
	switch p.form {
	case "nil", "len", "bool":
		b.matchIf(p, inner, x, t)
	case "optbool":
		b.matchThree(p, inner, x, t)
	default:
		b.matchSwitch(p, inner, x, t)
	}
	if mode == modeConst {
		b.scopes[len(b.scopes)-1].vars[bindName] = local{expr: x, typ: t}
		b.markUnused(x, bindName, rest)
	}
}

// matchHead は、分ける前の一行: `// match (<対象> by <分類>)`。
func (b *bodyGen) matchHead(m *ir.Match) {
	if a := m.SubjectAtom(); a != nil {
		b.line("// match (" + subjectText(a) + " by " + m.Classify + ")")
	} else {
		b.line("// match (by " + m.Classify + ")")
	}
}

// matchInto は、match の値を、新しい変数 v（型 typ。nil なら match の型）に受ける: `val v = match` と同じ形。
func (b *bodyGen) matchInto(m *ir.Match, v string, typ ir.Type) {
	if cs, caught := m.Subject.(ir.CaughtSubject); caught {
		if typ == nil {
			b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、集める match の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name)
			return
		}
		b.line("// match (" + cs.Name + " by " + m.Classify + ")")
		b.line("var " + v + " " + b.f.goType(typ))
		b.caughtSwitch(m, cs, modeConst, v, typ)
		return
	}
	p := b.plan(m)
	if p == nil {
		return
	}
	t := typ
	if t == nil {
		t = b.matchType(p)
	}
	if t == nil {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の、集める match の型が決まらない（検査を通った IR には来ないはずの形）", b.op.Name)
		return
	}
	b.matchHead(m)
	b.line("var " + v + " " + b.f.goType(t))
	switch p.form {
	case "nil", "len", "bool":
		b.matchIf(p, modeConst, v, t)
	case "optbool":
		b.matchThree(p, modeConst, v, t)
	default:
		b.matchSwitch(p, modeConst, v, t)
	}
}

// matchIf は、二つに分ける形（`if`）。アームを書いた順によらず、値のある場合を if の枝にする。
func (b *bodyGen) matchIf(p *matchPlan, mode matchMode, x string, t ir.Type) {
	m := p.m
	// 標準の分類のケース名は、形ごとに違う（list は HasItems / Empty、nullable は Some / None）
	valueCase, otherCase := ir.CaseHasItems, ir.CaseEmpty
	if m.Classify == ir.ClassifyNullable {
		valueCase, otherCase = ir.CaseSome, ir.CaseNone
	}
	if p.classify != nil {
		// presence の分類は、型を書いたケースが一つだけ。もう一方は、残りのケース（対象 as else）。残りのケースがなければ、
		// もう一方は、どのケースでもない（分類の誤りの枝）
		valueCase, otherCase = "", ""
		for _, cs := range p.classify.Cases {
			// もう一方は、ない側のケース（対象 as else か、対象 as none。Classify.absent）
			if cs.IsElse() || cs.Name == ir.Val(p.classify.Absent) {
				otherCase = cs.Name
			} else {
				valueCase = cs.Name
			}
		}
	}
	if p.form == "bool" {
		// literal の分類: if の枝は、真の側のケース（as true のケース。なければ、残りのケース）。もう一方は、偽の側のケース
		// （as false のケース。なければ、残りのケース）。ケースのない側は、分類の誤りの枝
		valueCase, otherCase = "", ""
		rest := ""
		for _, cs := range p.classify.Cases {
			switch lit := literalOf(cs); {
			case cs.IsElse():
				rest = cs.Name
			case lit != nil && *lit:
				valueCase = cs.Name
			case lit != nil:
				otherCase = cs.Name
			}
		}
		if valueCase == "" {
			valueCase = rest
		}
		if otherCase == "" {
			otherCase = rest
		}
	}
	var valueArm, otherArm *ir.MatchArm
	if valueCase != "" {
		valueArm = armFor(m, valueCase)
	}
	if otherCase != "" {
		otherArm = armFor(m, otherCase)
	}
	if (valueArm == nil && (p.form != "bool" || valueCase != "")) || (otherCase != "" && otherArm == nil) || (valueArm == nil && otherArm == nil) {
		b.e.errorf(codeInternal, b.op.Name, "op %s の配線の match（%s）のアームが、すべてのケースを尽くしていない（検査を通った IR には来ないはずの形）", b.op.Name, m.Classify)
		return
	}
	cond, neg := p.subject+" != nil", p.subject+" == nil"
	if p.form == "len" {
		cond, neg = "len("+p.subject+") != 0", "len("+p.subject+") == 0"
	}
	if p.form == "bool" {
		cond, neg = p.subject, "!"+p.subject
	}
	if valueArm == otherArm {
		// 一つのアームが両方のケースを受けていれば、分けずに、そのアームの本体だけを書く
		text, terminated := b.branch(p, valueArm, mode, x, t, false)
		if text == "" && p.freshState {
			b.line("_ = " + p.subject)
		}
		b.buf.WriteString(text)
		b.terminated = terminated
		return
	}
	// otherBranch は、もう一方の枝: そのケースのアームか、ケースがなければ、分類の誤りの枝
	otherBranch := func() (string, bool) {
		if otherArm == nil {
			return b.errorBranch(m.Classify), true
		}
		return b.branch(p, otherArm, mode, x, t, true)
	}
	// valueBranch は、if の枝: そのケースのアームか、ケースがなければ（literal の分類の、真の側だけ）、分類の誤りの枝
	valueBranch := func() (string, bool) {
		if valueArm == nil {
			return b.errorBranch(m.Classify), true
		}
		return b.branch(p, valueArm, mode, x, t, true)
	}
	if mode == modeReturn {
		// else を書かず、もう一方をそのまま後ろに続ける（どの枝も return で終わる）
		b.depth++
		value, _ := valueBranch()
		b.depth--
		b.line("if " + cond + " {")
		b.buf.WriteString(value)
		b.line("}")
		other, _ := otherBranch()
		b.buf.WriteString(other)
		b.terminated = true
		return
	}
	b.depth++
	value, valueEnds := valueBranch()
	other, otherEnds := otherBranch()
	b.depth--
	switch {
	case value != "" && other != "":
		b.line("if " + cond + " {")
		b.buf.WriteString(value)
		b.line("} else {")
		b.buf.WriteString(other)
		b.line("}")
		b.terminated = valueEnds && otherEnds
	case value != "":
		b.line("if " + cond + " {")
		b.buf.WriteString(value)
		b.line("}")
	case other != "":
		// if の枝がなければ、条件を逆にする
		b.line("if " + neg + " {")
		b.buf.WriteString(other)
		b.line("}")
	case p.freshState:
		b.line("_ = " + p.subject)
	}
}

// matchThree は、三つに分ける形（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「match」の「三つに分ける形」。literal の分類で、対象の型が boolean?）:
// 式のない switch。三つの側（真、偽、値がない）を、この順に見て、同じアームが受ける側（ケースのない側どうしは、分類の誤りの枝）を、
// 一つの節にまとめる。最後の節は default:。
func (b *bodyGen) matchThree(p *matchPlan, mode matchMode, x string, t ir.Type) {
	m, c := p.m, p.classify
	// 側ごとのケース: 真は as true、偽は as false。どちらも、なければ、残りのケース。値がない側は、残りのケース
	var trueCase, falseCase, rest string
	for _, cs := range c.Cases {
		switch lit := literalOf(cs); {
		case cs.IsElse():
			rest = cs.Name
		case lit != nil && *lit:
			trueCase = cs.Name
		case lit != nil:
			falseCase = cs.Name
		}
	}
	if trueCase == "" {
		trueCase = rest
	}
	if falseCase == "" {
		falseCase = rest
	}
	// group は、節一つ: アーム（nil なら、分類の誤りの枝）と、まとめた側（0: 真、1: 偽、2: 値がない）
	type group struct {
		arm   *ir.MatchArm
		sides [3]bool
	}
	var groups []*group
	for side, name := range []string{trueCase, falseCase, rest} {
		var arm *ir.MatchArm
		if name != "" {
			if arm = armFor(m, name); arm == nil {
				b.e.errorf(codeInternal, b.op.Name, "op %s の配線の match（%s）のアームが、すべてのケースを尽くしていない（検査を通った IR には来ないはずの形）", b.op.Name, m.Classify)
				return
			}
		}
		var g *group
		for _, have := range groups {
			if have.arm == arm {
				g = have
			}
		}
		if g == nil {
			g = &group{arm: arm}
			groups = append(groups, g)
		}
		g.sides[side] = true
	}
	if len(groups) == 1 && groups[0].arm != nil {
		// 三つの側を、一つのアームが受けていれば、分けずに、そのアームの本体だけを書く
		text, terminated := b.branch(p, groups[0].arm, mode, x, t, false)
		if text == "" && p.freshState {
			b.line("_ = " + p.subject)
		}
		b.buf.WriteString(text)
		b.terminated = terminated
		return
	}
	s := p.subject
	b.line("switch {")
	allEnd := true
	for i, g := range groups {
		switch {
		case i == len(groups)-1:
			b.line("default:")
		case g.sides == [3]bool{true, false, false}:
			b.line("case " + s + " != nil && *" + s + ":")
		case g.sides == [3]bool{false, true, false}:
			b.line("case " + s + " != nil && !*" + s + ":")
		case g.sides == [3]bool{true, true, false}:
			b.line("case " + s + " != nil:")
		default: // 真と、値がない（最後でない節が持ちうる組は、この四つだけ）
			b.line("case " + s + " == nil || *" + s + ":")
		}
		b.depth++
		if g.arm == nil {
			b.buf.WriteString(b.errorBranch(m.Classify))
		} else {
			text, ends := b.branch(p, g.arm, mode, x, t, true)
			b.buf.WriteString(text)
			allEnd = allEnd && ends
		}
		b.depth--
	}
	b.line("}")
	b.terminated = mode == modeReturn || allEnd
}

// literalOf は、ケース cs の、literal の絞り込みの as に書いた、真偽の値。そういう as を持たなければ nil。
func literalOf(cs ir.ClassifyCase) *bool {
	for _, as := range cs.As {
		if lt, ok := as.Type.(ir.LiteralType); ok && as.By == ir.NarrowLiteral {
			if v, isBool := lt.Literal.(ir.BooleanLiteral); isBool {
				return &v.Value
			}
		}
	}
	return nil
}

// matchSwitch は `switch` の形: アームごとに case を一つ。並びは、アームが受ける最初のケースの、分類の宣言での順。
// else のアームも、受けるケース（MatchArm.cases）を並べた case になる（Go の default: は使わない）。
// 型の switch は、いつも最後に default: の節（分類の誤りの枝）を持つ。
func (b *bodyGen) matchSwitch(p *matchPlan, mode matchMode, x string, t ir.Type) {
	e, m, c := b.e, p.m, p.classify
	order := map[string]int{}
	for i, cs := range c.Cases {
		order[cs.Name] = i
	}
	arms := make([]*ir.MatchArm, len(m.Arms))
	for i := range m.Arms {
		arms[i] = &m.Arms[i]
	}
	rank := func(a *ir.MatchArm) int {
		if len(a.Cases) == 0 {
			return len(c.Cases)
		}
		return order[a.Cases[0]]
	}
	sort.SliceStable(arms, func(i, j int) bool { return rank(arms[i]) < rank(arms[j]) })

	qualifier := b.f.im.Qualifier(e.declNS[c.Name])
	name := e.typeName(c.Name)
	switch p.form {
	case "type":
		b.line("switch " + p.subject + ".(type) {")
	case "value":
		k := b.kind()
		// 判定関数に渡す対象は、分類の対象の型にそろえる（絞り込んだ対象を、絞り込む前の型の分類で分けるとき。決定 GO_ADR23）
		subject := b.convert(p.subject, p.subjectType, c.SubjectType())
		b.line(k + ", err := " + qualifier + "Classify" + name + "(ctx, o." + e.fields.classify[c.Name] + ", " + subject + ")")
		b.fail()
		b.line("switch " + k + " {")
	case "state":
		k := b.kind()
		b.line(k + ", err := Classify" + name + "(ctx, o." + e.units[c.Name].Param + ")")
		b.fail()
		b.line("switch " + k + " {")
	}
	allEnd := true
	for _, a := range arms {
		if p.form == "type" {
			var types []string
			seen := map[string]bool{}
			add := func(typ string) {
				if !seen[typ] {
					seen[typ] = true
					types = append(types, typ)
				}
			}
			u := e.unionOf(p.subjectType)
			for _, k := range a.Cases {
				cs := c.Case(k)
				if u == nil || cs == nil || len(cs.As) == 0 {
					continue
				}
				if cs.IsElse() {
					// 残りのケース: 残りのアームの Go の型を、union の宣言の順に並べる
					for _, arm := range e.remainingArms(u, c) {
						add(e.armGoType(b.f, u, arm))
					}
					continue
				}
				if arm, ok := e.variantArm(u, cs.As[0].Type, c.Name); ok {
					add(e.armGoType(b.f, u, arm))
				}
			}
			b.line("case " + strings.Join(types, ", ") + ":")
		} else {
			var consts []string
			for _, k := range a.Cases {
				consts = append(consts, qualifier+golang.CaseConst(name, k))
			}
			b.line("case " + strings.Join(consts, ", ") + ":")
		}
		b.depth++
		text, ends := b.branch(p, a, mode, x, t, false)
		b.depth--
		b.buf.WriteString(text)
		allEnd = allEnd && ends
	}
	if p.form == "type" {
		// 型の switch の最後の節は、いつも、分類の誤りの枝: どのケースも as に書かなかった型のアームの値と、union の値が
		// ない（nil）とき
		b.line("default:")
		b.depth++
		b.buf.WriteString(b.errorBranch(c.Name))
		b.depth--
		b.line("}")
		b.terminated = mode == modeReturn || allEnd
		return
	}
	b.line("}")
	// 述語で決まる分類の switch は default: の節を持たない。どの節も関数を抜けるなら、後ろに
	// `return <零値>, &runtime.ClassificationError{…}` を置く（判定関数が先に同じ誤りを返すので、ここには来ない。Go が、
	// 関数の終わりの return を求めるため）
	if mode == modeReturn || allEnd {
		b.returnErr(b.classificationError(c.Name))
	}
}

// pathType は、型 t の値から、フィールドのパス path を辿った型。途中が省略可能な model なら、それより先は省略可能。
func (e *emitter) pathType(t ir.Type, path []string) ir.Type {
	for _, p := range path {
		optional := false
		inner := strip(t)
		if o, ok := inner.(ir.OptionalType); ok {
			optional, inner = true, strip(o.Of)
		}
		m := e.modelOf(inner)
		if m == nil {
			return nil
		}
		fd := fieldOf(m, p)
		if fd == nil {
			return nil
		}
		t = fd.Type
		if optional {
			if _, already := t.(ir.OptionalType); !already {
				t = ir.Optional(t)
			}
		}
	}
	return t
}

// ambientType は ambient fqn の値から、パス path を辿った型。
func (e *emitter) ambientType(fqn string, path []string) ir.Type {
	am, ok := ir.As[ir.Ambient](e.lookup(fqn))
	if !ok {
		return nil
	}
	return e.pathType(am.Type, path)
}

// caughtType は受けた例外の値 e.f の型（plugins/language/spec/ir-spec.hozo「配線」の Atom kind "caught"）: でありうる例外のどれもが、
// 形に、等しい型で持つ（検査が確かめている）ので、最初の例外の形から辿る。形と本体を省いた例外の形は、引数。
func (e *emitter) caughtType(x ir.CaughtAtom) ir.Type {
	if len(x.Exceptions) == 0 || len(x.Path) == 0 {
		return nil
	}
	exc, ok := ir.As[ir.Exception](e.lookup(x.Exceptions[0]))
	if !ok {
		return nil
	}
	var first ir.Type
	if exc.Shape != nil {
		first = e.pathType(ir.Ref(*exc.Shape), x.Path[:1])
	} else {
		for _, p := range exc.Params {
			if p.Name == x.Path[0] {
				first = p.Type
			}
		}
	}
	if first == nil {
		return nil
	}
	return e.pathType(first, x.Path[1:])
}

// assignOrReturn は、match のアームの値 expr を、return するか（modeReturn）、x に入れる（modeConst）。
func (b *bodyGen) assignOrReturn(mode matchMode, x, expr string) {
	if mode == modeReturn {
		b.returnValue(expr)
		return
	}
	b.line(x + " = " + expr)
}
