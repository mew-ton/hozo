// Package ast は .hozo の構文木。main/spec/grammar.hozo の非終端記号ごとに一つの構造体を持ち、
// すべての節はバイトの範囲（source.Span）を持つ。DocComment は付いた先の節が持つ。
//
// 構文木は表面の形をそのまま持ち、名前の解決や正規化はしない（plugins/language/spec/ir-spec.hozo が持ち主）。
package ast

import "github.com/mew-ton/hozo/main/internal/source"

// Node は構文木のすべての節。
type Node interface {
	// NodeSpan は節の範囲。
	NodeSpan() source.Span
}

// Ident は識別子（main/spec/grammar.hozo「識別子」）。フィールド名の位置（Field.Name、Override.Name、
// RecordField.Name、NameAtom.Name の二つ目以降の要素）では FieldName で、Name が予約語のこともある。
type Ident struct {
	Span source.Span
	Name string
}

// NodeSpan は Node の実装。
func (n *Ident) NodeSpan() source.Span { return n.Span }

// QualifiedName は "." でつないだ識別子（main/spec/grammar.hozo「識別子」）。Segments は一つ以上。
type QualifiedName struct {
	Span     source.Span
	Segments []Ident
}

// NodeSpan は Node の実装。
func (n *QualifiedName) NodeSpan() source.Span { return n.Span }

// String は "." でつないだ名前を返す。
func (n *QualifiedName) String() string {
	s := ""
	for i, seg := range n.Segments {
		if i > 0 {
			s += "."
		}
		s += seg.Name
	}
	return s
}

// Last は最後の識別子。
func (n *QualifiedName) Last() Ident { return n.Segments[len(n.Segments)-1] }

// DocComment はドキュメンテーションコメント（main/spec/grammar.hozo「ドキュメンテーションコメント」）。
type DocComment struct {
	Span source.Span
	// Raw は /** と */ を除いた中身。
	Raw string
	// Body は本文。各行の先頭の空白と * とその後ろの空白一つを落とし、改行でつないだもの。
	// タグの行は含まない。前後の空行は落とす。
	Body string
	// Tags は @param / @throws / @see の行と、デコレータのタグ（DocApply）の行。
	Tags []DocTag
}

// NodeSpan は Node の実装。
func (n *DocComment) NodeSpan() source.Span { return n.Span }

// DocTagKind はタグの種類。
type DocTagKind int

const (
	// DocParam は @param 名前 説明。
	DocParam DocTagKind = iota
	// DocThrows は @throws 例外 説明。
	DocThrows
	// DocSee は @see 名前。
	DocSee
	// DocApply は、デコレータのタグ（@接頭語.名前 文章）。Name は DecoratorRef、Text は文章。
	DocApply
)

// String はタグの名前（"@param" など）。
func (k DocTagKind) String() string {
	switch k {
	case DocParam:
		return "@param"
	case DocThrows:
		return "@throws"
	case DocSee:
		return "@see"
	case DocApply:
		return "@<デコレータ>"
	}
	return "@?"
}

// DocTag はタグの行。
type DocTag struct {
	Span source.Span
	Kind DocTagKind
	// Name は @param の引数名、@throws の例外、@see の名前。
	Name QualifiedName
	// Text は説明。@see と、説明を省いたときは空。
	Text string
}

// NodeSpan は Node の実装。
func (n *DocTag) NodeSpan() source.Span { return n.Span }

// LiteralKind はリテラルの種類。
type LiteralKind int

const (
	// StringLit は文字列。
	StringLit LiteralKind = iota
	// IntLit は整数。
	IntLit
	// FloatLit は小数。
	FloatLit
	// BoolLit は true / false。
	BoolLit
	// DurationLit は期間。
	DurationLit
)

// Literal はリテラル（main/spec/grammar.hozo「リテラル」）。Kind に応じた一つの値のフィールドだけが意味を持つ。
type Literal struct {
	Span source.Span
	Kind LiteralKind
	// Raw は元の字句。
	Raw string
	// Str はエスケープを戻した文字列（StringLit）。
	Str string
	// Int は整数の値（IntLit）。
	Int int64
	// Float は小数の値（FloatLit）。
	Float float64
	// Bool は真偽の値（BoolLit）。
	Bool bool
	// Duration はナノ秒で表した期間（DurationLit）。
	Duration int64
}

// NodeSpan は Node の実装。
func (n *Literal) NodeSpan() source.Span { return n.Span }

func (n *Literal) exprNode()    {}
func (n *Literal) atomNode()    {}
func (n *Literal) armBodyNode() {}

// File は一つの .hozo（main/spec/grammar.hozo「ファイルと宣言」）。
type File struct {
	Span  source.Span
	Decls []Decl
}

// NodeSpan は Node の実装。
func (n *File) NodeSpan() source.Span { return n.Span }

// Decl は宣言（main/spec/grammar.hozo「ファイルと宣言」の Decl）。
// *NamespaceDecl、*BindDecl と、Declaration の各構造体が実装する。
type Decl interface {
	Node
	declNode()
}

// Decorator はデコレータの適用（main/spec/grammar.hozo「デコレータの適用」）。
type Decorator struct {
	Span source.Span
	// Name は DecoratorRef（main/spec/grammar.hozo「識別子」）。最後の要素は予約語のこともある（@db.list、@effects）。
	Name QualifiedName
	// Args は引数。"( )" がなければ nil、"()" なら空でない nil 以外（長さ 0）。
	Args []*Arg
	// FromDoc は、説明のコメントの中の、デコレータのタグから作った適用（main/spec/grammar.hozo「ドキュメンテーションコメント」）。
	// Args は、文章を値に持つ、文字列のリテラル一つ。Span は、タグの行（と、続きの行）。
	FromDoc bool
}

// NodeSpan は Node の実装。
func (n *Decorator) NodeSpan() source.Span { return n.Span }

// Arg はデコレータの引数。
type Arg struct {
	Span source.Span
	// Name は名前で渡すときの名前。位置で渡すときは nil。
	Name  *Ident
	Value *ArgValue
}

// NodeSpan は Node の実装。
func (n *Arg) NodeSpan() source.Span { return n.Span }

// ArgValue は引数の値。IsList なら List（"[ ]"）、そうでなければ Terms（"|" でつないだ一つ以上）。
type ArgValue struct {
	Span   source.Span
	IsList bool
	Terms  []*ArgTerm
	List   []*ArgValue
}

