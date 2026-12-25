//! 段 2（`headed`）: 宣言の頭と model・union・classify 本体の要素を読み、構文木と宣言表を作る。
//!
//! 名前まで読めた宣言は `bind` を除き宣言表に入れる。誤りは `ANALYZER_REQ4` の単位に閉じ込め、
//! 配線の本体（op・例外・`decorator fn`）は未読の範囲のまま残す。

use std::rc::Rc;

use hozo_common::generated::{Position, Range};

use crate::ambient::hozo::analyzer::{
    AmbientDecl, ArmType, BindDecl, ClassifyCase, ClassifyDecl, ClassifySubject, DecoratorDecl,
    EffectDecl, ExceptionDecl, Field, Index, InlineModel, KindRef, Member, ModelDecl, Modifiers,
    OpDecl, Override, Param, ReadDecl, ReadType, ScalarDecl, StateDecl, Tree, TypeExpr,
    TypeOrKeyword, UnionDecl, UnionMember,
};
use hozo_runtime::Error;

use crate::cursor::{Cursor, Step};
use crate::generated::{HeadedCalls, ParseError, Token};
use crate::grammar::{
    case_typings, classify_subject, decorator, decorator_head, decorators, effect_type, enclosed,
    implicit_effect_type, member_sequence, op_type, out_of_sequence, return_type, separated,
    type_expr, Checked, ClauseAt, Failure, Reader,
};
use crate::lexeme::{is_qualified_name, lexeme, Lexeme};
use crate::ranges::{chunks, kind, model_member, Chunk, Kind, ModelMember};
use crate::scoped::Scoped;
use crate::valid::{judge_comments, Calling, Judge, MemberKind, Unit};

/// 段 2 の結果（`Headed`）。
#[derive(Debug, Clone)]
pub struct Headed {
    pub(crate) scoped: Scoped,
    pub(crate) files: Rc<[HeadedFile]>,
}

#[derive(Debug)]
pub(crate) struct HeadedFile {
    pub(crate) path: String,
    /// 頭に誤りのない宣言（ファイル直下、続いて名前空間の始まり順）。
    pub(crate) declarations: Vec<Pending>,
    pub(crate) entries: Vec<Entry>,
    /// 説明コメントのタグ違反と宣言頭の誤り（書いた順）。
    pub(crate) mistakes: Vec<ParseError>,
}

#[derive(Debug)]
pub(crate) struct Pending {
    pub(crate) namespace: String,
    /// 説明のコメントを除く、最初の字句の始まり。
    pub(crate) start: Position,
    pub(crate) tree: Tree,
    /// 配線の本体を持てる宣言の未読範囲。
    pub(crate) body: Option<Chunk>,
}

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) file: String,
    pub(crate) namespace: String,
    pub(crate) name: Token,
    pub(crate) kind: Kind,
    /// デコレータ宣言の付け先（該当しないか頭に誤りがあれば `None`＝全宣言と重なる扱い）。
    pub(crate) targets: Option<Vec<String>>,
    /// 参照先としての種類（頭に誤りがあれば `None`）。
    pub(crate) sort: Option<Sort>,
    /// `implicit` の付いた op、read、効果か。
    pub(crate) implicit: bool,
    /// `export` を書いたか（頭に誤りがあれば、偽）。
    pub(crate) exported: bool,
}

/// 参照先としての宣言の種類（RES_REQ4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sort {
    Model,
    Scalar,
    /// アームを持つ union。
    Arms,
    /// 名前だけの union（メンバーなしを含む）。
    Names,
    State,
    Ambient,
    Op,
    Read,
    Effect,
    Exception,
    /// 値か op を対象にした classify。
    Classify,
    /// 例外の分類。
    Raised,
    /// 状態の分類。
    States,
    Decorator,
}

fn implicit(tree: &Tree) -> bool {
    match tree {
        Tree::Op(decl) => decl.implicit.is_some(),
        Tree::Read(decl) => decl.implicit.is_some(),
        Tree::Effect(decl) => decl.implicit.is_some(),
        _ => false,
    }
}

