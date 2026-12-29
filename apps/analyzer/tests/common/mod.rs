//! 解決の前の木（`spec/analyzer.hozo` の `ambient` の型 `Tree` を実装する、クレートの型 `hozo_analyzer::ambient::hozo::analyzer::Tree`
//! と、その中の型）を、テストで比べるための、一行の書き方。
//!
//! 木を、ソースに近い一行の文字列にする（[`Shown`]）。期待は、その文字列を、入力のソースと `plugins/language/spec/grammar.hozo` から、手で書く。
//! 文字列は、字句の文字だけを持つので、字句の位置は、[`Shown::assert_in`] が、ソースに照らして確かめる。
//!
//! | 木 | 書き方 |
//! |---|---|
//! | 字句 | その文字 |
//! | `TypePrefix.Named` | 名前 |
//! | `TypePrefix.Literal` | `lit(リテラル)` |
//! | `TypePrefix.Shaped` | `形の語<中の型>` |
//! | `TypeExpr.suffixes` | `[` は `[]`、ほかは、その文字 |
//! | `TypeExpr.cases` | ` on A\|B` |
//! | `TypeOrKeyword.Keyword` | `kw(語)` |
//! | `Modifiers` | 説明のコメント、`@名前(引数)`、`export` を、空白で区切って、宣言や要素の前に |
//! | `ScalarDecl.ambient` | 修飾の後ろ、名前の前に、`ambient`（`Scalar: export ambient Element extends Node`） |
//! | `Arg` | `名前: 値` か、値。`ArgValue.Terms` は ` \| ` で、`ArgValue.List` は `[値, 値]` |
//! | `Tree` | アームの名前と `: ` の後ろに、宣言（`Model: A extends B { x: int; }`）。本体を持つ宣言は、その後ろに、配線の本体 |
//! | `Override.type`、`OpDecl.type`、`UnionMember.type` などの、ない所 | 書かない |
//! | `ClassifySubject.AnyException` | `any-exception(any)` |
//! | `ExceptionTyping` | `any exception as A \| B` か `any exception as kw(else)` |
//! | 核の印（`marks`） | 宣言の頭に `marks=[印の名前, 印の名前]`。ないときは `marks=[]` |
//! | `KindRef.Case` | `case` か `case of 対象` |
//! | `AnyType` | `any 種類 on-state 状態.操作 ?`。`on-state` は `AnyType.on`。種類の中の型の絞り込み（`TypeExpr.cases`）は ` on A\|B` |
//! | `ThrowsClause.outer` | `outer+throws 例外`。戻り値の型の名前 `outer` は、`outer throws 例外` |
//! | 残りの引数 | `...名前: 型` |
//! | `implicit`（`OpDecl`、`ReadDecl`、`EffectDecl`、`FnDecorator` の `implicit`） | 修飾の後ろ、名前の前に、`implicit`（`Op: implicit note(text: string)`） |
//! | `OpDecl.location` | 修飾のデコレータの適用と `export` の間に、`@extern(リテラル)` |
//! | `Param.decorators` | 引数の名前の前に、`@名前(引数)` を、空白で区切って |
//! | `Clause.Calls`、`Clause.ImplicitCalls` | `calls 名前, 名前`、`implicit calls 名前, 名前` |
//! | `KindRef.Function` | `read fn`、`effect fn` |
//! | `ForDecorator.clauses` | 付ける先の後ろに、`:` と節 |
//! | `ReadType.target`、`EffectType.target` の、ない所 | `reads`、`effects` から、書かない |
//!
//! 配線の本体（`Block` と、その中の型）は、宣言の後ろに、ソースに近い形で書く（`Op: f() { val x = g(a); return x; }`）。
//!
//! | 木 | 書き方 |
//! |---|---|
//! | `Block` | `{ 文; 文; throw E; unread[字句, 字句] }`。文と `Block.closing` の後ろに `;`。`unread` は、空なら、書かない。空のブロックは `{ }` |
//! | `StmtForm.Val` | `val a: T, b` か `val x: T = 式` |
//! | `StmtForm.Assign`、`Collect`、`Return` | `x = 式`、`x collect 式`、`return 式` |
//! | `Call` | `名前(引数, 引数)` |
//! | `Match` | `match (対象 by 分類) { A, B => 本体; else => 本体; unread[字句] }`。対象がなければ `match (by 分類)` |
//! | `Disjoint` | `disjoint { アーム; アーム; unread[字句] }`。`Arm.Block` は、ブロックの書き方。`Arm.Single` は、文の書き方 |
//! | `For` | `for (変数 of 並び) ブロック`。`For.disjoint` があれば、前に `disjoint ` |
//! | `Try` | `try ブロック catch (名前) ブロック`（`Handler.Block`）か `try ブロック catch (名前 by 分類) { アーム; }`（`Handler.Arms`） |
//! | `Throw` | `throw 名前(引数)`。引数がなければ `throw 名前` |
//! | `Atom` | 項を ` ?? ` で区切る |
//! | `Primary.Path` | その字句 |
//! | `Primary.Literal` | `lit(字句)` |
//! | `Primary.None` | `kw(none)` |
//! | `Primary.Record` | `rec{名前: 値, 名前}` |
//! | `Primary.List` | `[値, 値]` |
//!
//! 宣言の木の `range`（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）も、文字列に書かない。[`Shown::spans`] が、
//! 木を書いた順に、`種類: ソースの、その範囲の文字` の並びで返す。種類は、`Tree` のアームの名前（デコレータの宣言は
//! `DecoratorFn`、`DecoratorFor`、`DecoratorAlias`）、`Field`、`Override`、`Index`、`UnionMember`、`ClassifyCase`、`Decorator`、
//! `ValueTyping`、`ExceptionTyping`、`Param`、`Type`（`TypeExpr`）。
//!
//! 配線の本体の `range` は、文字列に書かない。[`Shown::ranges`] が、木を書いた順に、`種類: ソースの、その範囲の文字` の並びで返す。種類は、
//! `Block`、`Stmt`、`Call`、`Throw`、`Match`、`MatchArm`、`ElseArm`、`Record`、`List`、`Catching`（`Try.catching`）。