// NodeSpan は Node の実装。
func (n *ArgValue) NodeSpan() source.Span { return n.Span }

// ArgTerm はリテラルか名前。どちらか一方が nil でない。
type ArgTerm struct {
	Span    source.Span
	Literal *Literal
	Name    *QualifiedName
}

// NodeSpan は Node の実装。
func (n *ArgTerm) NodeSpan() source.Span { return n.Span }

// NamespaceDecl は namespace（main/spec/grammar.hozo「ファイルと宣言」）。
type NamespaceDecl struct {
	Span  source.Span
	Doc   *DocComment
	Name  QualifiedName
	Decls []Decl
}

// NodeSpan は Node の実装。
func (n *NamespaceDecl) NodeSpan() source.Span { return n.Span }
func (n *NamespaceDecl) declNode()             {}

// BindDecl は bind（main/spec/grammar.hozo「bind」）。
type BindDecl struct {
	Span   source.Span
	Name   Ident
	Target QualifiedName
	// Deep は "**"（子孫の名前空間も含む）。false なら "*"。
	Deep bool
}

// NodeSpan は Node の実装。
func (n *BindDecl) NodeSpan() source.Span { return n.Span }
func (n *BindDecl) declNode()             {}

// ModelDecl は model（main/spec/grammar.hozo「model」）。
type ModelDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別のプロジェクトに見せる。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	Name       Ident
	// Extends は "extends X" の元の model。なければ nil。
	Extends *QualifiedName
	// Body は "{ }"。
	Body *ModelBody
}

// NodeSpan は Node の実装。
func (n *ModelDecl) NodeSpan() source.Span { return n.Span }
func (n *ModelDecl) declNode()             {}

// ModelBody は "{ Member... }"。model の本体と、その場で書く model（ArmType）。
// メンバーは Field と Override の二つの列に分けて持つ（それぞれ書かれた順）。
type ModelBody struct {
	Span      source.Span
	Fields    []*Field
	Overrides []*Override
	// Index は、インデックスの model のインデックス（`[name: string]: T;`）。ふつうの model なら nil。
	Index *Index
}

// Index は model のインデックス（main/spec/grammar.hozo「model」の Index）: `[<キーの名前>: <キーの型>]: <値の型>;`。
type Index struct {
	Span  source.Span
	Name  Ident
	Key   Type
	Value Type
}

// NodeSpan は Node の実装。
func (n *Index) NodeSpan() source.Span { return n.Span }

// NodeSpan は Node の実装。
func (n *ModelBody) NodeSpan() source.Span { return n.Span }

// Field は model のフィールド。
type Field struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Name は FieldName（予約語も書ける）。
	Name Ident
	Type Type
}

// NodeSpan は Node の実装。
func (n *Field) NodeSpan() source.Span { return n.Span }

// Override は元の model のフィールドに触れるメンバー（main/spec/grammar.hozo「model」の Override）。
// 形は三つ: 型を書かない（Type が nil で Never が false）、型を変える（Type）、なくす（Never）。
type Override struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Name は FieldName（予約語も書ける）。
	Name Ident
	// Type は ":" の後ろの型。書いていないか never なら nil。
	Type Type
	// Never は ": never"（そのフィールドをなくす）。
	Never bool
	// NeverSpan は never の範囲。Never でなければゼロ値。
	NeverSpan source.Span
}

// NodeSpan は Node の実装。
func (n *Override) NodeSpan() source.Span { return n.Span }

// ScalarDecl は scalar（main/spec/grammar.hozo「scalar」）。
type ScalarDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別のプロジェクトに見せる。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	// Ambient は、頭の "ambient"（ambient の型。main/spec/types.hozo「型の種類」の「ambient の型」）。
	Ambient bool
	Name    Ident
	// Base は extends の型。extends を省いた ambient の型では nil。
	Base Type
}

// NodeSpan は Node の実装。
func (n *ScalarDecl) NodeSpan() source.Span { return n.Span }
func (n *ScalarDecl) declNode()             {}

// UnionDecl は union（main/spec/grammar.hozo「union」）。
type UnionDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別のプロジェクトに見せる。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	Name       Ident
	Members    []*UnionMember
}

// NodeSpan は Node の実装。
func (n *UnionDecl) NodeSpan() source.Span { return n.Span }
func (n *UnionDecl) declNode()             {}

// UnionMember はユニオンのメンバー。Arm と Type の組（"Ready: { ... };"）か、
// Target（"server.Unauthorized;"）のどちらか一方。
type UnionMember struct {
	Span   source.Span
	Doc    *DocComment
	Arm    *Ident
	Type   *ArmType
	Target *QualifiedName
}

// NodeSpan は Node の実装。
func (n *UnionMember) NodeSpan() source.Span { return n.Span }

// ArmType はユニオンのアームと例外の値の型。Type か Body のどちらか一方が nil でない。
type ArmType struct {
	Span source.Span
	Type Type
	Body *ModelBody
}

// NodeSpan は Node の実装。
func (n *ArmType) NodeSpan() source.Span { return n.Span }

// StateDecl は state（main/spec/grammar.hozo「state」）。形は型から決まる（main/spec/check.hozo「状態の形」）。
type StateDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Name       Ident
	Type       Type
}

// NodeSpan は Node の実装。
func (n *StateDecl) NodeSpan() source.Span { return n.Span }
func (n *StateDecl) declNode()             {}

// ExceptionDecl は exception（main/spec/grammar.hozo「exception / effect / read」）: "exception 名前 [ ( 引数 ) ]"。
type ExceptionDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別のプロジェクトに見せる。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	Name       Ident
	// Params は例外の作り方の引数。括弧を書かない例外なら空。
	Params []*OpParam
	// Shape と Body は、形（`: T`）と、形の値を作る本体（main/spec/grammar.hozo「exception / effect / read」）。両方あるか、どちらもない（nil）。
	Shape Type
	Body  *Block
}

// AmbientDecl は "ambient Ident : Type ;"（main/spec/grammar.hozo「ambient」）: 名前と型だけで、値は、実装が与える。
type AmbientDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Name       Ident
	Type       Type
}

