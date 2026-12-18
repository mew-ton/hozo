//! 段 2（葉 `headed`）: 名前空間の直下のコードを、宣言ごとに分け、宣言の、説明のコメント、頭、model、union、classify の本体の
//! 要素を、判定の葉 `validHead` で確かめて読み、配線の本体のない宣言の木と、宣言の表にする。生成規則の持ち主は
//! `main/spec/grammar.hozo`。
//!
//! - 宣言の頭は、名前まで（[`declared_name`]）を読んでから、その後ろ（[`declared`]）を読む。名前まで読めた宣言は、`bind` を除き、
//!   宣言の表に入る。
//! - 誤りは、`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ4` の単位に閉じ込める: 判定が誤りを返した宣言は、木にならない。
//!   誤りを返した、model、union、classify の本体の要素は、その要素だけが、木から欠ける。説明のコメントの誤りは、木には、出ない。
//! - この中の読み方は、判定の葉も使う（`crate::valid`）: 判定は、単位の中の単位を、誤りを捨てる読み方（`Quiet`）で読む。
//! - 配線の本体（op、例外、`decorator fn` の本体）は、読まずに、範囲のまま残す（段 3 が読む）。

use std::rc::Rc;

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    AmbientDecl, ArmType, BindDecl, ClassifyCase, ClassifyDecl, DecoratorDecl, EffectDecl,
    ExceptionDecl, Field, Index, KindRef, Member, ModelDecl, Modifiers, OpDecl, Override, Param,
    ReadDecl, ReadType, ScalarDecl, StateDecl, Tree, TypeExpr, TypeOrKeyword, UnionDecl,
    UnionMember,
};
use hozo_runtime::Error;

use crate::cursor::{Cursor, Step};
use crate::generated::{HeadedCalls, SyntaxError, Token};
use crate::grammar::{
    case_typings, classify_subject, decorator, decorator_head, decorators, effect_type, enclosed,
    implicit_effect_type, member_sequence, op_type, out_of_sequence, return_type, separated,
    type_expr, Checked, ClauseAt, Failure, Reader,
};
use crate::lexeme::{is_qualified_name, lexeme, Lexeme};
use crate::ranges::{chunks, kind, model_member, Chunk, Kind, ModelMember};
use crate::scoped::Scoped;
use crate::valid::{judge_comments, Calling, Judge, MemberKind, Unit};

/// 段 2 の結果（`spec/analyzer.hozo` の `ambient` の型 `Headed`）: 段 1 の結果と、ファイルごとの、宣言の木と、宣言の表と、誤り。
#[derive(Debug, Clone)]
pub struct Headed {
    pub(crate) scoped: Scoped,
    pub(crate) files: Rc<[HeadedFile]>,
}

/// ファイル一つを、段 2 で読んだもの。
#[derive(Debug)]
pub(crate) struct HeadedFile {
    pub(crate) path: String,
    /// 頭に誤りのなかった宣言。ファイルの直下の宣言が先で、その後ろに、名前空間ごとの宣言が、名前空間の始まりの順。その中は、
    /// 書いた順
    pub(crate) declarations: Vec<Pending>,
    /// 宣言の表に入る宣言。並びは `declarations` と同じ決まり
    pub(crate) entries: Vec<Entry>,
    /// 判定が返した誤り: 説明のコメントの中のタグの違反と、頭の誤り。書いた順
    pub(crate) mistakes: Vec<SyntaxError>,
}

/// 頭に誤りのなかった宣言一つ: 配線の本体のない木と、まだ読んでいない配線の本体。
#[derive(Debug)]
pub(crate) struct Pending {
    /// 宣言のある名前空間の名前（`Scope.name`）
    pub(crate) namespace: String,
    pub(crate) tree: Tree,
    /// 配線の本体を持てる宣言（op、例外、デコレータ）の範囲。ほかの宣言では、ない
    pub(crate) body: Option<Chunk>,
}

