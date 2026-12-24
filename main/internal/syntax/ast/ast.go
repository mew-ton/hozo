// Package ast は .hozo の構文木。名前解決や正規化を行わず、表面の形とバイト範囲（source.Span）をそのまま保持する。
package ast

import "github.com/mew-ton/hozo/main/internal/source"

// Node は構文木のすべての節が実装する。
type Node interface {
	NodeSpan() source.Span
}

// Ident は識別子。フィールド名位置（Field.Name、Override.Name、RecordField.Name、NameAtom.Name の 2 要素目以降）では予約語も取りうる。
type Ident struct {
	Span source.Span
	Name string
}

func (n *Ident) NodeSpan() source.Span { return n.Span }

// QualifiedName は "." でつないだ識別子列（Segments は 1 つ以上）。
type QualifiedName struct {
	Span     source.Span
	Segments []Ident
}

func (n *QualifiedName) NodeSpan() source.Span { return n.Span }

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

func (n *QualifiedName) Last() Ident { return n.Segments[len(n.Segments)-1] }

// DocComment はドキュメンテーションコメント（/** ... */）。
type DocComment struct {
	Span source.Span
	// Raw は /** と */ を除いた元の文字列。
	Raw string
	// Body は各行の先頭の空白・"*" とタグ行・前後の空行を除いた本文。
	Body string
	// Tags は @param / @throws / @see とデコレータタグ（DocApply）の行。
	Tags []DocTag
}

func (n *DocComment) NodeSpan() source.Span { return n.Span }

type DocTagKind int

const (
	DocParam DocTagKind = iota
	DocThrows
	DocSee
	// DocApply はデコレータタグ（@接頭語.名前 文章）。Name は DecoratorRef、Text は文章。
	DocApply
)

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

type DocTag struct {
	Span source.Span
	Kind DocTagKind
	Name QualifiedName
	// Text は説明（@see または説明省略時は空）。
	Text string
}

func (n *DocTag) NodeSpan() source.Span { return n.Span }

type LiteralKind int

const (
	StringLit LiteralKind = iota
	IntLit
	FloatLit
	BoolLit
	DurationLit
)

// Literal はリテラル値。Kind に対応する値フィールドのみ意味を持つ。
type Literal struct {
	Span source.Span
	Kind LiteralKind
	// Raw は元の字句。
	Raw string
	// Str はエスケープを解いた文字列（StringLit）。
	Str   string
	Int   int64
	Float float64
	Bool  bool
	// Duration はナノ秒で表した期間（DurationLit）。
	Duration int64
}

func (n *Literal) NodeSpan() source.Span { return n.Span }

func (n *Literal) exprNode()    {}
func (n *Literal) atomNode()    {}
func (n *Literal) armBodyNode() {}

type File struct {
	Span  source.Span
	Decls []Decl
}

func (n *File) NodeSpan() source.Span { return n.Span }

type Decl interface {
	Node
	declNode()
}

// Decorator はデコレータの適用。
type Decorator struct {
	Span source.Span
	// Name は DecoratorRef。末尾セグメントは予約語のこともある（@db.list、@effects）。
	Name QualifiedName
	// Args は引数。"()" なしなら nil、"()" ありで空なら長さ 0 の非 nil。
	Args []*Arg
	// FromDoc は DocComment 内のデコレータタグから生成された適用（Args は文章 1 つの文字列リテラル）。
	FromDoc bool
}

func (n *Decorator) NodeSpan() source.Span { return n.Span }

type Arg struct {
	Span source.Span
	// Name は名前付き引数の名前。位置引数では nil。
	Name  *Ident
	Value *ArgValue
}

func (n *Arg) NodeSpan() source.Span { return n.Span }

// ArgValue はデコレータ引数の値。IsList なら List（"[ ]"）、それ以外は Terms（"|" 区切り 1 つ以上）。
type ArgValue struct {
	Span   source.Span
	IsList bool
	Terms  []*ArgTerm
	List   []*ArgValue
}

func (n *ArgValue) NodeSpan() source.Span { return n.Span }

// ArgTerm はリテラルまたは名前。どちらか一方のみ非 nil。
type ArgTerm struct {
	Span    source.Span
	Literal *Literal
	Name    *QualifiedName
}