// NodeSpan は Node の実装。
func (n *AmbientDecl) NodeSpan() source.Span { return n.Span }
func (n *AmbientDecl) declNode()             {}

// NodeSpan は Node の実装。
func (n *ExceptionDecl) NodeSpan() source.Span { return n.Span }
func (n *ExceptionDecl) declNode()             {}

// StateOp は状態への操作（main/spec/grammar.hozo「exception / effect / read」の StateOp）。
type StateOp int

const (
	// Post はレコードが増える。
	Post StateOp = iota
	// Put は値が変わる。
	Put
	// Delete はレコードが減る。
	Delete
)

// String は "post" / "put" / "delete"。
func (s StateOp) String() string {
	switch s {
	case Post:
		return "post"
	case Put:
		return "put"
	case Delete:
		return "delete"
	}
	return "?"
}

// StateOpRef は "状態.操作"（sessions.post）。字句では一つの QualifiedName で、
// 構文解析で最後の要素を StateOp として切り出したもの（main/spec/grammar.hozo「exception / effect / read」）。
type StateOpRef struct {
	Span  source.Span
	State QualifiedName
	Op    StateOp
	// OpSpan は操作の識別子の範囲。
	OpSpan source.Span
}

// NodeSpan は Node の実装。
func (n *StateOpRef) NodeSpan() source.Span { return n.Span }

// EffectDecl は effect（main/spec/grammar.hozo「exception / effect / read」）。宛先は一つだけで、On か Transition のどちらか一方が nil でない。
type EffectDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Implicit は implicit effect fn（決定 LANG_ADR430）。On も Transition も nil。
	Implicit bool
	Name     Ident
	// Params は効果が受け取る値。括弧は必ず書く（引数がなければ空）。
	Params []*OpParam
	// Return は書いた戻り値（main/spec/grammar.hozo「関数の宣言」）。省いていれば nil。効果が返せるのは void だけ（TYPE_REQ17）。
	Return *ReturnType
	// Throws は、この効果が投げる例外（main/spec/grammar.hozo「exception / effect / read」の EffectThrows）。書いていなければ nil。
	// 関係の節は書けないので、Relations は、いつも空。
	Throws *ThrowsClause
	// On は基底の状態の組み込みの効果（"状態.操作"）。遷移なら nil。
	On *StateOpRef
	// Transition は状態の遷移（"X as A -> B"。X は、状態か、状態の分類）。組み込みの効果なら nil。
	Transition *Transition
	// Row は行の遷移（On の後ろの "as …"。main/spec/grammar.hozo「exception / effect / read」の RowClause）。書いていなければ nil。
	Row *RowClause
}

// NodeSpan は Node の実装。
func (n *EffectDecl) NodeSpan() source.Span { return n.Span }
func (n *EffectDecl) declNode()             {}

// ReadDecl は read（main/spec/grammar.hozo「exception / effect / read」）: "read fn 名前 ( 引数 ) : 型 reads 状態"。
// 状態を読むことに名前を付ける。
type ReadDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Implicit は implicit read fn（決定 LANG_ADR430）。On は空。
	Implicit bool
	Name     Ident
	// Params は読むときに受け取る値。括弧は必ず書く（引数がなければ空）。
	Params []*OpParam
	// Return は書いた戻り値（main/spec/grammar.hozo「関数の宣言」）。省いていれば nil。read は値を返す（省いた形、void、never は TYPE_REQ17）。
	Return *ReturnType
	// Result は結果の型（Return.Type）。省いた形、void、never なら nil。
	Result Type
	// On は読む基底の状態の名前。
	On QualifiedName
}

// NodeSpan は Node の実装。
func (n *ReadDecl) NodeSpan() source.Span { return n.Span }
func (n *ReadDecl) declNode()             {}

// Transition は状態の遷移 "QualifiedName as CaseSet -> CaseSet"（main/spec/grammar.hozo「exception / effect / read」）。
// Of は状態を対象にした classify か、組み込みの分類を持つ基底の状態。
type Transition struct {
	Span source.Span
	Of   QualifiedName
	From *CaseSet
	To   *CaseSet
}

// NodeSpan は Node の実装。
func (n *Transition) NodeSpan() source.Span { return n.Span }

// CaseSet は遷移の前か後のケースの集合。Any なら "any" で、Cases は空。
type CaseSet struct {
	Span  source.Span
	Any   bool
	Cases []Ident
}

// NodeSpan は Node の実装。
func (n *CaseSet) NodeSpan() source.Span { return n.Span }

// RowClause は行の遷移 "as <後>"（main/spec/grammar.hozo「exception / effect / read」の RowClause）: 効果の後の、行のケース。
// 効果の前のケースは、行の引数の型（OnType）が言う。意味は main/spec/check.hozo「行の遷移」。
type RowClause struct {
	// Span は as から、後の終わりまで（";" は含まない）。
	Span source.Span
	// AsSpan は as の語。
	AsSpan source.Span
	// After は効果の後。
	After RowAfter
}

// NodeSpan は Node の実装。
func (n *RowClause) NodeSpan() source.Span { return n.Span }

// RowAfter は行の遷移の後: ケース一つ（Case）か、"else"（Else）。解析できなかったときは、どちらでもない。
type RowAfter struct {
	Span source.Span
	Else bool
	// Case は "分類の名前.ケースの名前"。Else なら nil。
	Case *QualifiedName
}

// ClassifyDecl は classify（main/spec/grammar.hozo「classify」）。
type ClassifyDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別のプロジェクトに見せる。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	Name       Ident
	// Of は対象（ClassifySubject）。一つ以上。型か op か状態の名前かは名前の解決が決める。Never なら空。
	Of []Type
	// Never は、対象のない分類（"of never"）か。NeverSpan は、その語の位置。
	Never     bool
	NeverSpan source.Span
	// Exception は、例外の分類（"of any exception"）か。ExceptionSpan は、その二語の位置。
	Exception     bool
	ExceptionSpan source.Span
	Cases         []*ClassifyCase
}

// NodeSpan は Node の実装。
func (n *ClassifyDecl) NodeSpan() source.Span { return n.Span }
func (n *ClassifyDecl) declNode()             {}

