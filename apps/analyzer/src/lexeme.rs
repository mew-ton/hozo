//! 字句: 文字の並びから、字句一つを読む（`main/docs/grammar.md`「字句」）。
//!
//! 字句（`Token`）は、文字と位置だけを持ち、種類を持たない。種類は、文字から、[`lexeme`] で読み直す: 葉 `tokens` の切り方と、
//! 葉 `step` と分類 `Role` の読み方は、同じ [`scan`] を使う。

use hozo_common::generated::{Position, Range};

use crate::generated::Token;

/// 字句の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lexeme {
    /// 並びの終わりを表す字句（`Cursor.end`）: 文字を持たない
    End,
    /// 説明のコメント（`DocComment`）
    DocComment,
    /// 予約語
    Word,
    /// 予約語でない、要素が一つの名前（`Ident`）
    Ident,
    /// `.` でつないだ、要素が二つ以上の名前。先頭のほかの要素は、予約語でもよい
    Name,
    /// `Int`
    Int,
    /// `Float`
    Float,
    /// `Duration`
    Duration,
    /// `String`
    Str,
    /// 記号
    Symbol,
    /// 字句として読めない文字の並び
    Unreadable,
}

/// `main/docs/grammar.md`「予約語」の表の語。
const RESERVED: &[&str] = &[
    "namespace",
    "model",
    "scalar",
    "union",
    "state",
    "fn",
    "op",
    "exception",
    "effect",
    "read",
    "classify",
    "decorator",
    "bind",
    "ambient",
    "export",
    "override",
    "extends",
    "of",
    "on",
    "to",
    "by",
    "for",
    "as",
    "effects",
    "reads",
    "throws",
    "prevents",
    "keeps",
    "catches",
    "recovers",
    "halts",
    "ignores",
    "any",
    "case",
    "val",
    "return",
    "match",
    "disjoint",
    "collect",
    "default",
    "else",
    "none",
    "throw",
    "try",
    "catch",
    "true",
    "false",
];

/// 二文字以上の記号。長いものから試す。
const LONG_SYMBOLS: &[&str] = &["...", "**", "=>", "->", "??"];
/// 一文字の記号。
const SYMBOLS: &[u8] = b"{}()[]<>:;,.=?|@*";

/// `Duration` の単位と、ナノ秒での長さ。
const UNITS: &[(&str, i128)] = &[
    ("ms", 1_000_000),
    ("s", 1_000_000_000),
    ("m", 60_000_000_000),
    ("h", 3_600_000_000_000),
    ("d", 86_400_000_000_000),
];

pub(crate) fn is_reserved(text: &str) -> bool {
    RESERVED.contains(&text)
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_ident_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// `text` が、`Ident` の形（予約語も含む）か。
pub(crate) fn is_ident_shape(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.first().is_some_and(|b| is_ident_start(*b)) && bytes.iter().all(|b| is_ident_part(*b))
}

/// 字句の文字 `text` の種類。
pub(crate) fn lexeme(text: &str) -> Lexeme {
    if text.is_empty() {
        return Lexeme::End;
    }
    match scan(text) {
        (len, kind) if len == text.len() => kind,
        _ => Lexeme::Unreadable,
    }
}

/// 型の範囲を超えるリテラルか（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ3`: 整数は、64 ビット符号付き。`duration` は、
/// ナノ秒で同じ範囲）。
pub(crate) fn out_of_range(text: &str) -> bool {
    match lexeme(text) {
        Lexeme::Int => text.parse::<i64>().is_err(),
        Lexeme::Duration => {
            let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            let unit = &text[digits.len()..];
            let nanos = UNITS
                .iter()
                .find(|(name, _)| *name == unit)
                .map(|(_, n)| *n);
            match (digits.parse::<i128>(), nanos) {
                (Ok(count), Some(nanos)) => count
                    .checked_mul(nanos)
                    .is_none_or(|total| total > i128::from(i64::MAX)),
                _ => true,
            }
        }
        _ => false,
    }
}

/// 名前の字句の要素（`.` で分けたもの）。
pub(crate) fn elements(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split('.')
}

/// `QualifiedName` として読めるか: `Ident` か、どの要素も予約語でない `Name`。
pub(crate) fn is_qualified_name(text: &str) -> bool {
    match lexeme(text) {
        Lexeme::Ident => true,
        Lexeme::Name => elements(text).all(|element| !is_reserved(element)),
        _ => false,
    }
}

/// 空白でも、捨てるコメントでもない文字から始まる `s` の頭から、字句一つを読む。戻り値は、字句のバイト数と種類。
pub(crate) fn scan(s: &str) -> (usize, Lexeme) {
    let bytes = s.as_bytes();
    let first = bytes[0];
    if s.starts_with("/**") && !s.starts_with("/**/") {
        return match s[3..].find("*/") {
            Some(at) => (at + 5, Lexeme::DocComment),
            None => (s.len(), Lexeme::Unreadable),
        };
    }
    if is_ident_start(first) {
        return scan_name(s);
    }
    if first.is_ascii_digit() || (first == b'-' && bytes.get(1).is_some_and(u8::is_ascii_digit)) {
        return scan_number(s);
    }
    if s.starts_with("\"\"\"") {
        return scan_text_block(s);
    }
    if first == b'"' {
        return scan_quoted(s);
    }
    if let Some(symbol) = LONG_SYMBOLS.iter().find(|symbol| s.starts_with(**symbol)) {
        return (symbol.len(), Lexeme::Symbol);
    }
    if SYMBOLS.contains(&first) {
        return (1, Lexeme::Symbol);
    }
    // 読めない文字。ASCII でない文字は、続く限り、一つの字句にまとめる
    let mut chars = s.char_indices();
    chars.next();
    let end = chars
        .find(|(_, c)| c.is_ascii())
        .map_or(s.len(), |(at, _)| at);
    (end, Lexeme::Unreadable)
}

fn ident_len(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| is_ident_part(**b)).count()
}

