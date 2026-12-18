//! 名前空間 `hozo.analyzer` の `ambient` の型（`spec/analyzer.hozo`）の置き場（`plugins/rust/spec/rust.hozo` の
//! `Requirement.RUST_REQ4` の「ambient の型」）。
//!
//! - `Tree` と、その中の型: 宣言一つの、解決の前の木。形は、`main/spec/grammar.hozo` の、宣言の生成規則の写し（決定 ANALYZER_ADR16）。
//!   名前は、書いたままの字句で、どの宣言を指すかは、決めていない。
//! - `Scoped`、`Headed`、`Wired`: 段の結果。中身は、段ごとのモジュールが持つ。
//! - `Code`: 誤りを閉じ込める単位一つ。単位の種類と、読み方は、`valid` が持つ。
//!
//! 和の型は、選択肢の型を、箱に入れずに持つ（`grammar.md` の生成規則の選択肢を、そのまま写す）。木は、読んだときに一度作って
//! 動かすだけなので、選択肢の大きさの差は、問わない。

#![allow(clippy::large_enum_variant)]

use crate::generated::Token;

pub use crate::headed::Headed;
pub use crate::scoped::Scoped;
pub use crate::valid::Code;
pub use crate::wired::Wired;

/// TypeExpr は型の式（`main/spec/grammar.hozo`「型」の `Type`）。名前は、書いたままで、どの宣言を指すかは、決めていない
#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    /// 頭（`TypePrefix`）
    pub prefix: TypePrefix,
    /// 後ろに付く `[]` と `?`。書いた順。`[]` は、`[` の字句
    pub suffixes: Vec<Token>,
    /// 絞り込み（`OnType`）のケースの名前（`CaseRef`）。書いた順。`on` を書いていなければ、空
    pub cases: Vec<Token>,
    /// 型の式の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// TypePrefix は型の式の頭（`TypePrefix`）
#[derive(Debug, Clone, PartialEq)]
pub enum TypePrefix {
    /// 名前: 核の型（`CoreType`）か、宣言した型（`QualifiedName`）
    Named(Token),
    /// リテラルの型（`LiteralType`）のリテラル
    Literal(Token),
    /// 形の語と、その中の型
    Shaped(Box<ShapedType>),
}

/// ShapedType は形の語で書いた型: `list<T>`、`nullable<T>`、`single<T>`
#[derive(Debug, Clone, PartialEq)]
pub struct ShapedType {
    /// 形の語
    pub shape: Token,
    /// `<` と `>` の間の型
    pub inner: TypeExpr,
}

/// TypeOrKeyword は型の式か、その位置でだけ意味を持つ語。書ける語は、位置で決まる: 戻り値の型（`ReturnType`）は `void` と `never`、`Override`
/// の型は `never`、`ValueTyping` の `as` の後ろは `else` と `none`、`CaseKind` の `of` の後ろは `any` と `never`。
#[derive(Debug, Clone, PartialEq)]
pub enum TypeOrKeyword {
    /// その位置でだけ意味を持つ語
    Keyword(Token),
    /// 型の式
    Typed(TypeExpr),
}

/// ArgValue はデコレータの適用の、引数の値（`ArgValue`）
#[derive(Debug, Clone, PartialEq)]
pub enum ArgValue {
    /// `ArgTerm { "|" ArgTerm }`: リテラルか、名前の字句。書いた順
    Terms(Vec<Token>),
    /// `[` と `]` の間の値。書いた順
    List(Vec<ArgValue>),
}

/// Arg はデコレータの適用の、引数一つ（`Arg`）
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    /// 引数の名前。位置で渡す引数は、ない
    pub name: Option<Token>,
    /// 値
    pub value: ArgValue,
}