// ClassifyCase は分類のケース。どのケースも名前を持つ（main/spec/check.hozo「閉じた分類」）。
type ClassifyCase struct {
	Span source.Span
	Doc  *DocComment
	// Decorators は、ケースの前に書いたデコレータ。なければ空。
	Decorators []*Decorator
	Name       Ident
	// As は "対象 as 型"、"対象 as else"、"対象 as none" の並び（CaseTyping）。なければ空。
	As []*CaseTyping
}

// NodeSpan は Node の実装。
func (n *ClassifyCase) NodeSpan() source.Span { return n.Span }

// CaseTyping はケースの "対象 as 型"、"対象 as else"、"対象 as none"（main/spec/grammar.hozo「classify」）。
// Subject は宣言の of の後ろと同じに書いた対象（型か op か状態の名前。名前の解決が決める）。
type CaseTyping struct {
	Span    source.Span
	Subject Type
	// Type は as の後ろの型。Else か None なら nil。
	Type Type
	// Else は、as の後ろが型ではなく else（残りのケース。main/spec/check.hozo「残りのケース」）。ElseSpan は、その else の位置。
	Else     bool
	ElseSpan source.Span
	// None は、as の後ろが型ではなく none（ない側のケース。main/spec/check.hozo「ない側のケース」）。NoneSpan は、その none の位置。
	None     bool
	NoneSpan source.Span
	// AnyException は、例外の分類のケース（"any exception as …"。main/spec/check.hozo「例外の分類」）か。そのとき Subject と Type は nil で、
	// Exceptions が、as の後ろに "|" で並べた例外（Else なら空）。
	AnyException bool
	Exceptions   []QualifiedName
}

// NodeSpan は Node の実装。
func (n *CaseTyping) NodeSpan() source.Span { return n.Span }

// DecoratorDecl はデコレータの宣言（main/spec/grammar.hozo「decorator の宣言」）。
// Fn が真なら、関数に付けるデコレータ（decorator fn）で、For は空。節と本体を持てるのは、この形だけ。
// Alias が nil でなければ三つ目の形（名前付きのデコレータ）で、Params / For / Clauses は空。
type DecoratorDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別のプロジェクトに見せる。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	// Entry は @entry の印（このデコレータの付いた fn は、境界の入口。main/spec/grammar.hozo「decorator の宣言」の CoreMark）。
	Entry bool
	// EntrySpan は @entry の範囲。Entry でなければゼロ値。
	EntrySpan source.Span
	// Hint は @hint の印（解釈されなくても、よい）。
	Hint bool
	// HintSpan は @hint の範囲。Hint でなければゼロ値。
	HintSpan source.Span
	// Repeatable は @repeatable の印（main/spec/grammar.hozo「decorator の宣言」の CoreMark）。
	Repeatable bool
	// RepeatableSpan は @repeatable の範囲。Repeatable でなければゼロ値。
	RepeatableSpan source.Span
	// Name は DecoratorName（main/spec/grammar.hozo「識別子」）。予約語のこともある（decorator list(…)）。
	Name Ident
	// Implicit は implicit decorator fn（決定 LANG_ADR281）。
	Implicit bool
	// Fn は decorator fn（付ける先は op）。FnSpan は、その fn の範囲（なくした書き方から読み直したときは、ゼロ値）。
	Fn     bool
	FnSpan source.Span
	// Wrapped は、包んだ関数の引数（decorator fn の、最初の引数。型の位置に fn。main/spec/grammar.hozo「デコレータの本体」）。
	// なければ nil。Params には、入らない（付ける側は、書かない）。
	Wrapped *WrappedParam
	Params  []*Param
	// For は付けられる対象。decorator fn と、名前付きのデコレータでは、空。
	For []*Target
	// Clauses は節。*ThrowsClause、*CatchesClause と、デコレータが op に運ぶ *ReadsClause、*EffectsClause
	// （main/spec/grammar.hozo「decorator の宣言」の DecoReadsClause / DecoEffectsClause）と、*ImplicitCallsClause。書かれた順。
	Clauses []Clause
	// Body は、decorator fn の本体（main/spec/grammar.hozo「デコレータの本体」）。なければ nil。
	Body  *Block
	Alias *DecoratorAlias
}

// NodeSpan は Node の実装。
func (n *DecoratorDecl) NodeSpan() source.Span { return n.Span }
func (n *DecoratorDecl) declNode()             {}

// DecoratorAlias は "= DecoratorRef Args" の部分。
type DecoratorAlias struct {
	Span source.Span
	// Name は DecoratorRef。最後の要素は予約語のこともある。
	Name QualifiedName
	Args []*Arg
}

// NodeSpan は Node の実装。
func (n *DecoratorAlias) NodeSpan() source.Span { return n.Span }

// Param はデコレータの引数の宣言。Rest なら残りの引数（"..." Ident ":" RestType。main/spec/grammar.hozo「decorator の宣言」）。
type Param struct {
	Span source.Span
	Name Ident
	Type *ParamType
	// Rest は残りの引数か。引数の並びの最後の一つだけが true になりうる。
	Rest bool
	// RestSpan は "..." の範囲。Rest でなければゼロ値。
	RestSpan source.Span
}

// NodeSpan は Node の実装。
func (n *Param) NodeSpan() source.Span { return n.Span }

// WrappedParam は、包んだ関数の引数（main/spec/grammar.hozo「デコレータの本体」の WrappedParam = Ident ":" "fn"）。
// 本体の中の、この名前の呼び出しが、包んだ op の中身を呼ぶ。
type WrappedParam struct {
	Span source.Span
	Name Ident
	// FnSpan は、型の位置の fn の範囲。
	FnSpan source.Span
}

// NodeSpan は Node の実装。
func (n *WrappedParam) NodeSpan() source.Span { return n.Span }

// ParamType はデコレータの引数の型。Any が nil でなければ "any ... [?]"、
// そうでなければ Types（"|" でつないだ一つ以上の Type）。
type ParamType struct {
	Span source.Span
	Any  *AnyType
	// Optional は Any の後ろの "?"。
	Optional bool
	Types    []Type
}

// NodeSpan は Node の実装。
func (n *ParamType) NodeSpan() source.Span { return n.Span }

// AnyKind は any の種類。
type AnyKind int

const (
	// AnyException は any exception。
	AnyException AnyKind = iota
	// AnyEffect は any effect。
	AnyEffect
	// AnyState は any state。
	AnyState
	// AnyOp は any op。
	AnyOp
	// AnyModel は any model。
	AnyModel
	// AnyVariant は any variant。
	AnyVariant
	// AnyCase は、any の後ろの、分類のケース（any case、any case of never、any case of Actor）。
	AnyCase
)