fn exported(tree: &Tree) -> bool {
    let modifiers = match tree {
        Tree::Scalar(decl) => &decl.modifiers,
        Tree::Model(decl) => &decl.modifiers,
        Tree::Union(decl) => &decl.modifiers,
        Tree::Exception(decl) => &decl.modifiers,
        Tree::Classify(decl) => &decl.modifiers,
        Tree::Op(decl) => &decl.modifiers,
        Tree::Decorator(DecoratorDecl::Fn(decl)) => &decl.modifiers,
        Tree::Decorator(DecoratorDecl::For(decl)) => &decl.modifiers,
        Tree::Decorator(DecoratorDecl::Alias(decl)) => &decl.modifiers,
        _ => return false,
    };
    modifiers.exported.is_some()
}

fn sort(tree: &Tree) -> Option<Sort> {
    Some(match tree {
        Tree::Model(_) => Sort::Model,
        Tree::Scalar(_) => Sort::Scalar,
        Tree::Union(union) => {
            if union.members.iter().any(|member| member.type_.is_some()) {
                Sort::Arms
            } else {
                Sort::Names
            }
        }
        Tree::State(_) => Sort::State,
        Tree::Ambient(_) => Sort::Ambient,
        Tree::Op(_) => Sort::Op,
        Tree::Read(_) => Sort::Read,
        Tree::Effect(_) => Sort::Effect,
        Tree::Exception(_) => Sort::Exception,
        Tree::Classify(decl) => match decl.subject {
            ClassifySubject::AnyException(_) => Sort::Raised,
            _ => Sort::Classify,
        },
        Tree::Decorator(_) => Sort::Decorator,
        Tree::Bind(_) => return None,
    })
}

/// デコレータ宣言の付け先種類（RES_REQ6）。
pub(crate) fn targets(tree: &Tree) -> Option<Vec<String>> {
    match tree {
        Tree::Decorator(DecoratorDecl::Fn(_)) => Some(vec!["op".to_string()]),
        Tree::Decorator(DecoratorDecl::For(decl)) => Some(kinds(&decl.targets)),
        _ => None,
    }
}

/// `for` の後ろの付け先の種類。`read fn` は `read`、`effect fn` は `effect`。
pub(crate) fn kinds(targets: &[KindRef]) -> Vec<String> {
    let kinds = targets.iter().map(|target| match target {
        KindRef::Word(word) | KindRef::Function(word, _) => word.text.clone(),
        KindRef::Case(_) => "case".to_string(),
    });
    kinds.collect()
}

fn field_name<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    r.expect_kind(&[Lexeme::Ident, Lexeme::Word], "フィールドの名前")
}

fn doc_comment(r: &mut Reader<'_>) -> Checked<Option<Token>> {
    if lexeme(&r.look()?.text) == Lexeme::DocComment {
        return Ok(Some(r.bump()?.clone()));
    }
    Ok(None)
}

fn at_end(r: &Reader<'_>) -> Checked<bool> {
    Ok(r.look()?.text.is_empty())
}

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

fn unmodified(modifiers: &Cursor) -> Checked {
    Reader::new(modifiers).done()
}

fn terminated(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    r.expect(";")?;
    r.done()
}

fn closed(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    r.expect("}")?;
    r.done()
}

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

/// デコレータ名（`fn` 以外の予約語も可。`decorator` 直後の `fn` は常に `decorator fn` の先頭）。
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

/// 宣言の種類ごとに頭の語と名前を読み、名前と残りの位置を返す。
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

fn last_type(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let found = type_expr(r)?;
    r.done()?;
    Ok(found)
}

fn typed_rest(at: &Cursor) -> Checked<TypeExpr> {
    let mut r = Reader::new(at);
    r.expect(":")?;
    last_type(&mut r)
}