/// 名前か予約語。先頭が予約語でなければ、`.` で続く要素を、予約語も含めて、一つの字句にまとめる（`main/docs/grammar.md`「識別子」）。
fn scan_name(s: &str) -> (usize, Lexeme) {
    let bytes = s.as_bytes();
    let mut len = ident_len(bytes);
    if is_reserved(&s[..len]) {
        return (len, Lexeme::Word);
    }
    let mut kind = Lexeme::Ident;
    while bytes.get(len) == Some(&b'.') && bytes.get(len + 1).is_some_and(|b| is_ident_start(*b)) {
        len += 1 + ident_len(&bytes[len + 1..]);
        kind = Lexeme::Name;
    }
    (len, kind)
}

/// `Int`、`Float`、`Duration`。数字に、単位でない英数字が続く並びは、読めない字句。
fn scan_number(s: &str) -> (usize, Lexeme) {
    let bytes = s.as_bytes();
    let negative = bytes[0] == b'-';
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let mut len = usize::from(negative);
    len += digits(len);
    let mut kind = Lexeme::Int;
    if bytes.get(len) == Some(&b'.') && bytes.get(len + 1).is_some_and(u8::is_ascii_digit) {
        len += 1;
        len += digits(len);
        kind = Lexeme::Float;
    }
    let suffix = ident_len(&bytes[len..]);
    if suffix == 0 {
        return (len, kind);
    }
    let unit = &s[len..len + suffix];
    let is_duration =
        kind == Lexeme::Int && !negative && UNITS.iter().any(|(name, _)| *name == unit);
    let kind = if is_duration {
        Lexeme::Duration
    } else {
        Lexeme::Unreadable
    };
    (len + suffix, kind)
}

/// `at` にある `\` から始まるエスケープ（`Escape`）のバイト数。エスケープでなければ `None`。
fn escape_len(bytes: &[u8], at: usize) -> Option<usize> {
    match bytes.get(at + 1)? {
        b'"' | b'\\' | b'n' | b't' | b'r' => Some(2),
        b'u' if bytes.get(at + 2) == Some(&b'{') => {
            let hex = bytes[at + 3..]
                .iter()
                .take_while(|b| b.is_ascii_hexdigit())
                .count();
            (hex > 0 && bytes.get(at + 3 + hex) == Some(&b'}')).then_some(hex + 4)
        }
        _ => None,
    }
}

/// `Quoted`。閉じないまま行が終わる並びと、エスケープでない `\` を持つ並びは、読めない字句。
fn scan_quoted(s: &str) -> (usize, Lexeme) {
    let bytes = s.as_bytes();
    let mut at = 1;
    let mut kind = Lexeme::Str;
    loop {
        match bytes.get(at) {
            None | Some(b'\n') => return (at, Lexeme::Unreadable),
            Some(b'"') => return (at + 1, kind),
            Some(b'\\') => match escape_len(bytes, at) {
                Some(len) => at += len,
                None => {
                    kind = Lexeme::Unreadable;
                    at += 1;
                }
            },
            Some(_) => at += 1,
        }
    }
}