// String は種類の語。
func (k AnyKind) String() string {
	switch k {
	case AnyException:
		return "exception"
	case AnyEffect:
		return "effect"
	case AnyState:
		return "state"
	case AnyOp:
		return "op"
	case AnyModel:
		return "model"
	case AnyVariant:
		return "variant"
	case AnyCase:
		return "case"
	}
	return "?"
}

// AnyType は "any 種類 [on 状態.操作]"。
type AnyType struct {
	Span source.Span
	Kind AnyKind
	// On は "on 状態.操作"。なければ nil。
	On *StateOpRef
	// Case は、Kind が AnyCase のときの、分類のケースの絞り。ほかは nil。
	Case *CaseKind
}

// CaseKind は、デコレータの宣言で、分類のケースを言う書き方（main/spec/grammar.hozo「decorator の宣言」）:
// "case" [ "of" ( "any" | "never" | Type ) ]。"case" は "case of any" の省略。
type CaseKind struct {
	Span source.Span
	// Never は、"case of never"（対象のない分類のケース）。Of と、同時には、立たない。
	Never bool
	// Of は、"case of <型か、分類の名前>" の、of の後ろ。"case"、"case of any"、"case of never" なら nil。
	// いちばん外が省略可能な型（? か nullable<…>）には、ならない（main/spec/grammar.hozo「decorator の宣言」）。
	Of Type
	// Optional は、引数の種類（any の後ろ）で、of の後ろの型の、いちばん後ろの "?" を、引数を省ける印（ParamType の "?"）
	// として読んだか（"any case of Order?"）。Span は、その "?" を含まない。
	Optional bool
}

// NodeSpan は Node の実装。
func (n *CaseKind) NodeSpan() source.Span { return n.Span }

// NodeSpan は Node の実装。
func (n *AnyType) NodeSpan() source.Span { return n.Span }

// TargetKind はデコレータを付けられる対象の種類。
type TargetKind int

const (
	// TargetOp は op。
	TargetOp TargetKind = iota
	// TargetField は field。
	TargetField
	// TargetState は state。
	TargetState
	// TargetException は exception。
	TargetException
	// TargetScalar は scalar。
	TargetScalar
	// TargetModel は model。
	TargetModel
	// TargetEffect は effect。
	TargetEffect
	// TargetRead は read。
	TargetRead
	// TargetCase は、分類のケース（case、case of never、case of Actor）。
	TargetCase
	// TargetUnion は union の宣言。
	TargetUnion
	// TargetClassify は classify の宣言（分類そのもの）。
	TargetClassify
	// TargetDecorator は decorator の宣言。
	TargetDecorator
	// TargetParam は、関数（op、exception、effect、read）の引数（決定 LANG_ADR281）。
	TargetParam
)

// String は対象の語。
func (k TargetKind) String() string {
	switch k {
	case TargetOp:
		return "op"
	case TargetField:
		return "field"
	case TargetState:
		return "state"
	case TargetException:
		return "exception"
	case TargetScalar:
		return "scalar"
	case TargetModel:
		return "model"
	case TargetEffect:
		return "effect"
	case TargetRead:
		return "read"
	case TargetCase:
		return "case"
	case TargetUnion:
		return "union"
	case TargetClassify:
		return "classify"
	case TargetDecorator:
		return "decorator"
	case TargetParam:
		return "param"
	}
	return "?"
}

// Target は for の対象。
type Target struct {
	Span source.Span
	Kind TargetKind
	// Case は、Kind が TargetCase のときの、分類のケースの絞り。ほかは nil。
	Case *CaseKind
	// Fn は、read fn / effect fn と、fn を付けて書いたか（意味は read / effect と同じ）。
	Fn bool
}

// NodeSpan は Node の実装。
func (n *Target) NodeSpan() source.Span { return n.Span }

// Clause はデコレータの宣言と op の節。*ThrowsClause、*CatchesClause、*EffectsClause、*ReadsClause が実装する。
// どれをどこに書けるかは構文解析器が決める（main/spec/grammar.hozo「decorator の宣言」「op」）。
type Clause interface {
	Node
	clauseNode()
}

// ThrowsClause は "[ outer ] throws X, Y { Relation }"。
type ThrowsClause struct {
	Span source.Span
	// Outer は、頭の outer（デコレータの宣言の節でだけ書ける。fn の外で起きる例外。main/spec/grammar.hozo「decorator の宣言」）。
	Outer      bool
	Exceptions []QualifiedName
	Relations  []*Relation
}

// NodeSpan は Node の実装。
func (n *ThrowsClause) NodeSpan() source.Span { return n.Span }
func (n *ThrowsClause) clauseNode()           {}

// RelationKind は例外と効果の関係（設計書 §7.3）。
type RelationKind int

const (
	// Prevents は「X のとき、効果は起きていない」。
	Prevents RelationKind = iota
	// Keeps は「X のとき、効果は起きている」。
	Keeps
)

// String は "prevents" / "keeps"。
func (k RelationKind) String() string {
	if k == Keeps {
		return "keeps"
	}
	return "prevents"
}

// Relation は "prevents effects" / "keeps effects"。目的語は常にその op のすべての効果で、
// 効果を名前で書き分ける形はない（main/spec/grammar.hozo「決めたこと」）。
type Relation struct {
	Span source.Span
	Kind RelationKind
}

// NodeSpan は Node の実装。
func (n *Relation) NodeSpan() source.Span { return n.Span }

// CatchOutcome は吸収したあとの振る舞い。
type CatchOutcome int

const (
	// Recovers は代わりの値を返す。
	Recovers CatchOutcome = iota
	// Halts は呼び出し元に戻らず、効果を起こす。
	Halts
	// Ignores は無視する。
	Ignores
)

// String は "recovers" / "halts" / "ignores"。
func (o CatchOutcome) String() string {
	switch o {
	case Recovers:
		return "recovers"
	case Halts:
		return "halts"
	case Ignores:
		return "ignores"
	}
	return "?"
}

