//! 判定の葉（`validScope`、`validHead`、`validBody`）と、その引数の単位（`spec/analyzer.hozo` の `ambient` の型 `Code`）。
//!
//! - 単位の種類（[`Unit`]）は、`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ4` の表の行。単位を作るのは、段の葉で、単位の
//!   字句は、段の葉が分けた範囲（[`Chunk`]）か、字句の並び（[`Cursor`]）のまま持つ。
//! - 判定は、単位の頭（修飾、先端、終端）だけを読む。単位の中の単位（model の本体の要素、配線のブロックの要素）は、読まない:
//!   宣言の判定は、本体の要素を、誤りを捨てる読み方（[`Quiet`]）で読む。
//! - 段の葉は、判定の結果を、[`Judge`] を通して受け取る: 中の単位を読むたびに、判定を求め、誤りを、段の誤りの並びに足す。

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

/// 誤りを閉じ込める単位一つ: 単位を含むファイルのパスと、単位。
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

/// 単位の種類と、その字句。
#[derive(Debug, Clone)]
pub(crate) enum Unit {
    /// 名前空間の頭: 名前空間の修飾から、対の `}` まで（閉じなければ、ファイルの終わりまで。頭に違反があれば、
    /// [`crate::scoped`] が読み飛ばす所と、`{` の来る位置の、後ろの方まで）
    NamespaceHead(Cursor),
    /// 説明のコメント一つ。`plain` は、デコレータを付けられない所（名前空間、union のメンバー）のコメントか
    Comment { comment: Token, plain: bool },
    /// 宣言の頭
    Declaration(Chunk),
    /// 本体の中の要素の頭
    Member(Chunk, MemberKind),
    /// 配線のブロックの中の、文一つか、アーム一つの頭
    Element(Chunk, ElementKind),
    /// 配線のブロック一つの、要素の並び: ブロックを持つ範囲
    Sequence(Chunk, SequenceKind),
}

/// 本体の中の要素の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberKind {
    /// model の本体（`ModelBody`）の要素
    Model,
    /// union のメンバー
    Union,
    /// 分類のケース
    Classify,
}

/// 配線のブロックの中の要素の種類。読み分けは、ブロックが、要素の頭の語と、位置から決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ElementKind {
    /// 文（`try`、`catch`、`throw` のほか）
    Statement,
    /// `throw` の文
    Throw,
    /// `try` とそのブロック
    TryPart,
    /// `catch` とそのブロック
    CatchPart,
    /// `match` と `CatchArms` のアーム
    Arm,
    /// `disjoint` のアーム
    DisjointArm,
}

/// 配線のブロックの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SequenceKind {
    /// 文の並び。`throwable` は、最後の文に、`throw` の文を書けるブロック
    Statements { throwable: bool },
    /// `match` と `CatchArms` のアームの並び
    Arms,
    /// `disjoint` のアームの並び
    Disjoint,
}

// ---- 判定の葉 ----

/// 名前空間の頭の、最初の違反: 来るはずだったものと、来た字句の位置（`tokens` の中。字句の数なら、並びの終わり）。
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

/// 段 1 の単位一つを確かめる（葉 `validScope`）。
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

/// 構文の誤りの、判定の結果。
fn code_error(path: &str, failure: Option<Failure>) -> CodeError {
    match failure.map(|failure| mistake(path, failure)) {
        None => CodeError::NoError,
        Some(SyntaxError::OrderError(found)) => CodeError::OrderError(found),
        Some(SyntaxError::LexicalError(found)) => CodeError::LexicalError(found),
        Some(SyntaxError::RangeError(found)) => CodeError::RangeError(found),
    }
}

/// 説明のコメント一つの、タグの違反。
fn comment_failure(comment: &Token, plain: bool) -> Option<Failure> {
    tags::violation(comment, plain).map(|(expected, found)| Failure::Order {
        expected: expected.to_string(),
        found,
    })
}

/// 宣言の頭の、最初の誤り: 対のないデコレータの適用、名前まで、名前の後ろの順。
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

/// 段 2 の単位一つを確かめる（葉 `validHead`）。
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

/// 段 3 の単位一つを確かめる（葉 `validBody`）。
pub(crate) fn valid_body(code: &Code) -> CodeError {
    let failure = match &code.unit {
        Unit::Element(chunk, of) => element_failure(chunk, *of),
        Unit::Sequence(chunk, of) => sequence_failure(chunk, *of),
        _ => None,
    };
    code_error(&code.path, failure)
}

// ---- 段の葉が、判定を受け取る ----

/// 段の葉が、中の単位を読むときに、判定を求める先。
pub(crate) trait Judge {
    /// 単位 `unit` の誤り。なければ、ない。
    fn judge(&mut self, unit: Unit) -> Option<SyntaxError>;
    /// 誤り `mistake` を、段の誤りの並びに足す。
    fn record(&mut self, mistake: SyntaxError);
}

/// 誤りを捨てる読み方: 判定の葉が、単位の中の単位を、読み飛ばすときに使う。
pub(crate) struct Quiet;

impl Judge for Quiet {
    fn judge(&mut self, _unit: Unit) -> Option<SyntaxError> {
        None
    }

    fn record(&mut self, _mistake: SyntaxError) {}
}

/// 判定の結果のうち、誤りのあったもの。
pub(crate) fn syntax_error(found: CodeError) -> Option<SyntaxError> {
    match found {
        CodeError::NoError => None,
        CodeError::OrderError(found) => Some(SyntaxError::OrderError(found)),
        CodeError::LexicalError(found) => Some(SyntaxError::LexicalError(found)),
        CodeError::RangeError(found) => Some(SyntaxError::RangeError(found)),
    }
}

/// 段の葉の、ファイル一つの判定: 判定の葉を、生成した口（`calls`）を通して呼ぶ `ask` と、見つけた誤り。口が誤りを返したら、
/// その後は、判定を求めない（段の葉は、その誤りを返す）。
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

/// 説明のコメントの字句ごとに、判定を求め、誤りを足す。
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

/// 順序の違反を、段 1 の誤りにする。
pub(crate) fn scope_error(found: ScopeError) -> Option<Misplaced> {
    match found {
        ScopeError::NoError => None,
        ScopeError::OrderError(found) => Some(found),
    }
}
