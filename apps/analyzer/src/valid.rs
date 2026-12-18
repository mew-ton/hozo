//! 判定の葉（`validScope`・`validHead`・`validBody`）と判定単位（`Code`）。
//!
//! 判定は単位の頭（修飾・先端・終端）のみを検証し、入れ子の単位は [`Quiet`] で読み飛ばす（ANALYZER_REQ4）。

use hozo_runtime::Error;

use crate::cursor::Cursor;
use crate::generated::{CodeError, Misplaced, ScopeError, SyntaxError, Token};
use crate::grammar::Failure;
use crate::headed::{
    classify_case, declared, declared_name, member, unclosed_application, union_member,
};
use crate::lexeme::{is_qualified_name, lexeme, Lexeme};
use crate::message::{misplaced, mistake};
use crate::ranges::{kind, skip_modifiers, Chunk};
use crate::tags;
use crate::wiring::{element_failure, sequence_failure};

#[derive(Debug, Clone)]
pub struct Code {
    pub(crate) path: String,
    pub(crate) unit: Unit,
}

impl Code {
    pub(crate) fn new(path: &str, unit: Unit) -> Code {
        Code {
            path: path.to_string(),
            unit,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Unit {
    /// 名前空間の頭（修飾から対の `}` またはスキップ先・`{` 位置の後ろ側まで）。
    NamespaceHead(Cursor),
    /// 説明コメント（`plain` はデコレータ不可の箇所か）。
    Comment {
        comment: Token,
        plain: bool,
    },
    Declaration(Chunk),
    Member(Chunk, MemberKind),
    Element(Chunk, ElementKind),
    Sequence(Chunk, SequenceKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberKind {
    Model,
    Union,
    Classify,
}

/// 配線ブロック内の要素種別（先頭語と位置から決まる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ElementKind {
    Statement,
    Throw,
    TryPart,
    CatchPart,
    Arm,
    DisjointArm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SequenceKind {
    /// 文の並び（`throwable` は末尾の `throw` 文を許すブロック）。
    Statements {
        throwable: bool,
    },
    Arms,
    Disjoint,
}

/// 名前空間の頭の最初の違反（期待したものと字句位置。字句数なら終端）。
fn namespace_violation(tokens: &[Token]) -> Option<(&'static str, usize)> {
    let word = skip_modifiers(tokens, 0);
    let modifier = (0..word).find(|at| *at != 0 || lexeme(&tokens[*at].text) != Lexeme::DocComment);
    let name = word + 1;
    let open = word + 2;
    if let Some(at) = modifier {
        return Some(("namespace", at));
    }
    if !tokens
        .get(name)
        .is_some_and(|token| is_qualified_name(&token.text))
    {
        return Some(("名前空間の名前", name));
    }
    if tokens.get(open).is_none_or(|token| token.text != "{") {
        return Some(("{", open));
    }
    let mut depth = 0usize;
    for token in &tokens[open..] {
        match token.text.as_str() {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return None;
                }
            }
            _ => {}
        }
    }
    Some(("}", tokens.len()))
}

pub(crate) fn valid_scope(code: &Code) -> ScopeError {
    let found = match &code.unit {
        Unit::NamespaceHead(at) => namespace_violation(at.rest()).map(|(expected, index)| {
            let token = at.rest().get(index).unwrap_or(at.end()).clone();
            misplaced(&code.path, expected, token)
        }),
        Unit::Comment { comment, plain } => tags::violation(comment, *plain)
            .map(|(expected, token)| misplaced(&code.path, expected, token)),
        _ => None,
    };
    found.map_or(ScopeError::NoError, ScopeError::OrderError)
}

fn code_error(path: &str, failure: Option<Failure>) -> CodeError {
    match failure.map(|failure| mistake(path, failure)) {
        None => CodeError::NoError,
        Some(SyntaxError::OrderError(found)) => CodeError::OrderError(found),
        Some(SyntaxError::LexicalError(found)) => CodeError::LexicalError(found),
        Some(SyntaxError::RangeError(found)) => CodeError::RangeError(found),
    }
}

fn comment_failure(comment: &Token, plain: bool) -> Option<Failure> {
    tags::violation(comment, plain).map(|(expected, found)| Failure::Order {
        expected: expected.to_string(),
        found,
    })
}

/// 宣言頭の最初の誤り（未閉鎖デコレータ適用→名前まで→名前以降の順）。
fn declaration_failure(chunk: &Chunk) -> Option<Failure> {
    if let Some(failure) = unclosed_application(chunk) {
        return Some(failure);
    }
    let of = kind(chunk);
    let named = match declared_name(chunk, of) {
        Ok(named) => named,
        Err(failure) => return Some(failure),
    };
    declared(chunk, &named, of, &mut Quiet).err()
}

pub(crate) fn valid_head(code: &Code) -> CodeError {
    let failure = match &code.unit {
        Unit::Comment { comment, plain } => comment_failure(comment, *plain),
        Unit::Declaration(chunk) => declaration_failure(chunk),
        Unit::Member(chunk, MemberKind::Model) => member(chunk).err(),
        Unit::Member(chunk, MemberKind::Union) => union_member(chunk, &mut Quiet).err(),
        Unit::Member(chunk, MemberKind::Classify) => classify_case(chunk).err(),
        _ => None,
    };
    code_error(&code.path, failure)
}

pub(crate) fn valid_body(code: &Code) -> CodeError {
    let failure = match &code.unit {
        Unit::Element(chunk, of) => element_failure(chunk, *of),
        Unit::Sequence(chunk, of) => sequence_failure(chunk, *of),
        _ => None,
    };
    code_error(&code.path, failure)
}

pub(crate) trait Judge {
    fn judge(&mut self, unit: Unit) -> Option<SyntaxError>;
    fn record(&mut self, mistake: SyntaxError);
}

/// 入れ子単位の誤りを捨てる判定実装。
pub(crate) struct Quiet;

impl Judge for Quiet {
    fn judge(&mut self, _unit: Unit) -> Option<SyntaxError> {
        None
    }

    fn record(&mut self, _mistake: SyntaxError) {}
}

pub(crate) fn syntax_error(found: CodeError) -> Option<SyntaxError> {
    match found {
        CodeError::NoError => None,
        CodeError::OrderError(found) => Some(SyntaxError::OrderError(found)),
        CodeError::LexicalError(found) => Some(SyntaxError::LexicalError(found)),
        CodeError::RangeError(found) => Some(SyntaxError::RangeError(found)),
    }
}

/// 生成された口経由で判定を呼び、口が誤りを返した後は以降を打ち切る。
pub(crate) struct Calling<'a> {
    path: &'a str,
    ask: &'a dyn Fn(&Code) -> Result<CodeError, Error>,
    pub(crate) mistakes: Vec<SyntaxError>,
    pub(crate) error: Option<Error>,
}

impl<'a> Calling<'a> {
    pub(crate) fn new(path: &'a str, ask: &'a dyn Fn(&Code) -> Result<CodeError, Error>) -> Self {
        Calling {
            path,
            ask,
            mistakes: Vec::new(),
            error: None,
        }
    }
}

impl Judge for Calling<'_> {
    fn judge(&mut self, unit: Unit) -> Option<SyntaxError> {
        if self.error.is_some() {
            return None;
        }
        match (self.ask)(&Code::new(self.path, unit)) {
            Ok(found) => syntax_error(found),
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }

    fn record(&mut self, mistake: SyntaxError) {
        self.mistakes.push(mistake);
    }
}

pub(crate) fn judge_comments(judge: &mut dyn Judge, modifiers: &Cursor, plain: bool) {
    for token in modifiers.rest() {
        if lexeme(&token.text) == Lexeme::DocComment {
            if let Some(found) = judge.judge(Unit::Comment {
                comment: token.clone(),
                plain,
            }) {
                judge.record(found);
            }
        }
    }
}

pub(crate) fn scope_error(found: ScopeError) -> Option<Misplaced> {
    match found {
        ScopeError::NoError => None,
        ScopeError::OrderError(found) => Some(found),
    }
}