// CatchesClause は "catches X, Y (recovers | halts E | ignores)"。
type CatchesClause struct {
	Span       source.Span
	Exceptions []QualifiedName
	Outcome    CatchOutcome
	// Halts は Outcome が Halts のときの効果。それ以外は nil。
	Halts *QualifiedName
}

// NodeSpan は Node の実装。
func (n *CatchesClause) NodeSpan() source.Span { return n.Span }
func (n *CatchesClause) clauseNode()           {}

// EffectsClause は "effects a, s.post"（main/spec/grammar.hozo「op」）。op の節と、デコレータの宣言の節（DecoEffectsClause）。
type EffectsClause struct {
	Span source.Span
	// Effects は要素（EffectElem）: 効果の名前か、直に書いた「状態.操作」。どちらかは名前の解決が決める。
	Effects []QualifiedName
}

// NodeSpan は Node の実装。
func (n *EffectsClause) NodeSpan() source.Span { return n.Span }
func (n *EffectsClause) clauseNode()           {}

// CallsClause は op の "calls a, s.post"（main/spec/grammar.hozo「op」。決定 LANG_ADR444）。
type CallsClause struct {
	Span source.Span
	// Calls は要素（CallTarget）: 関数の名前か、直に書いた「状態.操作」。どちらかは名前の解決が決める。
	Calls []QualifiedName
}

// NodeSpan は Node の実装。
func (n *CallsClause) NodeSpan() source.Span { return n.Span }
func (n *CallsClause) clauseNode()           {}

// ImplicitCallsClause はデコレータの宣言の "implicit calls a, b"（main/spec/grammar.hozo「decorator の宣言」。決定 LANG_ADR430）。
type ImplicitCallsClause struct {
	// Span は implicit から、最後の要素まで。ImplicitSpan は implicit の語。
	Span         source.Span
	ImplicitSpan source.Span
	Calls        []QualifiedName
}

// NodeSpan は Node の実装。
func (n *ImplicitCallsClause) NodeSpan() source.Span { return n.Span }
func (n *ImplicitCallsClause) clauseNode()           {}

// ReadsClause は "reads a, b"（main/spec/grammar.hozo「op」）。op の節と、デコレータの宣言の節（DecoReadsClause）。
type ReadsClause struct {
	Span source.Span
	// Reads は要素（ReadElem）: read の名前か、直に書いた状態の名前。どちらかは名前の解決が決める。
	Reads []QualifiedName
}

// NodeSpan は Node の実装。
func (n *ReadsClause) NodeSpan() source.Span { return n.Span }
func (n *ReadsClause) clauseNode()           {}

// OpDecl は op（main/spec/grammar.hozo「op」）。Body が nil なら葉、あれば配線。
type OpDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Export は "export" の印（別の名前空間から呼べる op。別のプロジェクトにも見える。main/spec/check.hozo「export」）。
	Export bool
	// ExportSpan は export の範囲。Export でなければゼロ値。
	ExportSpan source.Span
	// Implicit は implicit fn（決定 LANG_ADR430）。ImplicitSpan は implicit の語。
	Implicit     bool
	ImplicitSpan source.Span
	// Extern は核の印 @extern（決定 LANG_ADR444）。なければ nil。
	Extern *ExternMark
	Name   Ident
	Params []*OpParam
	// Return は戻り値の型。省略なら nil（void と同じ意味。設計書 §7.1）。
	Return *ReturnType
	// Clauses は節: *ThrowsClause、*EffectsClause、*ReadsClause、*CallsClause。書かれた順。
	Clauses []Clause
	Body    *Block
}

// ExternMark は op の核の印 @extern("…")（main/spec/grammar.hozo「op」の OpMark）。
type ExternMark struct {
	// Span は @ から ) まで。
	Span source.Span
	// Value は文字列の中身（エスケープを解いたもの）。
	Value string
}

// NodeSpan は Node の実装。
func (n *OpDecl) NodeSpan() source.Span { return n.Span }
func (n *OpDecl) declNode()             {}

// OpParam は op の引数。
type OpParam struct {
	Span source.Span
	// Decorators は引数に付けたデコレータ（決定 LANG_ADR281）。書いた順。
	Decorators []*Decorator
	Name       Ident
	Type       Type
}

// NodeSpan は Node の実装。
func (n *OpParam) NodeSpan() source.Span { return n.Span }

// ReturnType は戻り値の型。Void か Never なら Type は nil。
type ReturnType struct {
	Span source.Span
	Void bool
	// Never は "never"（決して値を返さない op）。
	Never bool
	Type  Type
}

// NodeSpan は Node の実装。
func (n *ReturnType) NodeSpan() source.Span { return n.Span }

// Type は型（main/spec/grammar.hozo「型」）。*CoreType、*LiteralType、*ShapeType、*NamedType、*ArrayType、*OptionalType、*OnType が実装する。
type Type interface {
	Node
	typeNode()
}

// CoreType は核の型（string、boolean、int、float、Time、Duration）。
type CoreType struct {
	Span source.Span
	Name string
}

// NodeSpan は Node の実装。
func (n *CoreType) NodeSpan() source.Span { return n.Span }
func (n *CoreType) typeNode()             {}

// LiteralType はリテラルの型（main/spec/grammar.hozo「型」の LiteralType）: 型の位置に書いた、文字列、整数、小数、真偽のリテラル。
type LiteralType struct {
	Span source.Span
	Lit  *Literal
}

// NodeSpan は Node の実装。
func (n *LiteralType) NodeSpan() source.Span { return n.Span }
func (n *LiteralType) typeNode()             {}

// ShapeType は形の語で書いた型（list<T> / nullable<T> / single<T>。main/spec/grammar.hozo「型」）。
// T[] / T? / T の別の書き方で、IR では同じ型になる。
type ShapeType struct {
	Span source.Span
	// Shape は "list" / "nullable" / "single"。
	Shape string
	// ShapeSpan は形の語の範囲。
	ShapeSpan source.Span
	Elem      Type
}

// NodeSpan は Node の実装。
func (n *ShapeType) NodeSpan() source.Span { return n.Span }
func (n *ShapeType) typeNode()             {}

// NamedType は宣言の名前。
type NamedType struct {
	Span source.Span
	Name QualifiedName
}

// NodeSpan は Node の実装。
func (n *NamedType) NodeSpan() source.Span { return n.Span }
func (n *NamedType) typeNode()             {}