func (n *ArgTerm) NodeSpan() source.Span { return n.Span }

type NamespaceDecl struct {
	Span  source.Span
	Doc   *DocComment
	Name  QualifiedName
	Decls []Decl
}

func (n *NamespaceDecl) NodeSpan() source.Span { return n.Span }
func (n *NamespaceDecl) declNode()             {}

type BindDecl struct {
	Span   source.Span
	Name   Ident
	Target QualifiedName
	// Deep は "**"（子孫の名前空間も含む）。false なら "*"。
	Deep bool
}

func (n *BindDecl) NodeSpan() source.Span { return n.Span }
func (n *BindDecl) declNode()             {}

type ModelDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Export     bool
	ExportSpan source.Span
	Name       Ident
	Extends    *QualifiedName
	Body       *ModelBody
}

func (n *ModelDecl) NodeSpan() source.Span { return n.Span }
func (n *ModelDecl) declNode()             {}

// ModelBody は model の本体またはインライン model（ArmType）。
// Fields と Overrides はそれぞれの出現順に保持する。
type ModelBody struct {
	Span      source.Span
	Fields    []*Field
	Overrides []*Override
	// Index はインデックス型 model の `[name: K]: V;`。通常の model では nil。
	Index *Index
}

type Index struct {
	Span  source.Span
	Name  Ident
	Key   Type
	Value Type
}

func (n *Index) NodeSpan() source.Span { return n.Span }

func (n *ModelBody) NodeSpan() source.Span { return n.Span }

type Field struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Name は FieldName（予約語も可）。
	Name Ident
	Type Type
}

func (n *Field) NodeSpan() source.Span { return n.Span }

// Override は継承元フィールドの上書き。
// 型なし（Type == nil && !Never）、型変更（Type != nil）、除外（Never == true）の 3 形。
type Override struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Name は FieldName（予約語も可）。
	Name      Ident
	Type      Type
	Never     bool
	NeverSpan source.Span
}

func (n *Override) NodeSpan() source.Span { return n.Span }

type ScalarDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Export     bool
	ExportSpan source.Span
	Ambient    bool
	Name       Ident
	// Base は extends の型。extends を省いた ambient scalar では nil。
	Base Type
}

func (n *ScalarDecl) NodeSpan() source.Span { return n.Span }
func (n *ScalarDecl) declNode()             {}

type UnionDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Export     bool
	ExportSpan source.Span
	Name       Ident
	Members    []*UnionMember
}

func (n *UnionDecl) NodeSpan() source.Span { return n.Span }
func (n *UnionDecl) declNode()             {}

// UnionMember は Arm と Type の組（"Ready: { ... };"）または Target（"server.Unauthorized;"）のいずれか一方。
type UnionMember struct {
	Span   source.Span
	Doc    *DocComment
	Arm    *Ident
	Type   *ArmType
	Target *QualifiedName
}

func (n *UnionMember) NodeSpan() source.Span { return n.Span }

// ArmType はユニオンアームの型。Type と Body のどちらか一方のみ非 nil。
type ArmType struct {
	Span source.Span
	Type Type
	Body *ModelBody
}

func (n *ArmType) NodeSpan() source.Span { return n.Span }

type StateDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Name       Ident
	Type       Type
}

func (n *StateDecl) NodeSpan() source.Span { return n.Span }
func (n *StateDecl) declNode()             {}

type ExceptionDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Export     bool
	ExportSpan source.Span
	Name       Ident
	Params     []*OpParam
	// Shape と Body は例外の形（`: T`）と生成本体。両方あるか両方 nil。
	Shape Type
	Body  *Block
}

// AmbientDecl は名前と型のみを宣言し値を実装側で与える宣言（"ambient Ident : Type;"）。
type AmbientDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Name       Ident
	Type       Type
}

func (n *AmbientDecl) NodeSpan() source.Span { return n.Span }
func (n *AmbientDecl) declNode()             {}

func (n *ExceptionDecl) NodeSpan() source.Span { return n.Span }
func (n *ExceptionDecl) declNode()             {}

type StateOp int

const (
	Post StateOp = iota
	Put
	Delete
)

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