/// Decorator はデコレータの適用（`Decorator`）。名前付きのデコレータの宣言の、`=` の後ろ（`DecoratorRef Args`）も、この形
#[derive(Debug, Clone, PartialEq)]
pub struct Decorator {
    /// 適用の名前（`DecoratorRef`）
    pub name: Token,
    /// 引数（`Args`）。書いた順。括弧を書いていなければ、空
    pub args: Vec<Arg>,
    /// 適用の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// Modifiers は修飾: 宣言と、本体の要素の前に書くもの（`[ DocComment ] { Decorator } [ "export" ]`）
#[derive(Debug, Clone, PartialEq)]
pub struct Modifiers {
    /// 説明のコメント。書いていなければ、ない
    pub doc: Option<Token>,
    /// デコレータの適用。書いた順。デコレータの宣言の核の印（`CoreMark`）は、入らない
    pub decorators: Vec<Decorator>,
    /// `export`。書いていなければ、ない
    pub exported: Option<Token>,
}

/// Field は `Field`
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub modifiers: Modifiers,
    /// フィールドの名前
    pub name: Token,
    /// 型
    pub type_: TypeExpr,
    /// 要素の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// Override は `Override`
#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    pub modifiers: Modifiers,
    /// 元の model のフィールドの名前
    pub name: Token,
    /// `:` の後ろ: 型の式か、`never`。書いていなければ、ない
    pub type_: Option<TypeOrKeyword>,
    /// 要素の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// Index は `Index`
#[derive(Debug, Clone, PartialEq)]
pub struct Index {
    /// キーの、説明のための名前
    pub name: Token,
    /// キーの型
    pub key: TypeExpr,
    /// 値の型
    pub value: TypeExpr,
    /// 要素の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// Member は model の本体（`ModelBody`）の中の要素。`Index` は、ほかの要素と並ばない
#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    Field(Field),
    Override(Override),
    Index(Index),
}

/// ModelDecl は `ModelDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct ModelDecl {
    pub modifiers: Modifiers,
    /// model の名前
    pub name: Token,
    /// `extends` の後ろの名前。書いていなければ、ない
    pub base: Option<Token>,
    /// 本体の要素のうち、誤りのなかったもの。書いた順
    pub members: Vec<Member>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ScalarDecl は `ScalarDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct ScalarDecl {
    pub modifiers: Modifiers,
    /// `ambient`。書いていなければ、ない
    pub ambient: Option<Token>,
    /// scalar の名前
    pub name: Token,
    /// `extends` の後ろの型。`ambient` の形で、`extends` を書いていなければ、ない
    pub base: Option<TypeExpr>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ArmType はアームの型（`ArmType`）
#[derive(Debug, Clone, PartialEq)]
pub enum ArmType {
    /// 型の式
    Typed(TypeExpr),
    /// その場で書く model（`ModelBody`）の要素のうち、誤りのなかったもの。書いた順
    Inline(Vec<Member>),
}

/// UnionMember は `UnionMember`
#[derive(Debug, Clone, PartialEq)]
pub struct UnionMember {
    /// 修飾。書けるのは、説明のコメントだけ
    pub modifiers: Modifiers,
    /// アームの名前か、名前だけのメンバーの名前（`QualifiedName`）
    pub name: Token,
    /// `:` の後ろ。名前だけのメンバーは、ない
    pub type_: Option<ArmType>,
    /// 要素の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// UnionDecl は `UnionDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct UnionDecl {
    pub modifiers: Modifiers,
    /// union の名前
    pub name: Token,
    /// メンバーのうち、誤りのなかったもの。書いた順
    pub members: Vec<UnionMember>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// StateDecl は `StateDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct StateDecl {
    pub modifiers: Modifiers,
    /// 状態の名前
    pub name: Token,
    /// 型
    pub type_: TypeExpr,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// AmbientDecl は `AmbientDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct AmbientDecl {
    pub modifiers: Modifiers,
    /// 名前
    pub name: Token,
    /// 型
    pub type_: TypeExpr,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// Param は引数一つ（`OpParam`）
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// 引数へのデコレータの適用。書いた順
    pub decorators: Vec<Decorator>,
    /// 引数の名前
    pub name: Token,
    /// 型
    pub type_: TypeExpr,
    /// 引数の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ThrowsClause は `ThrowsClause`。効果の `EffectThrows` は、この形にしない（`EffectType.throws`）
#[derive(Debug, Clone, PartialEq)]
pub struct ThrowsClause {
    /// `outer`。書いていなければ、ない。op の節では、いつも、ない
    pub outer: Option<Token>,
    /// 例外の名前（`ExcRef`）。書いた順
    pub exceptions: Vec<Token>,
    /// 関係（`Relation`）の頭の語（`prevents` か `keeps`）。書いた順
    pub relations: Vec<Token>,
}

/// CatchesClause は `CatchesClause`
#[derive(Debug, Clone, PartialEq)]
pub struct CatchesClause {
    /// 例外の名前（`ExcRef`）。書いた順
    pub exceptions: Vec<Token>,
    /// 受けた後の語: `recovers` か、`halts` か、`ignores`
    pub handling: Token,
    /// `halts` の後ろの名前。`halts` でなければ、ない
    pub target: Option<Token>,
}

/// Clause は節（`OpClause` と `DecoratorClause`）。op の関数の型に、`Catches` と `ImplicitCalls` は、ない。デコレータの宣言に、
/// `Calls` は、ない
#[derive(Debug, Clone, PartialEq)]
pub enum Clause {
    Throws(ThrowsClause),
    Catches(CatchesClause),
    /// `reads` の節の要素（`ReadElem`）。書いた順
    Reads(Vec<Token>),
    /// `effects` の節の要素（`EffectElem`）。書いた順
    Effects(Vec<Token>),
    /// op の `calls` の節の要素（`CallTarget`）。書いた順
    Calls(Vec<Token>),
    /// デコレータの宣言の `implicit calls` の節（`ImplicitCallsClause`）の要素（`CallTarget`）。書いた順
    ImplicitCalls(Vec<Token>),
}

/// FnType は op の関数の型: `OpDecl` の、`:` の後ろから、`;` か本体の前まで
#[derive(Debug, Clone, PartialEq)]
pub struct FnType {
    /// 戻り値の型。書いていなければ、ない
    pub returns: Option<TypeOrKeyword>,
    /// 節。書いた順
    pub clauses: Vec<Clause>,
}

/// OpDecl は `OpDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct OpDecl {
    pub modifiers: Modifiers,
    /// 核の印 `@extern`（`OpMark`）の引数の文字列のリテラル。書いていなければ、ない
    pub location: Option<Token>,
    /// `implicit`。書いていなければ、ない
    pub implicit: Option<Token>,
    /// op の名前
    pub name: Token,
    /// 引数。書いた順
    pub params: Vec<Param>,
    /// `:` の後ろ。書いていなければ、ない
    pub type_: Option<FnType>,
    /// 本体（`Block`）。`;` で終わる宣言では、ない
    pub body: Option<Block>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ReadType は read の関数の型: `ReadDecl` の、`:` の後ろ
#[derive(Debug, Clone, PartialEq)]
pub struct ReadType {
    /// 戻り値の型。書いていなければ、ない
    pub returns: Option<TypeOrKeyword>,
    /// `reads` の後ろの、状態の名前。`implicit read fn` では、ない
    pub target: Option<Token>,
}

/// ReadDecl は `ReadDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct ReadDecl {
    pub modifiers: Modifiers,
    /// `implicit`。書いていなければ、ない
    pub implicit: Option<Token>,
    /// read の名前
    pub name: Token,
    /// 引数。書いた順
    pub params: Vec<Param>,
    /// `:` の後ろ
    pub type_: ReadType,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// BuiltinEffect は `BuiltinEffect` と、その後ろの `RowClause`
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltinEffect {
    /// 状態の名前と操作（`QualifiedName "." StateOp`）。字句一つ（`orders.put`）
    pub target: Token,
    /// 行の遷移（`RowClause`）の、`as` の後ろ: ケースの名前（`RowCase`）か、`else`。書いていなければ、ない
    pub row: Option<Token>,
}

/// Transition は `Transition`
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    /// 状態か、状態の分類の名前
    pub subject: Token,
    /// 前のケース（`CaseSet`）: ケースの名前の並びか、`any` 一つ
    pub before: Vec<Token>,
    /// 後のケース（`CaseSet`）: ケースの名前の並びか、`any` 一つ
    pub after: Vec<Token>,
}

/// EffectTarget は効果の宛先: `effects` の後ろ
#[derive(Debug, Clone, PartialEq)]
pub enum EffectTarget {
    Builtin(BuiltinEffect),
    Transition(Transition),
}

/// EffectType は効果の関数の型: `EffectDecl` の、`:` の後ろ
#[derive(Debug, Clone, PartialEq)]
pub struct EffectType {
    /// 戻り値の型。書いていなければ、ない
    pub returns: Option<TypeOrKeyword>,
    /// `throws` の後ろの、例外の名前（`EffectThrows`）。書いた順。書いていなければ、空
    pub throws: Vec<Token>,
    /// 宛先。`implicit effect fn` では、ない
    pub target: Option<EffectTarget>,
}

/// EffectDecl は `EffectDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct EffectDecl {
    pub modifiers: Modifiers,
    /// `implicit`。書いていなければ、ない
    pub implicit: Option<Token>,
    /// 効果の名前
    pub name: Token,
    /// 引数。書いた順
    pub params: Vec<Param>,
    /// `:` の後ろ。`:` を書かない `implicit effect fn` では、戻り値も、例外も、宛先も、ない
    pub type_: EffectType,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ExceptionDecl は `ExceptionDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionDecl {
    pub modifiers: Modifiers,
    /// 例外の名前
    pub name: Token,
    /// 引数。書いた順。括弧を書いていなければ、空
    pub params: Vec<Param>,
    /// 形: `:` の後ろの型。書いていなければ、ない
    pub shape: Option<TypeExpr>,
    /// 形の値を作る本体（`Block`）。形を書いていなければ、ない。形を書いていれば、ある
    pub body: Option<Block>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ClassifySubject は分類の対象（`ClassifySubject`）
#[derive(Debug, Clone, PartialEq)]
pub enum ClassifySubject {
    /// `never`
    Never(Token),
    /// `any exception` の `any`
    AnyException(Token),
    /// 型の式の並び。書いた順
    Types(Vec<TypeExpr>),
}

/// ValueTyping は `CaseTyping` の一つ目の形: `Type "as" ( Type | "else" | "none" )`
#[derive(Debug, Clone, PartialEq)]
pub struct ValueTyping {
    /// `as` の前
    pub subject: TypeExpr,
    /// `as` の後ろ: 型の式か、`else` か、`none`
    pub type_: TypeOrKeyword,
    /// `CaseTyping` の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ExceptionTyping は `CaseTyping` の二つ目の形: `"any" "exception" "as" ( ExcRef { "|" ExcRef } | "else" )`
#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionTyping {
    /// 例外の名前（`ExcRef`）。書いた順。`else` を書いたケースは、空
    pub exceptions: Vec<Token>,
    /// `else`。例外の名前を書いたケースは、ない
    pub rest: Option<Token>,
    /// `CaseTyping` の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// CaseTyping は `CaseTyping`
#[derive(Debug, Clone, PartialEq)]
pub enum CaseTyping {
    Value(ValueTyping),
    Exception(ExceptionTyping),
}

/// ClassifyCase は `ClassifyCase`
#[derive(Debug, Clone, PartialEq)]
pub struct ClassifyCase {
    pub modifiers: Modifiers,
    /// ケースの名前
    pub name: Token,
    /// `:` の後ろの `CaseTyping`。書いた順。書いていなければ、空
    pub typings: Vec<CaseTyping>,
    /// 要素の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ClassifyDecl は `ClassifyDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct ClassifyDecl {
    pub modifiers: Modifiers,
    /// 分類の名前
    pub name: Token,
    /// `of` の後ろ
    pub subject: ClassifySubject,
    /// ケースのうち、誤りのなかったもの。書いた順
    pub cases: Vec<ClassifyCase>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// CaseKind は `CaseKind`
#[derive(Debug, Clone, PartialEq)]
pub struct CaseKind {
    /// `of` の後ろ: 型の式か、`any` か、`never`。`of` を書いていなければ、ない。型の式は、絞り込み（`OnType`）までの全体で、
    /// 絞り込みのケースは、`TypeExpr.cases`（`case of M on K.A`）
    pub subject: Option<TypeOrKeyword>,
}

/// KindRef は宣言の種類を言う所: 引数の種類（`AnyKind`）と、付ける先（`Target`）
#[derive(Debug, Clone, PartialEq)]
pub enum KindRef {
    /// 種類の語（`op`、`model`、`field` など）
    Word(Token),
    /// 付ける先の `read fn` と `effect fn`: 種類の語と、`fn`
    Function(Token, Token),
    /// 分類のケース
    Case(CaseKind),
}

/// AnyType は `AnyType` と、その後ろの `?`
#[derive(Debug, Clone, PartialEq)]
pub struct AnyType {
    /// `any` の後ろの種類
    pub kind: KindRef,
    /// `on` の後ろの、状態の名前と操作（`QualifiedName "." StateOp`）。字句一つ。書いていなければ、ない。種類が `CaseKind` なら、
    /// いつも、ない
    pub on: Option<Token>,
    /// いちばん後ろの `?`（`ParamType` の、引数を省ける印）。書いていなければ、ない。
    ///
    /// 種類が `case of 型` なら、型の式の、いちばん後ろの `?` 一つが、この印で、`CaseKind.subject` の `TypeExpr.suffixes` には、
    /// 入らない（`any case of M?` の対象は `M`。`any case of M??` は、`?` 一つが、型に残る）。絞り込みを書いた型には、この印を
    /// 書けない: `on` の後ろに `?` は続かない（`any case of M on K.A?` は、順序の違反）。`on` の前の `?`（`any case of M? on K.A`）の読み方は、未決: #643。残りの引数の型（`RestType`）と、付ける先
    /// （`Target`）では、いつも、ない。
    pub optional: Option<Token>,
}

/// ParamType はデコレータの引数の型（`ParamType` と `RestType`）
#[derive(Debug, Clone, PartialEq)]
pub enum ParamType {
    Any(AnyType),
    /// `Type { "|" Type }`。書いた順
    Types(Vec<TypeExpr>),
}

/// DecoratorParam はデコレータの引数一つ（`Param` と `RestParam`）
#[derive(Debug, Clone, PartialEq)]
pub struct DecoratorParam {
    /// 引数の名前
    pub name: Token,
    /// 型
    pub type_: ParamType,
}

/// FnDecorator は `DecoratorDecl` の一つ目の形: `decorator fn`
#[derive(Debug, Clone, PartialEq)]
pub struct FnDecorator {
    pub modifiers: Modifiers,
    /// 核の印（`CoreMark`）: `@` の後ろの、印の名前の字句。書いた順
    pub marks: Vec<Token>,
    /// `implicit`。書いていなければ、ない
    pub implicit: Option<Token>,
    /// デコレータの名前
    pub name: Token,
    /// 包んだ関数の引数（`WrappedParam`）の名前。書いていなければ、ない
    pub wrapped: Option<Token>,
    /// 引数（`Param`）。書いた順
    pub params: Vec<DecoratorParam>,
    /// 残りの引数（`RestParam`）。書いていなければ、ない
    pub rest: Option<DecoratorParam>,
    /// 節（`DecoratorClause`）。書いた順
    pub clauses: Vec<Clause>,
    /// 本体（`Block`）。`;` で終わる宣言では、ない
    pub body: Option<Block>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// ForDecorator は `DecoratorDecl` の二つ目の形: `for` の形
#[derive(Debug, Clone, PartialEq)]
pub struct ForDecorator {
    pub modifiers: Modifiers,
    /// 核の印（`CoreMark`）: `@` の後ろの、印の名前の字句。書いた順
    pub marks: Vec<Token>,
    /// デコレータの名前
    pub name: Token,
    /// 引数（`Param`）。書いた順。括弧を書いていなければ、空
    pub params: Vec<DecoratorParam>,
    /// 残りの引数（`RestParam`）。書いていなければ、ない
    pub rest: Option<DecoratorParam>,
    /// 付ける先（`Target`）。書いた順
    pub targets: Vec<KindRef>,
    /// 節（`ImplicitCallsClause`）。書いた順。`Clause.ImplicitCalls` だけ
    pub clauses: Vec<Clause>,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// AliasDecorator は `DecoratorDecl` の三つ目の形: 名前付きのデコレータ
#[derive(Debug, Clone, PartialEq)]
pub struct AliasDecorator {
    pub modifiers: Modifiers,
    /// デコレータの名前
    pub name: Token,
    /// `=` の後ろの適用（`DecoratorRef Args`）
    pub target: Decorator,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// DecoratorDecl は `DecoratorDecl`
#[derive(Debug, Clone, PartialEq)]
pub enum DecoratorDecl {
    Fn(FnDecorator),
    For(ForDecorator),
    Alias(AliasDecorator),
}

/// BindDecl は `BindDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct BindDecl {
    /// 状態の名前
    pub name: Token,
    /// `to` の後ろの、名前空間の名前
    pub target: Token,
    /// `*` か `**`
    pub wildcard: Token,
    /// 宣言の範囲（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub range: hozo_common::generated::Range,
}

/// Call は `Call`: 呼び出し
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// 呼ぶものの名前（`QualifiedName`）
    pub name: Token,
    /// 引数。書いた順。書いていなければ、空
    pub args: Vec<Atom>,
    /// 名前から、`)` まで
    pub range: hozo_common::generated::Range,
}

/// RecordField は `RecordField`
#[derive(Debug, Clone, PartialEq)]
pub struct RecordField {
    /// フィールドの名前。値を省いた形では、値の名前でもある
    pub name: Token,
    /// `:` の後ろの値。値を省いた形（`{ item }`）では、ない
    pub value: Option<Atom>,
}

/// RecordLit はレコードリテラル（`RecordLit`）
#[derive(Debug, Clone, PartialEq)]
pub struct RecordLit {
    /// フィールド。書いた順。`{ }` は、空
    pub fields: Vec<RecordField>,
    /// `{` から、`}` まで
    pub range: hozo_common::generated::Range,
}

/// ListLit は並びのリテラル（`ListLit`）
#[derive(Debug, Clone, PartialEq)]
pub struct ListLit {
    /// 要素。書いた順。`[]` は、空
    pub items: Vec<Atom>,
    /// `[` から、`]` まで
    pub range: hozo_common::generated::Range,
}

/// Primary は `Primary`
#[derive(Debug, Clone, PartialEq)]
pub enum Primary {
    /// 値を書く位置の名前（`Path`）。字句一つ
    Path(Token),
    /// リテラルの字句
    Literal(Token),
    /// `none` の字句
    None(Token),
    Record(RecordLit),
    List(ListLit),
}

/// Atom は `Atom`
#[derive(Debug, Clone, PartialEq)]
pub struct Atom {
    /// `??` で区切った項。書いた順。一つ以上。後ろの項は、その前の項に値がないときの値
    pub terms: Vec<Primary>,
}

/// Throw は `Throw`
#[derive(Debug, Clone, PartialEq)]
pub struct Throw {
    /// 例外の名前か、`catch` が受けた例外の名前
    pub exception: Token,
    /// 引数。書いた順。丸括弧を書いていなければ、空
    pub args: Vec<Atom>,
    /// `throw` から、名前か、`)` まで
    pub range: hozo_common::generated::Range,
}

/// ArmBody はアームの本体（`ArmBody`）
#[derive(Debug, Clone, PartialEq)]
pub enum ArmBody {
    Call(Call),
    Atom(Atom),
    Throw(Throw),
    /// `ArmBlock`
    Block(Block),
}

/// MatchArm は `MatchArm`
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    /// 受けるケースの名前。書いた順。一つ以上
    pub cases: Vec<Token>,
    pub body: ArmBody,
    /// 最初のケースの名前から、アームの終わりの `;` まで
    pub range: hozo_common::generated::Range,
}

/// ElseArm は `ElseArm`
#[derive(Debug, Clone, PartialEq)]
pub struct ElseArm {
    pub body: ArmBody,
    /// `else` から、アームの終わりの `;` まで
    pub range: hozo_common::generated::Range,
}

/// MatchArms はアームの並び: `match` と `CatchArms` の、波括弧の中（`MatchArm { MatchArm } [ ElseArm ]`）
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArms {
    /// `else` でないアームのうち、木に入ったもの。書いた順
    pub arms: Vec<MatchArm>,
    /// `else` のアーム。書いていないか、木に入らなければ、ない
    pub rest: Option<ElseArm>,
    /// 木に入らなかったアームの、最初の字句。書いた順。なければ、空（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ13`）
    pub unread: Vec<Token>,
}

/// Match は `Match`
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    /// 対象。書いていなければ（`match (by C)`）、ない
    pub subject: Option<Atom>,
    /// `by` の後ろの、分類の名前。`list` と `nullable` も、その字句
    pub classifier: Token,
    /// アームの並び
    pub body: MatchArms,
    /// `match` から、波括弧を閉じる `}` まで
    pub range: hozo_common::generated::Range,
}

/// Expr は `Expr`
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Call(Call),
    Match(Match),
    Atom(Atom),
}