/// 宣言の表の一行: 名前の読めた宣言一つ。
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    /// 宣言のあるファイルのパス
    pub(crate) file: String,
    /// 宣言のある名前空間の名前（`Scope.name`）
    pub(crate) namespace: String,
    /// 宣言の名前
    pub(crate) name: Token,
    pub(crate) kind: Kind,
    /// デコレータの宣言の付け先の種類（[`targets`]）。デコレータの宣言でないか、付け先を持たないか、頭に誤りのある宣言では、ない:
    /// どの宣言とも、付け先が重なるものとして比べる
    pub(crate) targets: Option<Vec<String>>,
}

/// デコレータの宣言 `tree` の付け先の種類（`main/spec/diagnostics/rule.hozo` の `Rule.RES_REQ6`）: `decorator fn` は `op`。`for` の形は、
/// `for` の後ろの種類で、`read fn` は `read`、`effect fn` は `effect`、分類のケースは、絞りによらず `case`。名前付きのデコレータと、
/// ほかの宣言は、ない。
fn targets(tree: &Tree) -> Option<Vec<String>> {
    match tree {
        Tree::Decorator(DecoratorDecl::Fn(_)) => Some(vec!["op".to_string()]),
        Tree::Decorator(DecoratorDecl::For(decl)) => Some(
            decl.targets
                .iter()
                .map(|target| match target {
                    KindRef::Word(word) | KindRef::Function(word, _) => word.text.clone(),
                    KindRef::Case(_) => "case".to_string(),
                })
                .collect(),
        ),
        _ => None,
    }
}

// ---- 字句一つずつ ----

/// フィールドの名前（`FieldName`）: 命名か、予約語。
fn field_name<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    r.expect_kind(&[Lexeme::Ident, Lexeme::Word], "フィールドの名前")
}

/// 説明のコメントが、あれば、来る。
fn doc_comment(r: &mut Reader<'_>) -> Checked<Option<Token>> {
    if lexeme(&r.look()?.text) == Lexeme::DocComment {
        return Ok(Some(r.bump()?.clone()));
    }
    Ok(None)
}

/// 先頭が、並びの終わりか。先頭の字句そのものに誤りがあれば、その誤り。
fn at_end(r: &Reader<'_>) -> Checked<bool> {
    Ok(r.look()?.text.is_empty())
}

// ---- 修飾と終端 ----

/// 修飾は、説明のコメントだけ。
fn described(modifiers: &Cursor) -> Checked<Modifiers> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    r.done()?;
    Ok(Modifiers {
        doc,
        decorators: Vec::new(),
        exported: None,
    })
}

/// 修飾は、説明のコメント、デコレータの適用の順。
fn decorated(modifiers: &Cursor) -> Checked<Modifiers> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let decorators = decorators(&mut r)?;
    r.done()?;
    Ok(Modifiers {
        doc,
        decorators,
        exported: None,
    })
}

/// 修飾は、説明のコメント、デコレータの適用、`export` の順。
fn exportable(modifiers: &Cursor) -> Checked<Modifiers> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let decorators = decorators(&mut r)?;
    let exported = if r.look()?.text == "export" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    r.done()?;
    Ok(Modifiers {
        doc,
        decorators,
        exported,
    })
}

/// 修飾は、ない。
fn unmodified(modifiers: &Cursor) -> Checked {
    Reader::new(modifiers).done()
}

/// 終端は `;`。
fn terminated(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    r.expect(";")?;
    r.done()
}

/// 終端は `}`。
fn closed(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    r.expect("}")?;
    r.done()
}

/// 終端は、本体を持つ範囲 `chunk`（先端が `{` で終わる）では `}`、ほかは `;`。
fn finished(chunk: &Chunk) -> Checked {
    let bodied = chunk
        .head
        .rest()
        .last()
        .is_some_and(|token| token.text == "{");
    if bodied {
        closed(&chunk.tail)
    } else {
        terminated(&chunk.tail)
    }
}

/// 終端は、`;` か、`}` `;` の順。
fn member_tail(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    match r.look()?.text.as_str() {
        "}" => {
            r.bump()?;
            r.expect(";")?;
        }
        ";" => {
            r.bump()?;
        }
        _ => return Err(r.fail(";")),
    }
    r.done()
}

// ---- 宣言の名前 ----