// StateOpRef は "状態.操作"（sessions.post）。字句の QualifiedName から末尾を StateOp として切り出したもの。
type StateOpRef struct {
	Span   source.Span
	State  QualifiedName
	Op     StateOp
	OpSpan source.Span
}

func (n *StateOpRef) NodeSpan() source.Span { return n.Span }

// EffectDecl は effect 宣言。Implicit でない限り On と Transition のどちらか一方のみ非 nil。
type EffectDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Implicit は implicit effect fn（On・Transition とも nil）。
	Implicit bool
	Name     Ident
	Params   []*OpParam
	// Return は戻り値の型。省略時は nil（effect が返せるのは void のみ: TYPE_REQ17）。
	Return *ReturnType
	// Throws はこの効果が投げる例外（Relations は常に空）。
	Throws *ThrowsClause
	// On は組み込み状態操作（"状態.操作"）。遷移なら nil。
	On *StateOpRef
	// Transition は状態遷移（"X as A -> B"）。組み込み操作なら nil。
	Transition *Transition
	// Row は行の遷移（On の後ろの "as …"）。省略時は nil。
	Row *RowClause
}

func (n *EffectDecl) NodeSpan() source.Span { return n.Span }
func (n *EffectDecl) declNode()             {}

type ReadDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	// Implicit は implicit read fn（On は空）。
	Implicit bool
	Name     Ident
	Params   []*OpParam
	// Return は戻り値の型。省略・void・never は TYPE_REQ17。
	Return *ReturnType
	// Result は Return.Type（省略・void・never では nil）。
	Result Type
	On     QualifiedName
}

func (n *ReadDecl) NodeSpan() source.Span { return n.Span }
func (n *ReadDecl) declNode()             {}

// Transition は状態遷移 "QualifiedName as CaseSet -> CaseSet"。
type Transition struct {
	Span source.Span
	Of   QualifiedName
	From *CaseSet
	To   *CaseSet
}

func (n *Transition) NodeSpan() source.Span { return n.Span }

// CaseSet は遷移前後のケース集合。Any が true なら "any" で Cases は空。
type CaseSet struct {
	Span  source.Span
	Any   bool
	Cases []Ident
}

func (n *CaseSet) NodeSpan() source.Span { return n.Span }

// RowClause は行の遷移 "as <後>"（効果前のケースは行引数の OnType で表す）。
type RowClause struct {
	Span   source.Span
	AsSpan source.Span
	After  RowAfter
}

func (n *RowClause) NodeSpan() source.Span { return n.Span }

// RowAfter は行遷移の遷移先。Case または Else の一方（解析失敗時はどちらもゼロ値）。
type RowAfter struct {
	Span source.Span
	Else bool
	// Case は "分類.ケース"。Else なら nil。
	Case *QualifiedName
}

type ClassifyDecl struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Export     bool
	ExportSpan source.Span
	Name       Ident
	// Of は分類対象（型・op・状態のいずれかは名前解決で決まる）。Never または Exception なら空。
	Of []Type
	// Never は対象なしの分類（"of never"）。
	Never     bool
	NeverSpan source.Span
	// Exception は例外の分類（"of any exception"）。
	Exception     bool
	ExceptionSpan source.Span
	Cases         []*ClassifyCase
}

func (n *ClassifyDecl) NodeSpan() source.Span { return n.Span }
func (n *ClassifyDecl) declNode()             {}

type ClassifyCase struct {
	Span       source.Span
	Doc        *DocComment
	Decorators []*Decorator
	Name       Ident
	// As は "対象 as (型 | else | none)" の並び。
	As []*CaseTyping
}

func (n *ClassifyCase) NodeSpan() source.Span { return n.Span }

// CaseTyping は classify ケースの "対象 as (型 | else | none)" または "any exception as …"。
type CaseTyping struct {
	Span    source.Span
	Subject Type
	// Type は as の後ろの型。Else・None・AnyException では nil。
	Type     Type
	Else     bool
	ElseSpan source.Span
	None     bool
	NoneSpan source.Span
	// AnyException は "any exception as …"。Exceptions に "|" 区切りの例外が入る（Else なら空）。
	AnyException bool
	Exceptions   []QualifiedName
}