/// ValName は `ValName`
#[derive(Debug, Clone, PartialEq)]
pub struct ValName {
    /// 値の入れ物の名前
    pub name: Token,
    /// `:` の後ろの型。書いていなければ、ない
    pub type_: Option<TypeExpr>,
}

/// ValDecl は `ValDecl`
#[derive(Debug, Clone, PartialEq)]
pub struct ValDecl {
    /// 宣言する名前。書いた順。値と一緒に宣言する形では、一つ
    pub names: Vec<ValName>,
    /// `=` の後ろの値。空で宣言する形では、ない
    pub value: Option<Expr>,
}

/// Assign は `Assign`
#[derive(Debug, Clone, PartialEq)]
pub struct Assign {
    /// 値を入れる、値の入れ物の名前
    pub name: Token,
    pub value: Expr,
}

/// Collect は `Collect`
#[derive(Debug, Clone, PartialEq)]
pub struct Collect {
    /// 値を集める、並びの、値の入れ物の名前
    pub name: Token,
    pub value: Expr,
}

/// Arm は `disjoint` のアーム（`Arm`）
#[derive(Debug, Clone, PartialEq)]
pub enum Arm {
    /// ブロックのアーム
    Block(Block),
    /// 文の一つのアーム（`ArmStmt`）。形は、`Assign`、`Collect`、`Call`、`Match`、`Disjoint`、`For` のどれか
    Single(Stmt),
}

