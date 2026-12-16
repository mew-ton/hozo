//! 段 2（葉 `headed`）: 名前空間の直下のコードを、宣言ごとに分け、宣言の、説明のコメントの中のタグ、頭、model、union、classify の
//! 本体の要素を読み、配線の本体のない宣言の木と、宣言の表にする。生成規則の持ち主は `main/docs/grammar.md`。
//!
//! - 宣言の頭は、名前まで（[`declared_name`]）を読んでから、その後ろ（[`declared`]）を読む。名前まで読めた宣言は、`bind` を除き、
//!   宣言の表に入る。名前までに誤りがあれば、その宣言の誤りは、その誤り一つ。
//! - 誤りは、`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ4` の単位に閉じ込める: 宣言の頭の誤りは、宣言一つにつき一つまでで、
//!   その宣言は、木にならない。model、union、classify の本体の要素の頭の誤りは、要素一つにつき一つまでで、その要素だけが、木から
//!   欠ける。説明のコメントの中のタグの違反は、コメント一つにつき一つまでで、木には、出ない。
//! - 配線の本体（op、例外、`decorator fn` の本体）は、読まずに、範囲のまま残す（段 3 が読む）。

use std::rc::Rc;

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    AmbientDecl, ArmType, BindDecl, ClassifyCase, ClassifyDecl, EffectDecl, ExceptionDecl, Field,
    Index, Member, ModelDecl, Modifiers, OpDecl, Override, Param, ReadDecl, ReadType, ScalarDecl,
    StateDecl, Tree, TypeExpr, TypeOrKeyword, UnionDecl, UnionMember,
};
use crate::cursor::{Cursor, Step};
use crate::generated::{Mistake, Token};
use crate::grammar::{
    case_typings, classify_subject, decorator_head, decorators, effect_type, enclosed,
    member_sequence, op_type, out_of_sequence, return_type, separated, type_expr, Checked, Failure,
    Reader,
};
use crate::lexeme::{is_qualified_name, lexeme, Lexeme};
use crate::message::mistake;
use crate::ranges::{chunks, kind, model_member, Chunk, Kind, ModelMember};
use crate::scoped::Scoped;
use crate::tags;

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
    /// 説明のコメントの中のタグの違反と、頭の誤り。書いた順
    pub(crate) mistakes: Vec<Mistake>,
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

/// デコレータの宣言の名前（`main/docs/grammar.md`「識別子」の `DecoratorName`）: 命名か、`fn` でない予約語。`decorator` の直後の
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
/// | `AmbientScalar` | `ambient`、`scalar`、命名 |
/// | `Decorator` | `decorator`、`fn`（省ける）、デコレータの宣言の名前 |
/// | `Unknown` | 順序の違反。位置は、先端の、最初の字句 |
/// | ほか（`Op` も: 頭の語が `fn`） | 頭の語、命名 |
fn declared_name(declaration: &Chunk, of: Kind) -> Checked<Step> {
    let mut r = Reader::new(&declaration.head);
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

/// 宣言一つの、名前の後ろを読んだ結果: 宣言の木と、本体の中の要素の誤り。
struct Read {
    tree: Tree,
    inner: Vec<Failure>,
}

impl Read {
    fn of(tree: Tree) -> Read {
        Read {
            tree,
            inner: Vec::new(),
        }
    }
}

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
fn member(chunk: &Chunk) -> Checked<Member> {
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

/// 本体の要素ごとに、説明のコメントの中のタグと、要素の頭を読み、誤りのなかった要素を並べる。`plain` は、デコレータを付けられない
/// 要素（union のメンバー）か。
fn elements<T>(
    body: &[Chunk],
    plain: bool,
    mut element: impl FnMut(&Chunk, &mut Vec<Failure>) -> Checked<T>,
) -> (Vec<T>, Vec<Failure>) {
    let mut found = Vec::new();
    let mut failures = Vec::new();
    for chunk in body {
        failures.extend(tags::violations(&chunk.modifiers, plain));
        match element(chunk, &mut failures) {
            Ok(one) => found.push(one),
            Err(failure) => failures.push(failure),
        }
    }
    (found, failures)
}

/// model の本体（`ModelBody`）。
fn model_body(body: &[Chunk]) -> (Vec<Member>, Vec<Failure>) {
    elements(body, false, |chunk, _| member(chunk))
}

/// `ModelDecl` の、名前の後ろ: `extends` と名前（省ける）、`{`。終端は `}`。本体は、model の本体。
fn model_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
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
    let (members, inner) = model_body(&chunk.body);
    Ok(Read {
        tree: Tree::Model(ModelDecl {
            modifiers,
            name: named.token.clone(),
            base,
            members,
            range: chunk.range.clone(),
        }),
        inner,
    })
}

/// `ScalarDecl` の、`ambient` を書かない形の、名前の後ろ: `extends`、型。終端は `;`。
fn scalar_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("extends")?;
    let base = last_type(&mut r)?;
    terminated(&chunk.tail)?;
    Ok(Read::of(Tree::Scalar(ScalarDecl {
        modifiers,
        ambient: None,
        name: named.token.clone(),
        base: Some(base),
        range: chunk.range.clone(),
    })))
}