func (n *CaseTyping) NodeSpan() source.Span { return n.Span }

// DecoratorDecl はデコレータ宣言。
// Fn が true なら関数用（decorator fn、For は空、Clauses/Body を持てる）。
// Alias が非 nil なら別名宣言（Params/For/Clauses は空）。
type DecoratorDecl struct {
	Span           source.Span
	Doc            *DocComment
	Decorators     []*Decorator
	Export         bool
	ExportSpan     source.Span
	Entry          bool
	EntrySpan      source.Span
	Hint           bool
	HintSpan       source.Span
	Repeatable     bool
	RepeatableSpan source.Span
	Fakeable       bool
	// Name は DecoratorName（予約語も可）。
	Name     Ident
	Implicit bool
	Fn       bool
	FnSpan   source.Span
	// Wrapped は decorator fn の先頭引数（`name: fn`）。Params には含めない。
	Wrapped *WrappedParam
	Params  []*Param
	For     []*Target
	// Clauses は *ThrowsClause / *CatchesClause / *ReadsClause / *EffectsClause / *ImplicitCallsClause を出現順で持つ。
	Clauses []Clause
	Body    *Block
	Alias   *DecoratorAlias
}

func (n *DecoratorDecl) NodeSpan() source.Span { return n.Span }
func (n *DecoratorDecl) declNode()             {}

// DecoratorAlias は "= DecoratorRef Args"。
type DecoratorAlias struct {
	Span source.Span
	// Name は DecoratorRef（末尾セグメントは予約語も可）。
	Name QualifiedName
	Args []*Arg
}

func (n *DecoratorAlias) NodeSpan() source.Span { return n.Span }

type Param struct {
	Span source.Span
	Name Ident
	Type *ParamType
	// Rest は可変長引数（"..." Ident ":" RestType）。引数並びの末尾のみ true になりうる。
	Rest     bool
	RestSpan source.Span
}

func (n *Param) NodeSpan() source.Span { return n.Span }

// WrappedParam は decorator fn が包む関数の引数（Ident ":" "fn"）。
type WrappedParam struct {
	Span   source.Span
	Name   Ident
	FnSpan source.Span
}

func (n *WrappedParam) NodeSpan() source.Span { return n.Span }

// ParamType はデコレータ引数の型。Any != nil なら "any ... [?]"、そうでなければ Types（"|" 区切り 1 つ以上）。
type ParamType struct {
	Span     source.Span
	Any      *AnyType
	Optional bool
	Types    []Type
}

func (n *ParamType) NodeSpan() source.Span { return n.Span }

type AnyKind int

const (
	AnyException AnyKind = iota
	AnyEffect
	AnyState
	AnyOp
	AnyModel
	AnyVariant
	AnyCase
)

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
	On   *StateOpRef
	// Case は Kind == AnyCase のときの分類ケースの絞り込み。
	Case *CaseKind
}

// CaseKind は "case" [ "of" ( "any" | "never" | Type ) ]。"case" は "case of any" の省略。
type CaseKind struct {
	Span source.Span
	// Never は "case of never"（Of とは排他）。
	Never bool
	// Of は "case of <型または分類>"。省略可能な型にはならない。
	Of Type
	// Optional は "any case of Order?" 末尾の "?" を ParamType の省略可能印として解釈したか（Span は "?" を含まない）。
	Optional bool
}

func (n *CaseKind) NodeSpan() source.Span { return n.Span }

func (n *AnyType) NodeSpan() source.Span { return n.Span }

type TargetKind int

const (
	TargetOp TargetKind = iota
	TargetField
	TargetState
	TargetException
	TargetScalar
	TargetModel
	TargetEffect
	TargetRead
	TargetCase
	TargetUnion
	TargetClassify
	TargetDecorator
	TargetParam
	TargetAmbient
	TargetCall
)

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
	case TargetAmbient:
		return "ambient"
	case TargetCall:
		return "call"
	}
	return "?"
}

type Target struct {
	Span source.Span
	Kind TargetKind
	// Case は Kind == TargetCase のときの絞り込み。
	Case *CaseKind
	// Fn は "read fn" / "effect fn" のように fn を付けたか（意味は read / effect と同一）。
	Fn bool
}