/// デコレータの宣言の名前（`main/spec/grammar.hozo`「識別子」の `DecoratorName`）: 命名か、`fn` でない予約語。`decorator` の直後の
/// `fn` は、いつも、`decorator fn` の形の頭で、名前は、その次の字句（`decorator fn for model;` の名前は、`for`。`decorator fn();`
/// は、名前の位置が `(` で、`decorator fn fn();` は、名前の位置が `fn` で、どちらも、順序の違反）。
fn decorator_name<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    if r.look()?.text == "fn" {
        r.bump()?;
    }
    let token = r.look()?;
    if token.text == "fn" || !matches!(lexeme(&token.text), Lexeme::Ident | Lexeme::Word) {
        return Err(out_of_sequence("名前", token));
    }
    r.bump()
}

/// 宣言の名前: 宣言の種類ごとの、頭の語と、名前。先端の、名前までを読み、読んだ名前と、その後ろの位置を返す。
///
/// | 宣言の種類 | 名前まで |
/// |---|---|
/// | `Read`、`Effect` | 頭の語、`fn`、命名 |
/// | `implicit` で始まる宣言（`Op`、`Read`、`Effect`、`Decorator`） | `implicit`、その後ろは、種類ごとの形 |
/// | `AmbientScalar` | `ambient`、`scalar`、命名 |
/// | `Decorator` | `decorator`、`fn`（省ける）、デコレータの宣言の名前 |
/// | `Unknown` | 順序の違反。位置は、先端の、最初の字句 |
/// | ほか（`Op` も: 頭の語が `fn`） | 頭の語、命名 |
pub(crate) fn declared_name(declaration: &Chunk, of: Kind) -> Checked<Step> {
    let mut r = Reader::new(&declaration.head);
    if of != Kind::Unknown && r.is("implicit") {
        r.bump()?;
    }
    let word = r.bump()?;
    let name = match of {
        Kind::Model
        | Kind::Scalar
        | Kind::Union
        | Kind::State
        | Kind::Ambient
        | Kind::Op
        | Kind::Exception
        | Kind::Classify
        | Kind::Bind => r.ident()?,
        Kind::AmbientScalar => {
            r.bump()?;
            r.ident()?
        }
        Kind::Read | Kind::Effect => {
            r.expect("fn")?;
            r.ident()?
        }
        Kind::Decorator => decorator_name(&mut r)?,
        Kind::Unknown => return Err(out_of_sequence("宣言", word)),
    };
    Ok(Step {
        token: name.clone(),
        next: r.cursor(),
    })
}

// ---- 宣言の、名前の後ろ ----

/// 型の式が来て、並びが終わる。
fn last_type(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let found = type_expr(r)?;
    r.done()?;
    Ok(found)
}

/// `:` と型が来て、並びが終わる。
fn typed_rest(at: &Cursor) -> Checked<TypeExpr> {
    let mut r = Reader::new(at);
    r.expect(":")?;
    last_type(&mut r)
}

/// model の本体（`ModelBody`）の要素一つ。
pub(crate) fn member(chunk: &Chunk) -> Checked<Member> {
    match model_member(chunk) {
        ModelMember::Override => {
            let modifiers = decorated(&chunk.modifiers)?;
            let mut r = Reader::new(&chunk.head);
            r.bump()?;
            let name = field_name(&mut r)?.clone();
            let type_ = if at_end(&r)? {
                None
            } else {
                r.expect(":")?;
                Some(if r.look()?.text == "never" {
                    let keyword = r.bump()?.clone();
                    r.done()?;
                    TypeOrKeyword::Keyword(keyword)
                } else {
                    TypeOrKeyword::Typed(last_type(&mut r)?)
                })
            };
            terminated(&chunk.tail)?;
            Ok(Member::Override(Override {
                modifiers,
                name,
                type_,
                range: chunk.range.clone(),
            }))
        }
        ModelMember::Index => {
            unmodified(&chunk.modifiers)?;
            let mut r = Reader::new(&chunk.head);
            r.expect("[")?;
            let name = field_name(&mut r)?.clone();
            r.expect(":")?;
            let key = type_expr(&mut r)?;
            r.expect("]")?;
            r.expect(":")?;
            let value = last_type(&mut r)?;
            terminated(&chunk.tail)?;
            Ok(Member::Index(Index {
                name,
                key,
                value,
                range: chunk.range.clone(),
            }))
        }
        ModelMember::Field => {
            let modifiers = decorated(&chunk.modifiers)?;
            let mut r = Reader::new(&chunk.head);
            let name = field_name(&mut r)?.clone();
            r.expect(":")?;
            let type_ = last_type(&mut r)?;
            terminated(&chunk.tail)?;
            Ok(Member::Field(Field {
                modifiers,
                name,
                type_,
                range: chunk.range.clone(),
            }))
        }
    }
}