/// `ScalarDecl` の、`ambient` で始まる形の、名前の後ろ: `extends` と型（省ける）。終端は `;`。
fn ambient_scalar_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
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
    Ok(Read::of(Tree::Scalar(ScalarDecl {
        modifiers,
        ambient: Some(ambient),
        name: named.token.clone(),
        base,
        range: chunk.range.clone(),
    })))
}

/// `StateDecl` の、名前の後ろ: `:`、型。終端は `;`。
fn state_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = decorated(&chunk.modifiers)?;
    let type_ = typed_rest(&named.next)?;
    terminated(&chunk.tail)?;
    Ok(Read::of(Tree::State(StateDecl {
        modifiers,
        name: named.token.clone(),
        type_,
        range: chunk.range.clone(),
    })))
}

/// `AmbientDecl` の、名前の後ろ: `:`、型。終端は `;`。
fn ambient_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = decorated(&chunk.modifiers)?;
    let type_ = typed_rest(&named.next)?;
    terminated(&chunk.tail)?;
    Ok(Read::of(Tree::Ambient(AmbientDecl {
        modifiers,
        name: named.token.clone(),
        type_,
        range: chunk.range.clone(),
    })))
}

/// `UnionMember`: 修飾した名前だけか、命名と、`:` とアームの型（省ける）。終端は、`;` か、`}` `;`。本体（その場で書く model）は、
/// model の本体。修飾は、説明のコメントだけ。頭に誤りがあれば、本体の要素の誤りは、出さない。
fn union_member(chunk: &Chunk, failures: &mut Vec<Failure>) -> Checked<UnionMember> {
    let (inline, inner) = model_body(&chunk.body);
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
                    ArmType::Inline(inline)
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
    failures.extend(inner);
    Ok(UnionMember {
        modifiers,
        name,
        type_,
        range: chunk.range.clone(),
    })
}

/// `UnionDecl` の、名前の後ろ: `{`。終端は `}`。本体は、union のメンバーの並び。
fn union_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("{")?;
    r.done()?;
    closed(&chunk.tail)?;
    let (members, inner) = elements(&chunk.body, true, union_member);
    Ok(Read {
        tree: Tree::Union(UnionDecl {
            modifiers,
            name: named.token.clone(),
            members,
            range: chunk.range.clone(),
        }),
        inner,
    })
}