/// `TextBlock`。閉じないままの並びと、行の決まり（[`text_block_is_valid`]）を外した並びは、読めない字句。
fn scan_text_block(s: &str) -> (usize, Lexeme) {
    let bytes = s.as_bytes();
    let mut at = 3;
    let mut escapes_ok = true;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            match escape_len(bytes, at) {
                Some(len) => at += len,
                None => {
                    escapes_ok = false;
                    at += 1;
                }
            }
        } else if bytes[at..].starts_with(b"\"\"\"") {
            let valid = escapes_ok && text_block_is_valid(&s[3..at]);
            let kind = if valid {
                Lexeme::Str
            } else {
                Lexeme::Unreadable
            };
            return (at + 3, kind);
        } else {
            at += 1;
        }
    }
    (s.len(), Lexeme::Unreadable)
}

/// 開きと閉じの `"""` の間 `inner` が、`TextBlock` の行の決まりに合うか: 開きの後ろは、空白だけで行が終わる。閉じの前は、
/// 空白だけ（字下げ）。中身の行は、字下げで始まるか、空白だけ。
fn text_block_is_valid(inner: &str) -> bool {
    let blank = |line: &str| line.chars().all(|c| c == ' ' || c == '\t' || c == '\r');
    let Some((opening, lines)) = inner.split_once('\n') else {
        return false;
    };
    let (content, indent) = lines.rsplit_once('\n').unwrap_or(("", lines));
    let indent_ok = indent.chars().all(|c| c == ' ' || c == '\t');
    let lines_ok = lines.len() == indent.len()
        || content
            .split('\n')
            .all(|line| line.starts_with(indent) || blank(line));
    blank(opening) && indent_ok && lines_ok
}

/// 位置 `from` から、文字の並び `text` を読み進めた位置。列は、Unicode のコードポイントで数える（`main/docs/diagnostics.md`「位置」）。
pub(crate) fn advance(from: &Position, text: &str) -> Position {
    let mut position = from.clone();
    for c in text.chars() {
        if c == '\n' {
            position.line += 1;
            position.col = 1;
        } else {
            position.col += 1;
        }
    }
    position
}

/// まだ作っていない範囲の、仮の値: 行も列も 0。
pub(crate) fn unset_range() -> Range {
    Range {
        start: Position { line: 0, col: 0 },
        end: Position { line: 0, col: 0 },
    }
}

/// 長さのない位置 `position` にある、文字を持たない字句。
pub(crate) fn empty_token(position: Position) -> Token {
    Token {
        text: String::new(),
        range: Range {
            start: position.clone(),
            end: position,
        },
    }
}

/// 字句 `token` の位置にある、文字を持たない字句: 並びの終わりを表す字句（`Cursor.end`）。
pub(crate) fn end_before(token: &Token) -> Token {
    Token {
        text: String::new(),
        range: token.range.clone(),
    }
}

/// 空白として読み飛ばす文字。ほかの、字句を作らない文字は、読めない字句になる。
const BLANKS: &[char] = &[' ', '\t', '\n', '\r'];

/// 葉 `tokens`: ファイルの中身を、字句に分ける。空白（[`BLANKS`]）と、`LineComment` と、`BlockComment` は、捨てる。
///
/// 戻り値は、字句の並びと、ファイルの終わり（中身の、最後の文字の後ろ）の位置。
pub(crate) fn tokens(content: &str) -> (Vec<Token>, Position) {
    let mut found = Vec::new();
    let mut position = Position { line: 1, col: 1 };
    let mut rest = content;
    while let Some(first) = rest.chars().next() {
        let (len, dropped) = if BLANKS.contains(&first) {
            (first.len_utf8(), true)
        } else if rest.starts_with("//") {
            (rest.find('\n').unwrap_or(rest.len()), true)
        } else if rest.starts_with("/*") && (!rest.starts_with("/**") || rest.starts_with("/**/")) {
            // 閉じない `BlockComment` は、読めない字句として残す
            match rest[2..].find("*/") {
                Some(at) => (at + 4, true),
                None => (rest.len(), false),
            }
        } else {
            (scan(rest).0, false)
        };
        let end = advance(&position, &rest[..len]);
        if !dropped {
            found.push(Token {
                text: rest[..len].to_string(),
                range: Range {
                    start: position,
                    end: end.clone(),
                },
            });
        }
        position = end;
        rest = &rest[len..];
    }
    (found, position)
}