/// 本体の要素ごとに、説明のコメントと、要素の頭の判定を求め、誤りのなかった要素を読んで並べる。`plain` は、デコレータを付けられ
/// ない要素（union のメンバー）か。
fn elements<T>(
    body: &[Chunk],
    of: MemberKind,
    judge: &mut dyn Judge,
    mut element: impl FnMut(&Chunk, &mut dyn Judge) -> Checked<T>,
) -> Vec<T> {
    let plain = of == MemberKind::Union;
    let mut found = Vec::new();
    for chunk in body {
        judge_comments(judge, &chunk.modifiers, plain);
        if let Some(mistake) = judge.judge(Unit::Member(chunk.clone(), of)) {
            judge.record(mistake);
            continue;
        }
        if let Ok(one) = element(chunk, judge) {
            found.push(one);
        }
    }
    found
}

/// model の本体（`ModelBody`）。
fn model_body(body: &[Chunk], judge: &mut dyn Judge) -> Vec<Member> {
    elements(body, MemberKind::Model, judge, |chunk, _| member(chunk))
}

/// `ModelDecl` の、名前の後ろ: `extends` と名前（省ける）、`{`。終端は `}`。本体は、model の本体。
fn model_decl(chunk: &Chunk, named: &Step, judge: &mut dyn Judge) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    let base = if r.look()?.text == "extends" {
        r.bump()?;
        Some(r.qualified()?.clone())
    } else {
        None
    };
    r.expect("{")?;
    r.done()?;
    closed(&chunk.tail)?;
    member_sequence(chunk)?;
    let members = model_body(&chunk.body, judge);
    Ok(Tree::Model(ModelDecl {
        modifiers,
        name: named.token.clone(),
        base,
        members,
        range: chunk.range.clone(),
    }))
}

/// `ScalarDecl` の、`ambient` を書かない形の、名前の後ろ: `extends`、型。終端は `;`。
fn scalar_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("extends")?;
    let base = last_type(&mut r)?;
    terminated(&chunk.tail)?;
    Ok(Tree::Scalar(ScalarDecl {
        modifiers,
        ambient: None,
        name: named.token.clone(),
        base: Some(base),
        range: chunk.range.clone(),
    }))
}

/// `ScalarDecl` の、`ambient` で始まる形の、名前の後ろ: `extends` と型（省ける）。終端は `;`。
fn ambient_scalar_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let ambient = Reader::new(&chunk.head).bump()?.clone();
    let mut r = Reader::new(&named.next);
    let base = if r.look()?.text == "extends" {
        r.bump()?;
        Some(last_type(&mut r)?)
    } else {
        r.done()?;
        None
    };
    terminated(&chunk.tail)?;
    Ok(Tree::Scalar(ScalarDecl {
        modifiers,
        ambient: Some(ambient),
        name: named.token.clone(),
        base,
        range: chunk.range.clone(),
    }))
}

/// `StateDecl` の、名前の後ろ: `:`、型。終端は `;`。
fn state_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = decorated(&chunk.modifiers)?;
    let type_ = typed_rest(&named.next)?;
    terminated(&chunk.tail)?;
    Ok(Tree::State(StateDecl {
        modifiers,
        name: named.token.clone(),
        type_,
        range: chunk.range.clone(),
    }))
}