// テストのクレートごとに、使う書き方が違う。
#![allow(dead_code)]

mod ranged;
mod shown;
mod shown_2;
mod shown_3;

use hozo_analyzer::ambient::hozo::analyzer::{
    AnyType, Arg, ArgValue, Arm, ArmBody, ArmType, Atom, Block, Call, CaseTyping, ClassifyCase,
    ClassifySubject, Clause, Decorator, DecoratorDecl, DecoratorParam, EffectTarget, EffectType,
    Expr, FnType, Handler, KindRef, Match, MatchArms, Member, Modifiers, Param, ParamType, Primary,
    ShapedType, Stmt, StmtForm, Throw, Tree, TypeExpr, TypeOrKeyword, TypePrefix, UnionMember,
};
use hozo_analyzer::generated::Token;
use hozo_common::generated::{Position, Range};

use ranged::*;

/// 木を、一行にしたもの: 文字列と、そこに書いた字句（書いた順）。
#[derive(Default)]
pub struct Shown {
    pub text: String,
    tokens: Vec<Token>,
    /// 核の印の字句（書いた順）。ほかの修飾との前後は、設計が決めていないので、`tokens` とは別に持つ。
    marks: Vec<Token>,
    /// 木に入らなかった要素の印（`unread`）の字句。書く所が、ブロックの終わりなので、`tokens` とは別に持つ。
    unread: Vec<Token>,
    /// 木が持つ `range`（木を書いた順）。
    ranges: Vec<Ranged>,
    /// 宣言の木が持つ `range`（木を書いた順）: 種類と、範囲。
    spans: Vec<(&'static str, Range)>,
}

/// `show` で書いた一行。
pub fn shown(show: impl FnOnce(&mut Shown)) -> Shown {
    let mut shown = Shown::default();
    show(&mut shown);
    shown
}

/// 行も列も 0 の範囲: `range` を比べない木の、`range` に入れる。
pub fn no_range() -> Range {
    Range {
        start: Position { line: 0, col: 0 },
        end: Position { line: 0, col: 0 },
    }
}

/// 型の式 `expr` の、`range`（中の型の式のものも）を、[`no_range`] に替えたもの。
pub fn unranged(expr: &TypeExpr) -> TypeExpr {
    let prefix = match &expr.prefix {
        TypePrefix::Shaped(shaped) => TypePrefix::Shaped(Box::new(ShapedType {
            shape: shaped.shape.clone(),
            inner: unranged(&shaped.inner),
        })),
        prefix => prefix.clone(),
    };
    TypeExpr {
        prefix,
        suffixes: expr.suffixes.clone(),
        cases: expr.cases.clone(),
        range: no_range(),
    }
}