/// Disjoint は `Disjoint`
#[derive(Debug, Clone, PartialEq)]
pub struct Disjoint {
    /// アームのうち、木に入ったもの。書いた順
    pub arms: Vec<Arm>,
    /// 木に入らなかったアームの、最初の字句。書いた順。なければ、空（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ13`）
    pub unread: Vec<Token>,
}

/// For は `For` と、その前の `disjoint`
#[derive(Debug, Clone, PartialEq)]
pub struct For {
    /// 前に書いた `disjoint`。書いていなければ、ない
    pub disjoint: Option<Token>,
    /// 繰り返しの変数の名前
    pub variable: Token,
    /// `of` の後ろの、並び
    pub source: Atom,
    pub body: Block,
}

/// CatchArms は `CatchArms` と、`catch` の丸括弧の中の `by` の後ろ
#[derive(Debug, Clone, PartialEq)]
pub struct CatchArms {
    /// `by` の後ろの、例外の分類の名前
    pub classifier: Token,
    /// アームの並び
    pub body: MatchArms,
}

/// Handler は `catch` の波括弧の中
#[derive(Debug, Clone, PartialEq)]
pub enum Handler {
    /// `CatchBlock`: `by` を書いていないとき
    Block(Block),
    /// `CatchArms`: `by` を書いたとき
    Arms(CatchArms),
}