// ArrayType は T[]。
type ArrayType struct {
	Span source.Span
	Elem Type
}

// NodeSpan は Node の実装。
func (n *ArrayType) NodeSpan() source.Span { return n.Span }
func (n *ArrayType) typeNode()             {}

// OptionalType は T?。
type OptionalType struct {
	Span source.Span
	Elem Type
}

// NodeSpan は Node の実装。
func (n *OptionalType) NodeSpan() source.Span { return n.Span }
func (n *OptionalType) typeNode()             {}

// OnType は分類のケースで絞り込んだ型 "T on C.K | C.K2"（main/spec/grammar.hozo「型」の OnType）。
type OnType struct {
	Span source.Span
	// Of は、もとの型（on の前）。
	Of Type
	// OnSpan は on の語。
	OnSpan source.Span
	// Cases は "分類の名前.ケースの名前" の並び（書かれた順。一つ以上）。
	Cases []QualifiedName
}

// NodeSpan は Node の実装。
func (n *OnType) NodeSpan() source.Span { return n.Span }
func (n *OnType) typeNode()             {}

// Block は配線の本体（main/spec/grammar.hozo「配線」）。
type Block struct {
	Span  source.Span
	Stmts []Stmt
}

// NodeSpan は Node の実装。
func (n *Block) NodeSpan() source.Span { return n.Span }

// Stmt は文。*ValStmt、*AssignStmt、*CollectStmt、*ReturnStmt、*CallStmt、*MatchStmt、*DisjointStmt、*ForStmt、*TryStmt、
// *ThrowStmt が実装する。
type Stmt interface {
	Node
	stmtNode()
}

// ValStmt は値の入れ物の宣言、一つ分（main/spec/grammar.hozo「配線」の ValDecl）: "val x = Expr;"、"val x;"、"val x: T;"。
// 名前を並べた空の宣言（"val a, b;"）は、名前ごとの ValStmt に分ける。Span は、一つ目が "val" から、二つ目からは名前から。
type ValStmt struct {
	Span source.Span
	Name Ident
	// Type は、書いた型。書いていなければ nil。
	Type Type
	// Value は、一緒に宣言した値。空の宣言なら nil。
	Value Expr
}

// NodeSpan は Node の実装。
func (n *ValStmt) NodeSpan() source.Span { return n.Span }
func (n *ValStmt) stmtNode()             {}

// AssignStmt は値を入れる文 "x = Expr;"。
type AssignStmt struct {
	Span  source.Span
	Name  Ident
	Value Expr
}

// NodeSpan は Node の実装。
func (n *AssignStmt) NodeSpan() source.Span { return n.Span }
func (n *AssignStmt) stmtNode()             {}

// CollectStmt は集める文 "xs collect Expr;"。
type CollectStmt struct {
	Span  source.Span
	Name  Ident
	Value Expr
}

// NodeSpan は Node の実装。
func (n *CollectStmt) NodeSpan() source.Span { return n.Span }
func (n *CollectStmt) stmtNode()             {}

// DisjointStmt は互いに触れないアームの並び "disjoint { Arm Arm … }"。アームは二つ以上。
type DisjointStmt struct {
	Span source.Span
	// Keyword は disjoint の語の位置（診断の位置）。
	Keyword source.Span
	Arms    []*Arm
}

// NodeSpan は Node の実装。
func (n *DisjointStmt) NodeSpan() source.Span { return n.Span }
func (n *DisjointStmt) stmtNode()             {}

// Arm は disjoint のアーム。ブロックか、文の一つ。
type Arm struct {
	Span source.Span
	// Block は、ブロックで書いたアームか（その中の val は、アームの中だけで見える）。
	Block bool
	Stmts []Stmt
}

// NodeSpan は Node の実装。
func (n *Arm) NodeSpan() source.Span { return n.Span }

// ForStmt は繰り返し "[disjoint] for (val v of Atom) Block"。
type ForStmt struct {
	Span source.Span
	// Disjoint は、前に disjoint を書いたか。Keyword は、その語（なければ for）の位置。
	Disjoint bool
	Keyword  source.Span
	Var      Ident
	Seq      Atom
	Body     *Block
}

// NodeSpan は Node の実装。
func (n *ForStmt) NodeSpan() source.Span { return n.Span }
func (n *ForStmt) stmtNode()             {}

// TryStmt は例外を受ける文 "try { … } catch (e) { … }"、"try { … } catch (e by 分類) { アーム … }"
// （main/spec/grammar.hozo「配線」の Try）。
type TryStmt struct {
	Span source.Span
	// Keyword は try の語の位置（診断の位置）。
	Keyword source.Span
	Body    *Block
	// Name は、受けた例外の名前（catch (e) の e）。
	Name Ident
	// By は、catch (e by 分類) の分類。書いていなければ nil。書いていれば、Arms が、波括弧の中のアームで、Catch は nil。
	By   *QualifiedName
	Arms []*MatchArm
	// Dropped は、構文の誤りで読めなかったアームがあるか（Arms には、ない。決定 LANG_ADR499）。
	Dropped bool
	// Catch は、catch のブロック（by を書かないとき）。最後の文は *ThrowStmt でありうる。
	Catch *Block
	// CatchSpan は、catch の語から、閉じ括弧までの位置。
	CatchSpan source.Span
}

// NodeSpan は Node の実装。
func (n *TryStmt) NodeSpan() source.Span { return n.Span }
func (n *TryStmt) stmtNode()             {}

// ThrowStmt は、catch のブロックの最後の文の "throw E;"、"throw E(値, …);"、"throw e;"。
type ThrowStmt struct {
	Span  source.Span
	Throw *Throw
}

// NodeSpan は Node の実装。
func (n *ThrowStmt) NodeSpan() source.Span { return n.Span }
func (n *ThrowStmt) stmtNode()             {}

// ReturnStmt は "return Expr;"。
type ReturnStmt struct {
	Span  source.Span
	Value Expr
}

// NodeSpan は Node の実装。
func (n *ReturnStmt) NodeSpan() source.Span { return n.Span }
func (n *ReturnStmt) stmtNode()             {}

// CallStmt は "Call;"。
type CallStmt struct {
	Span source.Span
	Call *Call
}

// NodeSpan は Node の実装。
func (n *CallStmt) NodeSpan() source.Span { return n.Span }
func (n *CallStmt) stmtNode()             {}