func (n *Target) NodeSpan() source.Span { return n.Span }

type Clause interface {
	Node
	clauseNode()
}

// ThrowsClause は "[ outer ] throws X, Y { Relation }"。
type ThrowsClause struct {
	Span source.Span
	// Outer は decorator fn でのみ書ける outer（fn の外で起きる例外）。
	Outer      bool
	Exceptions []QualifiedName
	Relations  []*Relation
}

func (n *ThrowsClause) NodeSpan() source.Span { return n.Span }
func (n *ThrowsClause) clauseNode()           {}

type RelationKind int

const (
	// Prevents は例外時に効果が起きていないことを表す。
	Prevents RelationKind = iota
	// Keeps は例外時に効果が起きていることを表す。
	Keeps
)

func (k RelationKind) String() string {
	if k == Keeps {
		return "keeps"
	}
	return "prevents"
}

// Relation は "prevents effects" / "keeps effects"（常にその op の全効果が対象）。
type Relation struct {
	Span source.Span
	Kind RelationKind
}

func (n *Relation) NodeSpan() source.Span { return n.Span }

type CatchOutcome int

const (
	Recovers CatchOutcome = iota
	Halts
	Ignores
)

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
	// Halts は Outcome == Halts のときの効果。
	Halts *QualifiedName
}

func (n *CatchesClause) NodeSpan() source.Span { return n.Span }
func (n *CatchesClause) clauseNode()           {}

type EffectsClause struct {
	Span source.Span
	// Effects は効果名または直接指定の「状態.操作」（区別は名前解決で決まる）。
	Effects []QualifiedName
}

func (n *EffectsClause) NodeSpan() source.Span { return n.Span }
func (n *EffectsClause) clauseNode()           {}

type CallsClause struct {
	Span source.Span
	// Calls は関数名または直接指定の「状態.操作」（区別は名前解決で決まる）。
	Calls []QualifiedName
}

func (n *CallsClause) NodeSpan() source.Span { return n.Span }
func (n *CallsClause) clauseNode()           {}

type ImplicitCallsClause struct {
	Span         source.Span
	ImplicitSpan source.Span
	Calls        []QualifiedName
}

func (n *ImplicitCallsClause) NodeSpan() source.Span { return n.Span }
func (n *ImplicitCallsClause) clauseNode()           {}

type ReadsClause struct {
	Span source.Span
	// Reads は read 名または直接指定の状態名（区別は名前解決で決まる）。
	Reads []QualifiedName
}

func (n *ReadsClause) NodeSpan() source.Span { return n.Span }
func (n *ReadsClause) clauseNode()           {}

// OpDecl は op（fn）宣言。Body == nil なら葉、非 nil なら配線。
type OpDecl struct {
	Span         source.Span
	Doc          *DocComment
	Decorators   []*Decorator
	Export       bool
	ExportSpan   source.Span
	Implicit     bool
	ImplicitSpan source.Span
	// Extern は @extern("…") の印。なければ nil。
	Extern *ExternMark
	Name   Ident
	Params []*OpParam
	// Return は戻り値の型。nil は void と同義。
	Return  *ReturnType
	Clauses []Clause
	Body    *Block
}

type ExternMark struct {
	Span source.Span
	// Value はエスケープを解いた文字列。
	Value string
}

func (n *OpDecl) NodeSpan() source.Span { return n.Span }
func (n *OpDecl) declNode()             {}

type OpParam struct {
	Span       source.Span
	Decorators []*Decorator
	Name       Ident
	Type       Type
}

func (n *OpParam) NodeSpan() source.Span { return n.Span }

// ReturnType は戻り値の型。Void または Never のときは Type == nil。
type ReturnType struct {
	Span  source.Span
	Void  bool
	Never bool
	Type  Type
}

func (n *ReturnType) NodeSpan() source.Span { return n.Span }

type Type interface {
	Node
	typeNode()
}

type CoreType struct {
	Span source.Span
	Name string
}

func (n *CoreType) NodeSpan() source.Span { return n.Span }
func (n *CoreType) typeNode()             {}

