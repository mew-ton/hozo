//! 名前空間 `hozo.analyzer` の `ambient` の型（RUST_REQ4）。
//!
//! 宣言一つの未解決構文木（`Tree`）と各段の結果型（`Scoped`・`Headed`・`Wired`）、判定単位（`Code`）、名前の段の材料（`Names`）を置く。
//! 各ノードの `range` は `ANALYZER_REQ8` に従う。
//! 和の型は読み取り時に一度構築して移動するだけなので、選択肢を `Box` で包まずに保持する。

#![allow(clippy::large_enum_variant)]

use crate::generated::Token;

pub use crate::headed::Headed;
pub use crate::names::Names;
pub use crate::scoped::Scoped;
pub use crate::valid::Code;
pub use crate::wired::Wired;

/// 未解決の型の式。
#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub prefix: TypePrefix,
    /// 後置の `[]` と `?`（書いた順。`[]` は `[` の字句）。
    pub suffixes: Vec<Token>,
    /// `on` による絞り込みケース名（書いた順）。
    pub cases: Vec<Token>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypePrefix {
    Named(Token),
    Literal(Token),
    Shaped(Box<ShapedType>),
}

/// `list<T>`・`nullable<T>`・`single<T>` の型。
#[derive(Debug, Clone, PartialEq)]
pub struct ShapedType {
    pub shape: Token,
    pub inner: TypeExpr,
}

