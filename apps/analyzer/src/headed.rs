//! 段 2（`headed`）: 宣言の頭と model・union・classify 本体の要素を読み、構文木と宣言表を作る。
//!
//! 名前まで読めた宣言は `bind` を除き宣言表に入れる。誤りは `ANALYZER_REQ4` の単位に閉じ込め、
//! 配線の本体（op・例外・`decorator fn`）は未読の範囲のまま残す。

mod headed_file;
mod implicit;
mod union_decl;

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

use headed_file::*;
use implicit::*;
use union_decl::*;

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