type LiteralType struct {
	Span source.Span
	Lit  *Literal
}

func (n *LiteralType) NodeSpan() source.Span { return n.Span }
func (n *LiteralType) typeNode()             {}

// ShapeType は形の語（list<T> / nullable<T> / single<T>）。IR では T[] / T? / T と同一の型になる。
type ShapeType struct {
	Span      source.Span
	Shape     string
	ShapeSpan source.Span
	Elem      Type
}

func (n *ShapeType) NodeSpan() source.Span { return n.Span }
func (n *ShapeType) typeNode()             {}

type NamedType struct {
	Span source.Span
	Name QualifiedName
}

func (n *NamedType) NodeSpan() source.Span { return n.Span }
func (n *NamedType) typeNode()             {}

type ArrayType struct {
	Span source.Span
	Elem Type
}

func (n *ArrayType) NodeSpan() source.Span { return n.Span }
func (n *ArrayType) typeNode()             {}

type OptionalType struct {
	Span source.Span
	Elem Type
}

func (n *OptionalType) NodeSpan() source.Span { return n.Span }
func (n *OptionalType) typeNode()             {}

// OnType は分類ケースで絞り込んだ型（"T on C.K | C.K2"）。
type OnType struct {
	Span   source.Span
	Of     Type
	OnSpan source.Span
	Cases  []QualifiedName
}

func (n *OnType) NodeSpan() source.Span { return n.Span }
func (n *OnType) typeNode()             {}

type Block struct {
	Span  source.Span
	Stmts []Stmt
}

func (n *Block) NodeSpan() source.Span { return n.Span }

type Stmt interface {
	Node
	stmtNode()
}

// ValStmt は 1 変数分の val 宣言。"val a, b;" のような複数宣言は名前ごとの ValStmt に分割する。
type ValStmt struct {
	Span  source.Span
	Name  Ident
	Type  Type
	Value Expr
}

func (n *ValStmt) NodeSpan() source.Span { return n.Span }
func (n *ValStmt) stmtNode()             {}

type AssignStmt struct {
	Span  source.Span
	Name  Ident
	Value Expr
}

func (n *AssignStmt) NodeSpan() source.Span { return n.Span }
func (n *AssignStmt) stmtNode()             {}

type CollectStmt struct {
	Span  source.Span
	Name  Ident
	Value Expr
}

func (n *CollectStmt) NodeSpan() source.Span { return n.Span }
func (n *CollectStmt) stmtNode()             {}

type DisjointStmt struct {
	Span    source.Span
	Keyword source.Span
	Arms    []*Arm
}

func (n *DisjointStmt) NodeSpan() source.Span { return n.Span }
func (n *DisjointStmt) stmtNode()             {}

type Arm struct {
	Span source.Span
	// Block が true のアームでは中の val はアーム内スコープに閉じる。
	Block bool
	Stmts []Stmt
}

func (n *Arm) NodeSpan() source.Span { return n.Span }

type ForStmt struct {
	Span     source.Span
	Disjoint bool
	Keyword  source.Span
	Var      Ident
	Seq      Atom
	Body     *Block
}

func (n *ForStmt) NodeSpan() source.Span { return n.Span }
func (n *ForStmt) stmtNode()             {}

type TryStmt struct {
	Span    source.Span
	Keyword source.Span
	Body    *Block
	Name    Ident
	// By が非 nil なら "catch (e by 分類) { アーム… }" で Arms を使い Catch は nil。
	By   *QualifiedName
	Arms []*MatchArm
	// Dropped は構文エラーで読み飛ばしたアームがあるか。
	Dropped bool
	// Catch は by なしの catch ブロック（末尾文は *ThrowStmt になりうる）。
	Catch     *Block
	CatchSpan source.Span
}

func (n *TryStmt) NodeSpan() source.Span { return n.Span }
func (n *TryStmt) stmtNode()             {}

type ThrowStmt struct {
	Span  source.Span
	Throw *Throw
}

func (n *ThrowStmt) NodeSpan() source.Span { return n.Span }
func (n *ThrowStmt) stmtNode()             {}

type ReturnStmt struct {
	Span  source.Span
	Value Expr
}