/// 型の式、または位置固有の予約語（`void`・`never`・`else`・`none`・`any`）。
#[derive(Debug, Clone, PartialEq)]
pub enum TypeOrKeyword {
    Keyword(Token),
    Typed(TypeExpr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArgValue {
    /// `|` 区切りの項（リテラルまたは名前）。
    Terms(Vec<Token>),
    List(ArgList),
}

/// `[` から `]` までの、値の並び。
#[derive(Debug, Clone, PartialEq)]
pub struct ArgList {
    pub items: Vec<ArgValue>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    /// 位置引数では `None`。
    pub name: Option<Token>,
    pub value: ArgValue,
}

/// デコレータ適用（別名宣言の `=` 以降もこの形）。
#[derive(Debug, Clone, PartialEq)]
pub struct Decorator {
    pub name: Token,
    pub args: Vec<Arg>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Modifiers {
    pub doc: Option<Token>,
    /// デコレータ適用（核の印 `CoreMark` は含まない）。
    pub decorators: Vec<Decorator>,
    pub exported: Option<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub modifiers: Modifiers,
    pub name: Token,
    pub type_: TypeExpr,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    pub modifiers: Modifiers,
    /// `override` の字句。
    pub keyword: Token,
    pub name: Token,
    /// `:` 以降の型または `never`。省略時は `None`。
    pub type_: Option<TypeOrKeyword>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Index {
    pub name: Token,
    pub key: TypeExpr,
    pub value: TypeExpr,
    pub range: hozo_common::generated::Range,
}

/// model 本体の要素（`Index` は他と混在しない）。
#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    Field(Field),
    Override(Override),
    Index(Index),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelDecl {
    pub modifiers: Modifiers,
    pub name: Token,
    pub base: Option<Token>,
    pub members: Vec<Member>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScalarDecl {
    pub modifiers: Modifiers,
    pub ambient: Option<Token>,
    pub name: Token,
    pub base: Option<TypeExpr>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArmType {
    Typed(TypeExpr),
    Inline(InlineModel),
}

/// union のアームに、その場で書いた model。
#[derive(Debug, Clone, PartialEq)]
pub struct InlineModel {
    pub members: Vec<Member>,
    /// `{` から `}` まで。
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnionMember {
    /// 説明コメントのみ許容。
    pub modifiers: Modifiers,
    pub name: Token,
    /// 名前のみのメンバーでは `None`。
    pub type_: Option<ArmType>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnionDecl {
    pub modifiers: Modifiers,
    pub name: Token,
    pub members: Vec<UnionMember>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateDecl {
    pub modifiers: Modifiers,
    pub name: Token,
    pub type_: TypeExpr,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbientDecl {
    pub modifiers: Modifiers,
    pub name: Token,
    pub type_: TypeExpr,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub decorators: Vec<Decorator>,
    pub name: Token,
    pub type_: TypeExpr,
    pub range: hozo_common::generated::Range,
}

/// `throws` 節（効果の `EffectThrows` は `EffectType.throws` で持つ）。
#[derive(Debug, Clone, PartialEq)]
pub struct ThrowsClause {
    /// `op` の節では常に `None`。
    pub outer: Option<Token>,
    pub exceptions: Vec<Token>,
    /// `prevents` / `keeps` の語。
    pub relations: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatchesClause {
    pub exceptions: Vec<Token>,
    /// `recovers` / `halts` / `ignores`。
    pub handling: Token,
    /// `halts` の対象名。
    pub target: Option<Token>,
}

/// 関数の節（op には `Catches`・`ImplicitCalls` がなく、decorator には `Calls` がない）。
#[derive(Debug, Clone, PartialEq)]
pub enum Clause {
    Throws(ThrowsClause),
    Catches(CatchesClause),
    Reads(Vec<Token>),
    Effects(Vec<Token>),
    Calls(Vec<Token>),
    /// `implicit` の字句と、相手の名前。
    ImplicitCalls(Token, Vec<Token>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnType {
    pub returns: Option<TypeOrKeyword>,
    pub clauses: Vec<Clause>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpDecl {
    pub modifiers: Modifiers,
    /// `@extern` の引数文字列リテラル。
    pub location: Option<Token>,
    pub implicit: Option<Token>,
    pub name: Token,
    pub params: Vec<Param>,
    pub type_: Option<FnType>,
    pub body: Option<Block>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadType {
    pub returns: Option<TypeOrKeyword>,
    /// `reads` の対象状態名（`implicit read fn` では `None`）。
    pub target: Option<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadDecl {
    pub modifiers: Modifiers,
    pub implicit: Option<Token>,
    pub name: Token,
    pub params: Vec<Param>,
    pub type_: ReadType,
    pub range: hozo_common::generated::Range,
}

/// 組み込み効果と行遷移。
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltinEffect {
    /// 状態名と操作の単一字句（例: `orders.put`）。
    pub target: Token,
    /// 行遷移の `as` 以降（ケース名または `else`）。
    pub row: Option<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub subject: Token,
    /// 遷移前ケース（ケース名の並びまたは `any`）。
    pub before: Vec<Token>,
    /// 遷移後ケース（ケース名の並びまたは `any`）。
    pub after: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EffectTarget {
    Builtin(BuiltinEffect),
    Transition(Transition),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectType {
    pub returns: Option<TypeOrKeyword>,
    pub throws: Vec<Token>,
    /// 効果の宛先（`implicit effect fn` では `None`）。
    pub target: Option<EffectTarget>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectDecl {
    pub modifiers: Modifiers,
    pub implicit: Option<Token>,
    pub name: Token,
    pub params: Vec<Param>,
    pub type_: EffectType,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionDecl {
    pub modifiers: Modifiers,
    pub name: Token,
    pub params: Vec<Param>,
    pub shape: Option<TypeExpr>,
    pub body: Option<Block>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClassifySubject {
    Never(Token),
    /// `any exception` の `any` 字句。
    AnyException(Token),
    Types(Vec<TypeExpr>),
}

/// `Type as (Type | else | none)`。
#[derive(Debug, Clone, PartialEq)]
pub struct ValueTyping {
    pub subject: TypeExpr,
    pub type_: TypeOrKeyword,
    pub range: hozo_common::generated::Range,
}

/// `any exception as (ExcRef | ... | else)`。
#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionTyping {
    pub exceptions: Vec<Token>,
    pub rest: Option<Token>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CaseTyping {
    Value(ValueTyping),
    Exception(ExceptionTyping),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassifyCase {
    pub modifiers: Modifiers,
    pub name: Token,
    pub typings: Vec<CaseTyping>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassifyDecl {
    pub modifiers: Modifiers,
    pub name: Token,
    pub subject: ClassifySubject,
    pub cases: Vec<ClassifyCase>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseKind {
    /// `of` 以降（型の式・`any`・`never`）。絞り込みケースは `TypeExpr.cases` に入る。
    pub subject: Option<TypeOrKeyword>,
}

/// 引数の種類（`AnyKind`）と付け先（`Target`）の共通表現。
#[derive(Debug, Clone, PartialEq)]
pub enum KindRef {
    Word(Token),
    /// 付け先の `read fn`・`effect fn`（種類の語と `fn`）。
    Function(Token, Token),
    Case(CaseKind),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnyType {
    pub kind: KindRef,
    /// `on` 以降の状態名と操作の単一字句（`CaseKind` では常に `None`）。
    pub on: Option<Token>,
    /// 末尾の `?`（引数省略可の印）。`RestType`・`Target` では常に `None`。
    ///
    /// `case of 型` では末尾の `?` 一つがこの印になり、`TypeExpr.suffixes` には入らない
    /// （`any case of M??` は `?` 一つが型に残る）。`on` の前の `?` の扱いは未決（#733）。
    pub optional: Option<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamType {
    Any(AnyType),
    Types(Vec<TypeExpr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecoratorParam {
    pub name: Token,
    pub type_: ParamType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDecorator {
    pub modifiers: Modifiers,
    /// 核の印（`@` の後ろの名前）。
    pub marks: Vec<Token>,
    pub implicit: Option<Token>,
    pub name: Token,
    /// 包む関数の引数名。
    pub wrapped: Option<Token>,
    pub params: Vec<DecoratorParam>,
    pub rest: Option<DecoratorParam>,
    pub clauses: Vec<Clause>,
    pub body: Option<Block>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForDecorator {
    pub modifiers: Modifiers,
    /// 核の印（`@` の後ろの名前）。
    pub marks: Vec<Token>,
    pub name: Token,
    pub params: Vec<DecoratorParam>,
    pub rest: Option<DecoratorParam>,
    pub targets: Vec<KindRef>,
    /// `implicit calls` 節のみ。
    pub clauses: Vec<Clause>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AliasDecorator {
    pub modifiers: Modifiers,
    pub name: Token,
    pub target: Decorator,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DecoratorDecl {
    Fn(FnDecorator),
    For(ForDecorator),
    Alias(AliasDecorator),
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindDecl {
    pub name: Token,
    pub target: Token,
    /// `*` または `**`。
    pub wildcard: Token,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub decorators: Vec<Decorator>,
    pub name: Token,
    pub args: Vec<Atom>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordField {
    /// フィールド名（値省略形では値の名前も兼ねる）。
    pub name: Token,
    /// 値省略形（`{ item }`）では `None`。
    pub value: Option<Atom>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordLit {
    pub fields: Vec<RecordField>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListLit {
    pub items: Vec<Atom>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Primary {
    Path(Token),
    Literal(Token),
    None(Token),
    Record(RecordLit),
    List(ListLit),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Atom {
    /// `??` で区切った項（1 つ以上）。
    pub terms: Vec<Primary>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Throw {
    /// 例外名、または `catch` で受けた例外名。
    pub exception: Token,
    pub args: Vec<Atom>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArmBody {
    Call(Call),
    Atom(Atom),
    Throw(Throw),
    Block(Block),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub cases: Vec<Token>,
    pub body: ArmBody,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElseArm {
    pub body: ArmBody,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArms {
    pub arms: Vec<MatchArm>,
    pub rest: Option<ElseArm>,
    /// 木に入らなかったアームの先頭字句（ANALYZER_REQ13）。
    pub unread: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    /// `match (by C)` では `None`。
    pub subject: Option<Atom>,
    /// 分類名（`list`・`nullable` を含む）。
    pub classifier: Token,
    pub body: MatchArms,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Call(Call),
    Match(Match),
    Atom(Atom),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValName {
    pub name: Token,
    pub type_: Option<TypeExpr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValDecl {
    pub names: Vec<ValName>,
    pub value: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assign {
    pub name: Token,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collect {
    pub name: Token,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Arm {
    Block(Block),
    /// 単文アーム（`Assign`・`Collect`・`Call`・`Match`・`Disjoint`・`For`）。
    Single(Stmt),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Disjoint {
    pub arms: Vec<Arm>,
    /// 木に入らなかったアームの先頭字句（ANALYZER_REQ13）。
    pub unread: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct For {
    pub disjoint: Option<Token>,
    pub variable: Token,
    pub source: Atom,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatchArms {
    pub classifier: Token,
    pub body: MatchArms,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Handler {
    Block(Block),
    Arms(CatchArms),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Try {
    pub body: Block,
    pub caught: Token,
    pub handler: Handler,
    /// `catch` 字句から閉じ `}` まで。
    pub catching: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtForm {
    Val(ValDecl),
    Assign(Assign),
    Collect(Collect),
    Return(Expr),
    Call(Call),
    Match(Match),
    Disjoint(Disjoint),
    For(For),
    Try(Try),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub form: StmtForm,
    /// 文の先頭から末尾の `;`（省略時は最後の `}`）まで。
    pub range: hozo_common::generated::Range,
}

/// 文の並び（`Block`・`ArmBlock`・`CatchBlock`）。
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// 末尾の `throw` 文を除く文の並び。
    pub statements: Vec<Stmt>,
    /// 末尾の `throw` 文（`ArmBlock`・`CatchBlock` のみ）。
    pub closing: Option<Throw>,
    /// 木に入らなかった文の先頭字句（ANALYZER_REQ13）。
    pub unread: Vec<Token>,
    pub range: hozo_common::generated::Range,
}

/// 宣言一つの未解決の構文木。
#[derive(Debug, Clone, PartialEq)]
pub enum Tree {
    Model(ModelDecl),
    Scalar(ScalarDecl),
    Union(UnionDecl),
    State(StateDecl),
    Ambient(AmbientDecl),
    Op(OpDecl),
    Read(ReadDecl),
    Effect(EffectDecl),
    Exception(ExceptionDecl),
    Classify(ClassifyDecl),
    Decorator(DecoratorDecl),
    Bind(BindDecl),
}