/// `AmbientDecl` の、名前の後ろ: `:`、型。終端は `;`。
fn ambient_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = decorated(&chunk.modifiers)?;
    let type_ = typed_rest(&named.next)?;
    terminated(&chunk.tail)?;
    Ok(Tree::Ambient(AmbientDecl {
        modifiers,
        name: named.token.clone(),
        type_,
        range: chunk.range.clone(),
    }))
}

/// `UnionMember`: 修飾した名前だけか、命名と、`:` とアームの型（省ける）。終端は、`;` か、`}` `;`。本体（その場で書く model）は、
/// model の本体。修飾は、説明のコメントだけ。本体の要素は、頭を読んだ後ろで、読む。
pub(crate) fn union_member(chunk: &Chunk, judge: &mut dyn Judge) -> Checked<UnionMember> {
    let modifiers = described(&chunk.modifiers)?;
    let mut r = Reader::new(&chunk.head);
    let name = r.bump()?.clone();
    let type_ = match lexeme(&name.text) {
        Lexeme::Ident => {
            if at_end(&r)? {
                None
            } else {
                r.expect(":")?;
                Some(if r.look()?.text == "{" {
                    r.bump()?;
                    r.done()?;
                    ArmType::Inline(Vec::new())
                } else {
                    ArmType::Typed(last_type(&mut r)?)
                })
            }
        }
        Lexeme::Name if is_qualified_name(&name.text) => {
            r.done()?;
            None
        }
        _ => return Err(out_of_sequence("名前", &name)),
    };
    member_tail(&chunk.tail)?;
    member_sequence(chunk)?;
    let type_ = match type_ {
        Some(ArmType::Inline(_)) => Some(ArmType::Inline(model_body(&chunk.body, judge))),
        other => other,
    };
    Ok(UnionMember {
        modifiers,
        name,
        type_,
        range: chunk.range.clone(),
    })
}

/// `UnionDecl` の、名前の後ろ: `{`。終端は `}`。本体は、union のメンバーの並び。
fn union_decl(chunk: &Chunk, named: &Step, judge: &mut dyn Judge) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("{")?;
    r.done()?;
    closed(&chunk.tail)?;
    let members = elements(&chunk.body, MemberKind::Union, judge, union_member);
    Ok(Tree::Union(UnionDecl {
        modifiers,
        name: named.token.clone(),
        members,
        range: chunk.range.clone(),
    }))
}

/// 引数一つ（`OpParam`）: デコレータの適用の並び、命名、`:`、型。
fn parameter(at: &Cursor) -> Checked<Param> {
    let mut r = Reader::new(at);
    let decorators = decorators(&mut r)?;
    let name = r.ident()?.clone();
    r.expect(":")?;
    let type_ = last_type(&mut r)?;
    Ok(Param {
        range: Range {
            start: name.range.start.clone(),
            end: type_.range.end.clone(),
        },
        decorators,
        name,
        type_,
    })
}

/// 引数の並び（`OpParams`）: `(`、`,` で区切った引数、`)`。戻り値は、引数と、`)` の後ろの位置。
fn parameters(at: &Cursor) -> Checked<(Vec<Param>, Cursor)> {
    let (inside, next) = enclosed(at)?;
    let params = separated(&inside)
        .iter()
        .map(parameter)
        .collect::<Checked<Vec<Param>>>()?;
    Ok((params, next))
}

/// op の先端の終わり: 本体の `{` が、あれば、来る。`implicit fn` は、本体を持てない。
fn op_end(r: &mut Reader<'_>, implicit: bool) -> Checked {
    match r.look()?.text.as_str() {
        "{" if !implicit => {
            r.bump()?;
            r.done()
        }
        "" => Ok(()),
        _ if implicit => Err(r.fail(";（implicit fn は、本体を持てない）")),
        _ => Err(r.fail("; か {")),
    }
}

/// 先端の頭の `implicit`。書いていなければ、ない。
fn implicit_word(chunk: &Chunk) -> Option<Token> {
    chunk
        .head
        .rest()
        .first()
        .filter(|token| token.text == "implicit")
        .cloned()
}

