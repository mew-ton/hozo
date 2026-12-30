#![allow(clippy::large_enum_variant)]

use super::*;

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
    /// `ambient of 型` の型。
    pub of: Option<TypeExpr>,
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
    /// `@deprecated(…)` の、括弧の中の文字列のリテラル。
    pub deprecated: Option<Token>,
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
    /// `@deprecated(…)` の、括弧の中の文字列のリテラル。
    pub deprecated: Option<Token>,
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
    /// 呼び出しの前に書いたデコレータの適用（書いた順）。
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