/// Try は `Try`
#[derive(Debug, Clone, PartialEq)]
pub struct Try {
    /// `try` のブロック
    pub body: Block,
    /// `catch` の丸括弧の中の、受けた例外の名前
    pub caught: Token,
    pub handler: Handler,
    /// `catch` の字句から、その波括弧を閉じる `}` まで
    pub catching: hozo_common::generated::Range,
}

/// StmtForm は文の形（`Stmt` の、九つの選択肢）
#[derive(Debug, Clone, PartialEq)]
pub enum StmtForm {
    Val(ValDecl),
    Assign(Assign),
    Collect(Collect),
    /// `return` の後ろの式
    Return(Expr),
    Call(Call),
    Match(Match),
    Disjoint(Disjoint),
    For(For),
    Try(Try),
}

/// Stmt は文一つ（`Stmt`）
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub form: StmtForm,
    /// 文の最初の字句から、文の終わりの `;` まで。`;` を省いていれば、最後の `}` まで
    pub range: hozo_common::generated::Range,
}

/// Block は文の並び: `Block`、`ArmBlock`、`CatchBlock`
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// 文のうち、木に入ったもの。書いた順。最後の `throw` の文は、入らない（`closing`）
    pub statements: Vec<Stmt>,
    /// 最後の `throw` の文（`ArmBlock` と `CatchBlock` の `[ Throw ";" ]`）。書いていないか、木に入らなければ、ない。`Block` では、いつも、ない
    pub closing: Option<Throw>,
    /// 木に入らなかった文の、最初の字句。書いた順。なければ、空（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ13`）
    pub unread: Vec<Token>,
    /// `{` から、`}` まで
    pub range: hozo_common::generated::Range,
}

/// Tree は宣言一つの、解決の前の木。宣言の種類ごとに、アーム一つ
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