/// op の修飾: 説明のコメント、デコレータの適用、核の印 `@extern`（引数は、文字列のリテラル一つ）、`export` の順。戻り値は、修飾と、
/// `@extern` の引数。`implicit fn` は、`@extern` も `export` も持てない。
fn op_modifiers(modifiers: &Cursor, implicit: bool) -> Checked<(Modifiers, Option<Token>)> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let mut decorators = Vec::new();
    let mut location = None;
    while r.is("@") {
        if r.ahead(1).text == "extern" {
            r.bump()?;
            // 誤りの位置は、ほかの核の印と同じく、`@` の後ろの名前
            if implicit || location.is_some() {
                return Err(r.fail(
                    "デコレータの名前（核の印 @extern は、implicit でない op に、一度だけ書ける）",
                ));
            }
            r.bump()?;
            r.expect("(")?;
            let quoted = r.look()?;
            if lexeme(&quoted.text) != Lexeme::Str || quoted.text.starts_with("\"\"\"") {
                return Err(r.fail("既存のコードの場所（一行の文字列）"));
            }
            location = Some(r.bump()?.clone());
            r.expect(")")?;
        } else if location.is_some() {
            return Err(r.fail("export か fn（デコレータの適用は、核の印 @extern の前に書く）"));
        } else {
            decorators.push(decorator(&mut r)?);
        }
    }
    let exported = if !implicit && r.look()?.text == "export" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    r.done()?;
    let modifiers = Modifiers {
        doc,
        decorators,
        exported,
    };
    Ok((modifiers, location))
}

/// `OpDecl` の、名前の後ろ: 引数の並び、`:` と関数の型（省ける）、本体の `{`（省ける）。終端は、本体があれば `}`、なければ `;`。
/// `implicit fn` は、関数の型の節が `throws` だけで、本体を持てない。
fn op_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let implicit = implicit_word(chunk);
    let (modifiers, location) = op_modifiers(&chunk.modifiers, implicit.is_some())?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    let at = if implicit.is_some() {
        ClauseAt::ImplicitFn
    } else {
        ClauseAt::Op
    };
    let type_ = if r.look()?.text == ":" {
        r.bump()?;
        let found = op_type(&mut r, at)?;
        op_end(&mut r, implicit.is_some())?;
        Some(found)
    } else {
        op_end(&mut r, implicit.is_some())?;
        None
    };
    finished(chunk)?;
    Ok(Tree::Op(OpDecl {
        modifiers,
        location,
        implicit,
        name: named.token.clone(),
        params,
        type_,
        body: None,
        range: chunk.range.clone(),
    }))
}

/// read の宛先: `reads`、状態の名前。並びは、そこで終わる。
fn read_target(r: &mut Reader<'_>) -> Checked<Token> {
    if r.look()?.text != "reads" {
        return Err(r.fail("reads"));
    }
    r.bump()?;
    let target = r.qualified()?.clone();
    r.done()?;
    Ok(target)
}

/// `ReadDecl` の、名前の後ろ: 引数の並び、`:`、戻り値の型（省ける）、宛先。終端は `;`。`implicit read fn` は、戻り値の型を
/// 省けず、宛先を書かない。
fn read_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let implicit = implicit_word(chunk);
    let modifiers = decorated(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    r.expect(":")?;
    let (returns, target) = if implicit.is_some() {
        let returns = return_type(&mut r)?;
        r.done()?;
        (Some(returns), None)
    } else {
        let returns = if r.look()?.text == "reads" {
            None
        } else {
            Some(return_type(&mut r)?)
        };
        (returns, Some(read_target(&mut r)?))
    };
    terminated(&chunk.tail)?;
    Ok(Tree::Read(ReadDecl {
        modifiers,
        implicit,
        name: named.token.clone(),
        params,
        type_: ReadType { returns, target },
        range: chunk.range.clone(),
    }))
}