// MatchStmt は "Match;"。
type MatchStmt struct {
	Span  source.Span
	Match *Match
}

// NodeSpan は Node の実装。
func (n *MatchStmt) NodeSpan() source.Span { return n.Span }
func (n *MatchStmt) stmtNode()             {}

// Expr は式。*Call、*Match と Atom が実装する。
type Expr interface {
	Node
	exprNode()
}

// Atom は呼び出しの引数とアームの本体に書ける値。*NameAtom、*Literal、*NoneAtom、*RecordLit、*ListLit、*Coalesce が実装する。
type Atom interface {
	Expr
	ArmBody
	atomNode()
}

// Call は呼び出し。引数は Atom だけ（設計書 §9「A 正規形」）。
type Call struct {
	Span   source.Span
	Callee QualifiedName
	Args   []Atom
}

// NodeSpan は Node の実装。
func (n *Call) NodeSpan() source.Span { return n.Span }
func (n *Call) exprNode()             {}
func (n *Call) armBodyNode()          {}

// NameAtom は束縛した名前・op の引数・今の名前空間の状態と、そのフィールド（query.page）。
type NameAtom struct {
	Span source.Span
	// Name は Path（main/spec/grammar.hozo「識別子」）。二つ目以降の要素は FieldName で、予約語のこともある（res.op）。
	Name QualifiedName
}

// NodeSpan は Node の実装。
func (n *NameAtom) NodeSpan() source.Span { return n.Span }
func (n *NameAtom) exprNode()             {}
func (n *NameAtom) atomNode()             {}
func (n *NameAtom) armBodyNode()          {}

// NoneAtom は none。
type NoneAtom struct {
	Span source.Span
}

// NodeSpan は Node の実装。
func (n *NoneAtom) NodeSpan() source.Span { return n.Span }
func (n *NoneAtom) exprNode()             {}
func (n *NoneAtom) atomNode()             {}
func (n *NoneAtom) armBodyNode()          {}

// RecordLit は "{ a: x, b }"。
type RecordLit struct {
	Span   source.Span
	Fields []*RecordField
}

// NodeSpan は Node の実装。
func (n *RecordLit) NodeSpan() source.Span { return n.Span }
func (n *RecordLit) exprNode()             {}
func (n *RecordLit) atomNode()             {}
func (n *RecordLit) armBodyNode()          {}

// ListLit は並びのリテラル "[ a, b ]"（main/spec/grammar.hozo「配線」の ListLit）。
type ListLit struct {
	Span  source.Span
	Items []Atom
}

// NodeSpan は Node の実装。
func (n *ListLit) NodeSpan() source.Span { return n.Span }
func (n *ListLit) exprNode()             {}
func (n *ListLit) atomNode()             {}
func (n *ListLit) armBodyNode()          {}

// Coalesce は "a ?? b"（main/spec/grammar.hozo「配線」の Atom）。Fallback が Coalesce なら "a ?? b ?? c"（右へ結ぶ）。
type Coalesce struct {
	Span     source.Span
	Value    Atom
	Fallback Atom
}

// NodeSpan は Node の実装。
func (n *Coalesce) NodeSpan() source.Span { return n.Span }
func (n *Coalesce) exprNode()             {}
func (n *Coalesce) atomNode()             {}
func (n *Coalesce) armBodyNode()          {}

// RecordField はレコードのフィールド。Value が nil なら "{ item }" の略記（"{ item: item }" の意味）。
type RecordField struct {
	Span source.Span
	// Name は Value があれば FieldName（予約語も書ける）、略記なら Ident。
	Name  Ident
	Value Atom
}

// NodeSpan は Node の実装。
func (n *RecordField) NodeSpan() source.Span { return n.Span }

// Match は "match ( [Atom] by (QualifiedName | list | nullable) ) { MatchArm... }"（main/spec/grammar.hozo「配線」）。
type Match struct {
	Span source.Span
	// Subject は対象。書かれていなければ nil（状態の分類での match）。
	Subject Atom
	// Classifier は by の後ろ。Builtin なら予約語 list / nullable で、要素は一つ（Name はその語）。
	Classifier QualifiedName
	// Builtin は by の後ろが形の語（標準の分類）か。
	Builtin bool
	Arms    []*MatchArm
	// Dropped は、構文の誤りで読めなかったアームがあるか（Arms には、ない。決定 LANG_ADR499）。
	Dropped bool
}

// NodeSpan は Node の実装。
func (n *Match) NodeSpan() source.Span { return n.Span }
func (n *Match) exprNode()             {}

// ArmBody はアームの本体（main/spec/grammar.hozo「配線」の ArmBody）。*Call、Atom の各構造体、*Throw、*ArmBlock が実装する。
type ArmBody interface {
	Node
	armBodyNode()
}

// Throw は "throw E"。アームの本体にだけ書ける。
type Throw struct {
	Span      source.Span
	Exception QualifiedName
	// Args は例外の引数に位置で渡す値（`throw E(a, b)`）。括弧を書かなければ空。
	Args []Atom
}

// NodeSpan は Node の実装。
func (n *Throw) NodeSpan() source.Span { return n.Span }
func (n *Throw) armBodyNode()          {}

// ArmBlock はアームのブロック "{ 文 … }"（main/spec/grammar.hozo「配線」の ArmBlock）。最後の文は *ThrowStmt でありうる。
type ArmBlock struct {
	Span  source.Span
	Block *Block
}

// NodeSpan は Node の実装。
func (n *ArmBlock) NodeSpan() source.Span { return n.Span }
func (n *ArmBlock) armBodyNode()          {}

// MatchArm は "A, B => ArmBody;"（MatchArm）か "else => ArmBody;"（ElseArm）。Body は *Call か Atom か *Throw か *ArmBlock。
type MatchArm struct {
	Span source.Span
	// Cases は名前で並べたケース。else のアームなら空。
	Cases []Ident
	// Else は else のアーム（ほかのアームが並べなかったケースのすべてを受ける。main/spec/check.hozo「アームが受けるケース」）。
	// ElseSpan は、その else の位置。
	Else     bool
	ElseSpan source.Span
	Body     ArmBody
}

// NodeSpan は Node の実装。
func (n *MatchArm) NodeSpan() source.Span { return n.Span }
