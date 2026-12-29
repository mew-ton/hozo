#![allow(clippy::large_enum_variant)]

use super::*;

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