/// `EffectDecl` の、名前の後ろ: 引数の並び、`:`、効果の関数の型。終端は `;`。`implicit effect fn` は、`:` と関数の型を省け、
/// 宛先を書かない。
fn effect_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let implicit = implicit_word(chunk);
    let modifiers = decorated(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let type_ = if implicit.is_some() {
        implicit_effect_type(&next)?
    } else {
        let mut r = Reader::new(&next);
        r.expect(":")?;
        effect_type(&r.cursor())?
    };
    terminated(&chunk.tail)?;
    Ok(Tree::Effect(EffectDecl {
        modifiers,
        implicit,
        name: named.token.clone(),
        params,
        type_,
        range: chunk.range.clone(),
    }))
}

/// 例外の名前の後ろの、引数の並び（省ける）。書くなら、引数を、一つ以上、持つ。戻り値は、引数と、その後ろの位置。
fn exception_params(at: &Cursor) -> Checked<(Vec<Param>, Cursor)> {
    let r = Reader::new(at);
    if matches!(r.look()?.text.as_str(), ":" | "") {
        return Ok((Vec::new(), at.clone()));
    }
    let (inside, _) = enclosed(at)?;
    let first = Reader::new(&inside).look()?.clone();
    if first.text.is_empty() {
        return Err(out_of_sequence("引数", &first));
    }
    parameters(at)
}

/// `ExceptionDecl` の、名前の後ろ: 引数の並び（省ける）、`:` と型と本体の `{`（省ける）。終端は、本体があれば `}`、なければ `;`。
fn exception_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let (params, next) = exception_params(&named.next)?;
    let mut r = Reader::new(&next);
    let shape = if at_end(&r)? {
        None
    } else {
        r.expect(":")?;
        let shape = type_expr(&mut r)?;
        r.expect("{")?;
        r.done()?;
        Some(shape)
    };
    finished(chunk)?;
    Ok(Tree::Exception(ExceptionDecl {
        modifiers,
        name: named.token.clone(),
        params,
        shape,
        body: None,
        range: chunk.range.clone(),
    }))
}

/// `BindDecl` の、名前の後ろ: `to`、名前、`.`、`*` か `**`。修飾は、持たない。終端は `;`。
fn bind_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    unmodified(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("to")?;
    let target = r.qualified()?.clone();
    r.expect(".")?;
    if !matches!(r.look()?.text.as_str(), "*" | "**") {
        return Err(r.fail("* か **"));
    }
    let wildcard = r.bump()?.clone();
    r.done()?;
    terminated(&chunk.tail)?;
    Ok(Tree::Bind(BindDecl {
        name: named.token.clone(),
        target,
        wildcard,
        range: chunk.range.clone(),
    }))
}

/// `ClassifyCase`: 命名、`:` と `CaseTyping` の並び（省ける）。終端は `;`。
pub(crate) fn classify_case(chunk: &Chunk) -> Checked<ClassifyCase> {
    let modifiers = decorated(&chunk.modifiers)?;
    let mut r = Reader::new(&chunk.head);
    let name = r.ident()?.clone();
    let typings = case_typings(&r.cursor())?;
    terminated(&chunk.tail)?;
    Ok(ClassifyCase {
        modifiers,
        name,
        typings,
        range: chunk.range.clone(),
    })
}

/// `ClassifyDecl` の、名前の後ろ: `of`、対象、`{`。終端は `}`。本体は、分類のケースの並び。
fn classify_decl(chunk: &Chunk, named: &Step, judge: &mut dyn Judge) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let subject = classify_subject(&named.next)?;
    closed(&chunk.tail)?;
    let cases = elements(&chunk.body, MemberKind::Classify, judge, |chunk, _| {
        classify_case(chunk)
    });
    Ok(Tree::Classify(ClassifyDecl {
        modifiers,
        name: named.token.clone(),
        subject,
        cases,
        range: chunk.range.clone(),
    }))
}

