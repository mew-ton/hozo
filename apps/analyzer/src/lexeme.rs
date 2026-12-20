//! 字句分割と字句種別の判定。
//!
//! `Token` は文字と位置のみを持ち、種別は [`tokens`] と同じ [`scan`] で都度判定する。

use hozo_common::generated::{Position, Range};

use crate::generated::Token;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lexeme {
    /// 並びの終端を表す空字句（`Cursor::end`）。
    End,
    DocComment,
    Word,
    Ident,
    /// `.` 区切りの複数要素名（2 要素目以降は予約語可）。
    Name,
    Int,
    Float,
    Duration,
    Str,
    Symbol,
    /// 字句として読めない文字列。
    Unreadable,
}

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
    "calls",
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

/// 二文字以上の記号（最長一致のため長い順）。
const LONG_SYMBOLS: &[&str] = &["...", "**", "=>", "->", "??"];
const SYMBOLS: &[u8] = b"{}()[]<>:;,.=?|@*";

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

pub(crate) fn is_ident_shape(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.first().is_some_and(|b| is_ident_start(*b)) && bytes.iter().all(|b| is_ident_part(*b))
}

pub(crate) fn lexeme(text: &str) -> Lexeme {
    if text.is_empty() {
        return Lexeme::End;
    }
    match scan(text) {
        (len, kind) if len == text.len() => kind,
        _ => Lexeme::Unreadable,
    }
}

/// `duration` のリテラルの、ナノ秒の値（読めないか、範囲を超えれば、`None`）。
fn nanos(text: &str) -> Option<i64> {
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = &text[digits.len()..];
    let (_, nanos) = UNITS.iter().find(|(name, _)| *name == unit)?;
    let total = digits.parse::<i128>().ok()?.checked_mul(*nanos)?;
    i64::try_from(total).ok()
}

/// 範囲の中の `duration` のリテラルの、ナノ秒の値。
pub(crate) fn duration_nanos(text: &str) -> i64 {
    nanos(text).unwrap_or_default()
}

/// 型の範囲を超えるリテラルか（ANALYZER_REQ3: 整数と `duration` ナノ秒は i64 範囲）。
pub(crate) fn out_of_range(text: &str) -> bool {
    match lexeme(text) {
        Lexeme::Int => text.parse::<i64>().is_err(),
        Lexeme::Duration => nanos(text).is_none(),
        _ => false,
    }
}

pub(crate) fn elements(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split('.')
}

/// 名前 `token` の、要素 `from` から `to` の前まで。
pub(crate) fn piece(token: &Token, from: usize, to: usize) -> Token {
    let elements: Vec<&str> = token.text.split('.').collect();
    let width = |parts: &[&str]| -> i64 {
        parts
            .iter()
            .map(|each| each.chars().count() as i64 + 1)
            .sum()
    };
    let start = Position {
        line: token.range.start.line,
        col: token.range.start.col + width(&elements[..from]),
    };
    let end = Position {
        line: start.line,
        col: start.col + width(&elements[from..to]) - 1,
    };
    Token {
        text: elements[from..to].join("."),
        range: Range { start, end },
    }
}

/// `QualifiedName` として有効か（どの要素も予約語でない）。
pub(crate) fn is_qualified_name(text: &str) -> bool {
    match lexeme(text) {
        Lexeme::Ident => true,
        Lexeme::Name => elements(text).all(|element| !is_reserved(element)),
        _ => false,
    }
}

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
    // 非 ASCII 文字は続く限り一つの読めない字句にまとめる。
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

/// 名前または予約語（先頭が予約語でなければ `.` 以降の予約語要素も含めて一字句にする）。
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

/// 数値・`Duration` リテラル（単位でない英数字が続く場合は読めない字句）。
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

/// 文字列リテラル（未閉鎖や不正エスケープは読めない字句）。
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

/// `TextBlock` のインデント規則を満たすか。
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

/// `text` を進めた位置（列は Unicode コードポイント数）。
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

pub(crate) fn empty_token(position: Position) -> Token {
    Token {
        text: String::new(),
        range: Range {
            start: position.clone(),
            end: position,
        },
    }
}

pub(crate) fn end_before(token: &Token) -> Token {
    Token {
        text: String::new(),
        range: token.range.clone(),
    }
}

/// 空白として読み飛ばす文字（それ以外の非字句文字は読めない字句）。
const BLANKS: &[char] = &[' ', '\t', '\n', '\r'];

/// ソースを字句列に分割し（空白・通常コメントは破棄）、ファイル終端位置と返す。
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
            // 閉じない `BlockComment` は読めない字句として残す。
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