/// 引数一つ（`OpParam`）: 命名、`:`、型。
fn parameter(at: &Cursor) -> Checked<Param> {
    let mut r = Reader::new(at);
    let name = r.ident()?.clone();
    r.expect(":")?;
    let type_ = last_type(&mut r)?;
    Ok(Param {
        range: Range {
            start: name.range.start.clone(),
            end: type_.range.end.clone(),
        },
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

/// op の先端の終わり: 本体の `{` が、あれば、来る。
fn op_end(r: &mut Reader<'_>) -> Checked {
    match r.look()?.text.as_str() {
        "{" => {
            r.bump()?;
            r.done()
        }
        "" => Ok(()),
        _ => Err(r.fail("; か {")),
    }
}

/// `OpDecl` の、名前の後ろ: 引数の並び、`:` と関数の型（省ける）、本体の `{`（省ける）。終端は、本体があれば `}`、なければ `;`。
fn op_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = exportable(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    let type_ = if r.look()?.text == ":" {
        r.bump()?;
        let found = op_type(&mut r)?;
        op_end(&mut r)?;
        Some(found)
    } else {
        op_end(&mut r)?;
        None
    };
    finished(chunk)?;
    Ok(Read::of(Tree::Op(OpDecl {
        modifiers,
        name: named.token.clone(),
        params,
        type_,
        body: None,
        range: chunk.range.clone(),
    })))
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

/// `ReadDecl` の、名前の後ろ: 引数の並び、`:`、戻り値の型（省ける）、宛先。終端は `;`。
fn read_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = decorated(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    r.expect(":")?;
    let returns = if r.look()?.text == "reads" {
        None
    } else {
        Some(return_type(&mut r)?)
    };
    let target = read_target(&mut r)?;
    terminated(&chunk.tail)?;
    Ok(Read::of(Tree::Read(ReadDecl {
        modifiers,
        name: named.token.clone(),
        params,
        type_: ReadType { returns, target },
        range: chunk.range.clone(),
    })))
}

/// `EffectDecl` の、名前の後ろ: 引数の並び、`:`、効果の関数の型。終端は `;`。
fn effect_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = decorated(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    r.expect(":")?;
    let type_ = effect_type(&r.cursor())?;
    terminated(&chunk.tail)?;
    Ok(Read::of(Tree::Effect(EffectDecl {
        modifiers,
        name: named.token.clone(),
        params,
        type_,
        range: chunk.range.clone(),
    })))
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
fn exception_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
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
    Ok(Read::of(Tree::Exception(ExceptionDecl {
        modifiers,
        name: named.token.clone(),
        params,
        shape,
        body: None,
        range: chunk.range.clone(),
    })))
}

/// `BindDecl` の、名前の後ろ: `to`、名前、`.`、`*` か `**`。修飾は、持たない。終端は `;`。
fn bind_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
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
    Ok(Read::of(Tree::Bind(BindDecl {
        name: named.token.clone(),
        target,
        wildcard,
        range: chunk.range.clone(),
    })))
}

/// `ClassifyCase`: 命名、`:` と `CaseTyping` の並び（省ける）。終端は `;`。
fn classify_case(chunk: &Chunk) -> Checked<ClassifyCase> {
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
fn classify_decl(chunk: &Chunk, named: &Step) -> Checked<Read> {
    let modifiers = exportable(&chunk.modifiers)?;
    let subject = classify_subject(&named.next)?;
    closed(&chunk.tail)?;
    let (cases, inner) = elements(&chunk.body, false, |chunk, _| classify_case(chunk));
    Ok(Read {
        tree: Tree::Classify(ClassifyDecl {
            modifiers,
            name: named.token.clone(),
            subject,
            cases,
            range: chunk.range.clone(),
        }),
        inner,
    })
}

/// 宣言一つの、名前の後ろを、宣言の種類ごとに読む。どの種類でもない宣言は、[`declared_name`] が、名前までで、順序の違反に
/// するので、ここには、来ない。
fn declared(chunk: &Chunk, named: &Step, of: Kind) -> Checked<Read> {
    match of {
        Kind::Model => model_decl(chunk, named),
        Kind::Scalar => scalar_decl(chunk, named),
        Kind::AmbientScalar => ambient_scalar_decl(chunk, named),
        Kind::Union => union_decl(chunk, named),
        Kind::State => state_decl(chunk, named),
        Kind::Ambient => ambient_decl(chunk, named),
        Kind::Op => op_decl(chunk, named),
        Kind::Read => read_decl(chunk, named),
        Kind::Effect => effect_decl(chunk, named),
        Kind::Exception => exception_decl(chunk, named),
        Kind::Classify => classify_decl(chunk, named),
        Kind::Decorator => Ok(Read::of(Tree::Decorator(decorator_head(chunk, named)?))),
        Kind::Bind => bind_decl(chunk, named),
        Kind::Unknown => Err(out_of_sequence("宣言", chunk.head.end())),
    }
}

/// 対の `)` のないデコレータの適用の誤り: 修飾が `@` か `@` と名前で終わり、先端が `(` で始まる範囲（[`crate::ranges::skip_modifiers`]
/// は、対のない `(` の前で止まる）。範囲の字句の全部を、修飾として読み、順序を外した字句を返す。
fn unclosed_application(chunk: &Chunk) -> Option<Failure> {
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
fn headed_file(file: &crate::scoped::ScopedFile) -> HeadedFile {
    let mut found = HeadedFile {
        path: file.path.clone(),
        declarations: Vec::new(),
        entries: Vec::new(),
        mistakes: Vec::new(),
    };
    let path = file.path.as_str();
    for scope in &file.scopes {
        for chunk in chunks(&scope.code) {
            for failure in tags::violations(&chunk.modifiers, false) {
                found.mistakes.push(mistake(path, failure));
            }
            if let Some(failure) = unclosed_application(&chunk) {
                found.mistakes.push(mistake(path, failure));
                continue;
            }
            let of = kind(&chunk);
            let named = match declared_name(&chunk, of) {
                Ok(named) => named,
                Err(failure) => {
                    found.mistakes.push(mistake(path, failure));
                    continue;
                }
            };
            let read = declared(&chunk, &named, of);
            if of != Kind::Bind {
                found.entries.push(Entry {
                    file: path.to_string(),
                    namespace: scope.name.clone(),
                    name: named.token,
                    kind: of,
                });
            }
            match read {
                Ok(read) => {
                    found
                        .mistakes
                        .extend(read.inner.into_iter().map(|failure| mistake(path, failure)));
                    let wired = matches!(of, Kind::Op | Kind::Exception | Kind::Decorator);
                    found.declarations.push(Pending {
                        namespace: scope.name.clone(),
                        tree: read.tree,
                        body: wired.then_some(chunk),
                    });
                }
                Err(failure) => found.mistakes.push(mistake(path, failure)),
            }
        }
    }
    found
}

/// 葉 `headed`。
pub(crate) fn headed(scoped: &Scoped) -> Headed {
    Headed {
        scoped: scoped.clone(),
        files: scoped.files.iter().map(headed_file).collect(),
    }
}