/// 宣言一つの、名前の後ろを、宣言の種類ごとに読む。本体の要素は、`judge` に判定を求めて読む。どの種類でもない宣言は、
/// [`declared_name`] が、名前までで、順序の違反にするので、ここには、来ない。
pub(crate) fn declared(
    chunk: &Chunk,
    named: &Step,
    of: Kind,
    judge: &mut dyn Judge,
) -> Checked<Tree> {
    match of {
        Kind::Model => model_decl(chunk, named, judge),
        Kind::Scalar => scalar_decl(chunk, named),
        Kind::AmbientScalar => ambient_scalar_decl(chunk, named),
        Kind::Union => union_decl(chunk, named, judge),
        Kind::State => state_decl(chunk, named),
        Kind::Ambient => ambient_decl(chunk, named),
        Kind::Op => op_decl(chunk, named),
        Kind::Read => read_decl(chunk, named),
        Kind::Effect => effect_decl(chunk, named),
        Kind::Exception => exception_decl(chunk, named),
        Kind::Classify => classify_decl(chunk, named, judge),
        Kind::Decorator => Ok(Tree::Decorator(decorator_head(chunk, named)?)),
        Kind::Bind => bind_decl(chunk, named),
        Kind::Unknown => Err(out_of_sequence("宣言", chunk.head.end())),
    }
}

/// 対の `)` のないデコレータの適用の誤り: 修飾が `@` か `@` と名前で終わり、先端が `(` で始まる範囲（[`crate::ranges::skip_modifiers`]
/// は、対のない `(` の前で止まる）。範囲の字句の全部を、修飾として読み、順序を外した字句を返す。
pub(crate) fn unclosed_application(chunk: &Chunk) -> Option<Failure> {
    let modifiers = chunk.modifiers.rest();
    let applied = match modifiers {
        [.., last] if last.text == "@" => true,
        [.., at, _] => at.text == "@",
        _ => false,
    };
    let head = chunk.head.rest();
    if !applied || head.first().is_none_or(|token| token.text != "(") {
        return None;
    }
    let all = chunk
        .modifiers
        .extended(head.len() + chunk.tail.rest().len());
    let mut r = Reader::new(&all);
    let read = (|| -> Checked {
        doc_comment(&mut r)?;
        decorators(&mut r)?;
        r.done()
    })();
    read.err()
}

/// ファイル一つを、段 2 で読む。
fn headed_file(
    calls: &dyn HeadedCalls,
    file: &crate::scoped::ScopedFile,
) -> Result<HeadedFile, Error> {
    let path = file.path.as_str();
    let ask = |code: &crate::valid::Code| calls.valid_head(code);
    let mut judge = Calling::new(path, &ask);
    let mut declarations = Vec::new();
    let mut entries = Vec::new();
    for scope in &file.scopes {
        for chunk in chunks(&scope.code) {
            judge_comments(&mut judge, &chunk.modifiers, false);
            let of = kind(&chunk);
            let named = if unclosed_application(&chunk).is_none() {
                declared_name(&chunk, of).ok()
            } else {
                None
            };
            let verdict = judge.judge(Unit::Declaration(chunk.clone()));
            if let Some(mistake) = verdict.clone() {
                judge.record(mistake);
            }
            let tree = match (&named, verdict) {
                (Some(named), None) => declared(&chunk, named, of, &mut judge).ok(),
                _ => None,
            };
            if let Some(named) = named.as_ref().filter(|_| of != Kind::Bind) {
                entries.push(Entry {
                    file: path.to_string(),
                    namespace: scope.name.clone(),
                    name: named.token.clone(),
                    kind: of,
                    targets: tree.as_ref().and_then(targets),
                });
            }
            let Some(tree) = tree else {
                continue;
            };
            let wired = matches!(of, Kind::Op | Kind::Exception | Kind::Decorator);
            declarations.push(Pending {
                namespace: scope.name.clone(),
                tree,
                body: wired.then_some(chunk),
            });
        }
    }
    if let Some(error) = judge.error {
        return Err(error);
    }
    Ok(HeadedFile {
        path: file.path.clone(),
        declarations,
        entries,
        mistakes: judge.mistakes,
    })
}

/// 葉 `headed`。
pub(crate) fn headed(calls: &dyn HeadedCalls, scoped: &Scoped) -> Result<Headed, Error> {
    Ok(Headed {
        scoped: scoped.clone(),
        files: scoped
            .files
            .iter()
            .map(|file| headed_file(calls, file))
            .collect::<Result<_, _>>()?,
    })
}
