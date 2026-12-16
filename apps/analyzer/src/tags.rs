//! 説明のコメントの中の、タグの違反（`main/docs/grammar.md`「ドキュメンテーションコメント」）と、名前の段が解決する、
//! デコレータのタグの名前。

use hozo_common::generated::Range;

use crate::cursor::Cursor;
use crate::generated::Token;
use crate::grammar::Failure;
use crate::lexeme::{advance, is_ident_shape, lexeme, Lexeme};

/// タグの行一つ。
struct Tag<'a> {
    /// `@` から、空白の前まで（`@param`、`@note.mark`）
    word: &'a str,
    /// `word` の、説明のコメントの字句の中での、バイトの位置
    offset: usize,
    /// その行の、`word` の後ろ
    rest: &'a str,
}

/// 言語のタグ。
const LANGUAGE_TAGS: &[&str] = &["@param", "@throws", "@see"];

/// `word` が、デコレータのタグか: `@` と、`.` を一つ以上含む名前。
fn is_decorator_tag(word: &str) -> bool {
    let name = &word[1..];
    name.contains('.') && name.split('.').all(is_ident_shape)
}

/// 説明のコメントの字句の文字 `comment` の中の、タグの行。
///
/// 行は、先頭の空白と `*` と、その後ろの空白一つを落として読む。タグの行は、頭が、言語のタグか、デコレータのタグの行。
/// 違反は、タグの行だけで決まるので、続きの行は、読まない。
fn tags(comment: &str) -> Vec<Tag<'_>> {
    let inner = &comment[..comment.len() - 2];
    let mut found = Vec::new();
    let mut offset = 0;
    for (index, line) in inner.split('\n').enumerate() {
        let skipped = if index == 0 { 3 } else { 0 };
        let start = offset + skipped;
        offset += line.len() + 1;
        let line = &line[skipped..];
        let body = line.trim_start();
        let body = body.strip_prefix('*').unwrap_or(body);
        let body = body.strip_prefix(' ').unwrap_or(body);
        let word = body.split_whitespace().next().unwrap_or("");
        if body.starts_with('@') && (LANGUAGE_TAGS.contains(&word) || is_decorator_tag(word)) {
            found.push(Tag {
                word,
                offset: start + (line.len() - body.len()),
                rest: &body[word.len()..],
            });
        }
    }
    found
}

/// タグ一つの違反。違反がなければ `None`。戻り値は、その位置に来るはずだったもの。
///
/// `plain` は、デコレータを付けられない所の、説明のコメントか。
fn mistake(tag: &Tag<'_>, plain: bool) -> Option<&'static str> {
    let mut words = tag.rest.split_whitespace();
    let name = words.next();
    let named = name.is_some_and(|name| name.split('.').all(is_ident_shape));
    match tag.word {
        "@param" if !name.is_some_and(is_ident_shape) => Some("@param と、修飾しない引数の名前"),
        "@throws" if !named => Some("@throws と、例外の名前"),
        "@see" if !named || words.next().is_some() => Some("@see と、名前だけ"),
        "@param" | "@throws" | "@see" => None,
        _ if plain => {
            Some("デコレータのタグのない、説明のコメント（ここには、デコレータを付けられない）")
        }
        _ if name.is_none() => {
            Some("文章のあるデコレータのタグ（文章がなければ、宣言の前に @名前 と書く）")
        }
        _ => None,
    }
}

/// 字句 `token` が、説明のコメントなら、その中の、最初のタグの違反: 来るはずだったものと、来た字句。来た字句は、そのタグ
/// （`@` から、空白の前まで）。
pub(crate) fn violation(token: &Token, plain: bool) -> Option<(&'static str, Token)> {
    if lexeme(&token.text) != Lexeme::DocComment {
        return None;
    }
    let comment = token.text.as_str();
    tags(comment).iter().find_map(|tag| {
        let expected = mistake(tag, plain)?;
        let start = advance(&token.range.start, &comment[..tag.offset]);
        let end = advance(&start, tag.word);
        let found = Token {
            text: tag.word.to_string(),
            range: Range { start, end },
        };
        Some((expected, found))
    })
}

/// 説明のコメントの字句 `token` の中の、文章のあるデコレータのタグの名前（`@` の後ろ）。書いた順。名前ごとに、字句一つ。
pub(crate) fn decorator_names(token: &Token) -> Vec<Token> {
    let comment = token.text.as_str();
    tags(comment)
        .iter()
        .filter(|tag| is_decorator_tag(tag.word) && !tag.rest.trim().is_empty())
        .map(|tag| {
            let name = &tag.word[1..];
            let start = advance(&token.range.start, &comment[..tag.offset + 1]);
            let end = advance(&start, name);
            Token {
                text: name.to_string(),
                range: Range { start, end },
            }
        })
        .collect()
}

/// 修飾の中の、説明のコメントごとに、違反を一つまで。`plain` は、デコレータを付けられない所（union のメンバー）の修飾か。
pub(crate) fn violations(modifiers: &Cursor, plain: bool) -> Vec<Failure> {
    modifiers
        .rest()
        .iter()
        .filter_map(|token| violation(token, plain))
        .map(|(expected, found)| Failure::Order {
            expected: expected.to_string(),
            found,
        })
        .collect()
}
