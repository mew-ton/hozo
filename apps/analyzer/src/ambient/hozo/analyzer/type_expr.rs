#![allow(clippy::large_enum_variant)]

use super::*;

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
    Record(ArgRecord),
}

/// `{` から `}` までの、名前と値の並び。
#[derive(Debug, Clone, PartialEq)]
pub struct ArgRecord {
    pub fields: Vec<ArgField>,
    pub range: hozo_common::generated::Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArgField {
    pub name: Token,
    pub value: ArgValue,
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