pub(crate) fn member(chunk: &Chunk) -> Checked<Member> {
    match model_member(chunk) {
        ModelMember::Override => {
            let modifiers = decorated(&chunk.modifiers)?;
            let mut r = Reader::new(&chunk.head);
            let keyword = r.bump()?.clone();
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
                keyword,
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

/// 本体要素ごとに判定を求め、誤りのない要素を並べる（`plain` はデコレータ不可の要素）。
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

fn model_body(body: &[Chunk], judge: &mut dyn Judge) -> Vec<Member> {
    elements(body, MemberKind::Model, judge, |chunk, _| member(chunk))
}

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

/// `UnionMember`（修飾は説明コメントのみ。インライン model 本体は頭を読んだ後に読む）。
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
                    let open = r.bump()?.range.clone();
                    r.done()?;
                    ArmType::Inline(InlineModel {
                        members: Vec::new(),
                        range: open,
                    })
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
        Some(ArmType::Inline(opened)) => Some(ArmType::Inline(InlineModel {
            members: model_body(&chunk.body, judge),
            range: Range {
                start: opened.range.start,
                end: Reader::new(&chunk.tail).look()?.range.end.clone(),
            },
        })),
        other => other,
    };
    Ok(UnionMember {
        modifiers,
        name,
        type_,
        range: chunk.range.clone(),
    })
}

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

fn parameters(at: &Cursor) -> Checked<(Vec<Param>, Cursor)> {
    let (inside, next) = enclosed(at)?;
    let params = separated(&inside)
        .iter()
        .map(parameter)
        .collect::<Checked<Vec<Param>>>()?;
    Ok((params, next))
}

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

fn implicit_word(chunk: &Chunk) -> Option<Token> {
    chunk
        .head
        .rest()
        .first()
        .filter(|token| token.text == "implicit")
        .cloned()
}

/// op の修飾と `@extern` 引数（`implicit fn` は `@extern`・`export` 不可）。
fn op_modifiers(modifiers: &Cursor, implicit: bool) -> Checked<(Modifiers, Option<Token>)> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let mut decorators = Vec::new();
    let mut location = None;
    while r.is("@") {
        if r.ahead(1).text == "extern" {
            r.bump()?;
            // 誤り位置は他の核の印と同じく `@` の後ろの名前。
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

/// `OpDecl` の名前以降（`implicit fn` は `throws` 節のみで本体不可）。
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

fn read_target(r: &mut Reader<'_>) -> Checked<Token> {
    if r.look()?.text != "reads" {
        return Err(r.fail("reads"));
    }
    r.bump()?;
    let target = r.qualified()?.clone();
    r.done()?;
    Ok(target)
}

/// `ReadDecl` の名前以降（`implicit read fn` は戻り値必須・宛先不可）。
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

/// `EffectDecl` の名前以降（`implicit effect fn` は `:` 省略可・宛先不可）。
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

/// 例外の引数並び（括弧を書く場合は 1 つ以上）。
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

/// 宣言の名前以降を種類ごとに読む（`Unknown` は `declared_name` で弾かれるため来ない）。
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

/// 閉じ `)` のないデコレータ適用の誤り（`skip_modifiers` は対のない `(` の前で止まるため全体を修飾として読み直す）。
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
                    sort: tree.as_ref().and_then(sort),
                    implicit: tree.as_ref().is_some_and(implicit),
                    exported: tree.as_ref().is_some_and(exported),
                });
            }
            let Some(tree) = tree else {
                continue;
            };
            let wired = matches!(of, Kind::Op | Kind::Exception | Kind::Decorator);
            let lead = chunk.modifiers.rest().iter().chain(chunk.head.rest());
            let start = lead
                .filter(|token| lexeme(&token.text) != Lexeme::DocComment)
                .map(|token| token.range.start.clone())
                .next()
                .unwrap_or_else(|| chunk.range.start.clone());
            declarations.push(Pending {
                namespace: scope.name.clone(),
                start,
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