func (n *ReturnStmt) NodeSpan() source.Span { return n.Span }
func (n *ReturnStmt) stmtNode()             {}

type CallStmt struct {
	Span source.Span
	Call *Call
}

func (n *CallStmt) NodeSpan() source.Span { return n.Span }
func (n *CallStmt) stmtNode()             {}

type MatchStmt struct {
	Span  source.Span
	Match *Match
}

func (n *MatchStmt) NodeSpan() source.Span { return n.Span }
func (n *MatchStmt) stmtNode()             {}

type Expr interface {
	Node
	exprNode()
}

type Atom interface {
	Expr
	ArmBody
	atomNode()
}

// Call は呼び出し（A 正規形のため引数は Atom のみ）。
type Call struct {
	Span       source.Span
	Decorators []*Decorator
	Callee     QualifiedName
	Args       []Atom
}

func (n *Call) NodeSpan() source.Span { return n.Span }
func (n *Call) exprNode()             {}
func (n *Call) armBodyNode()          {}

type NameAtom struct {
	Span source.Span
	// Name は Path。2 セグメント目以降は FieldName のため予約語も取りうる（res.op）。
	Name QualifiedName
}

func (n *NameAtom) NodeSpan() source.Span { return n.Span }
func (n *NameAtom) exprNode()             {}
func (n *NameAtom) atomNode()             {}
func (n *NameAtom) armBodyNode()          {}

type NoneAtom struct {
	Span source.Span
}

func (n *NoneAtom) NodeSpan() source.Span { return n.Span }
func (n *NoneAtom) exprNode()             {}
func (n *NoneAtom) atomNode()             {}
func (n *NoneAtom) armBodyNode()          {}

type RecordLit struct {
	Span   source.Span
	Fields []*RecordField
}

func (n *RecordLit) NodeSpan() source.Span { return n.Span }
func (n *RecordLit) exprNode()             {}
func (n *RecordLit) atomNode()             {}
func (n *RecordLit) armBodyNode()          {}

type ListLit struct {
	Span  source.Span
	Items []Atom
}

func (n *ListLit) NodeSpan() source.Span { return n.Span }
func (n *ListLit) exprNode()             {}
func (n *ListLit) atomNode()             {}
func (n *ListLit) armBodyNode()          {}

// Coalesce は "a ?? b"（右結合）。
type Coalesce struct {
	Span     source.Span
	Value    Atom
	Fallback Atom
}

func (n *Coalesce) NodeSpan() source.Span { return n.Span }
func (n *Coalesce) exprNode()             {}
func (n *Coalesce) atomNode()             {}
func (n *Coalesce) armBodyNode()          {}

// RecordField はレコードのフィールド。Value == nil は "{ item }" 略記（Name は予約語不可の Ident）。
type RecordField struct {
	Span  source.Span
	Name  Ident
	Value Atom
}

func (n *RecordField) NodeSpan() source.Span { return n.Span }

type Match struct {
	Span source.Span
	// Subject は対象（状態分類での match では nil）。
	Subject Atom
	// Classifier は by の後ろ。Builtin が true なら 1 要素の "list" / "nullable"。
	Classifier QualifiedName
	Builtin    bool
	Arms       []*MatchArm
	// Dropped は構文エラーで読み飛ばしたアームがあるか。
	Dropped bool
}

func (n *Match) NodeSpan() source.Span { return n.Span }
func (n *Match) exprNode()             {}

type ArmBody interface {
	Node
	armBodyNode()
}

type Throw struct {
	Span      source.Span
	Exception QualifiedName
	Args      []Atom
}

func (n *Throw) NodeSpan() source.Span { return n.Span }
func (n *Throw) armBodyNode()          {}

// ArmBlock はアームのブロック（末尾文は *ThrowStmt になりうる）。
type ArmBlock struct {
	Span  source.Span
	Block *Block
}

func (n *ArmBlock) NodeSpan() source.Span { return n.Span }
func (n *ArmBlock) armBodyNode()          {}

type MatchArm struct {
	Span     source.Span
	Cases    []Ident
	Else     bool
	ElseSpan source.Span
	Body     ArmBody
}

func (n *MatchArm) NodeSpan() source.Span { return n.Span }
