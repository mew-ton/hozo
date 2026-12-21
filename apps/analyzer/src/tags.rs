//! 説明コメントの行の切り分け、タグ検証、デコレータタグ名の抽出。

use hozo_common::generated::Range;

use crate::generated::Token;
use crate::lexeme::{advance, is_ident_shape, lexeme, Lexeme};

pub(crate) struct Tag<'a> {
    pub(crate) word: &'a str,
    /// 説明コメント字句内でのバイト位置。
    offset: usize,
    pub(crate) rest: &'a str,
}

/// コメントの字句 `comment` の中の、バイト位置 `at` から始まる語 `text` の字句。
fn word(comment: &Token, at: usize, text: &str) -> Token {
    let start = advance(&comment.range.start, &comment.text[..at]);
    let end = advance(&start, text);
    Token {
        text: text.to_string(),
        range: Range { start, end },
    }
}

impl Tag<'_> {
    /// デコレータのタグの、`@` の後ろの名前。
    pub(crate) fn decorator(&self, comment: &Token) -> Token {
        word(comment, self.offset + 1, &self.word[1..])
    }

    /// タグの後ろの、最初の語。
    pub(crate) fn name(&self, comment: &Token) -> Option<Token> {
        let name = self.rest.split_whitespace().next()?;
        let gap = self.rest.len() - self.rest.trim_start().len();
        Some(word(comment, self.offset + self.word.len() + gap, name))
    }
}

pub(crate) enum Line<'a> {
    Tag(Tag<'a>),
    /// 頭の空白・`*`・空白 1 つと、終わりの空白を除いた行。
    Text(&'a str),
}

const LANGUAGE_TAGS: &[&str] = &["@param", "@throws", "@see"];

/// `@` と `.` を 1 つ以上含むデコレータタグか。
pub(crate) fn is_decorator_tag(word: &str) -> bool {
    let name = &word[1..];
    name.contains('.') && name.split('.').all(is_ident_shape)
}

/// 説明コメントの行（始まりの印の後ろから、終わりの印の前まで）。
pub(crate) fn lines(comment: &str) -> Vec<Line<'_>> {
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
            found.push(Line::Tag(Tag {
                word,
                offset: start + (line.len() - body.len()),
                rest: &body[word.len()..],
            }));
        } else {
            found.push(Line::Text(body.trim_end()));
        }
    }
    found
}

/// タグの行（違反はタグ行のみで決まるため継続行は読まない）。
fn tags(comment: &str) -> Vec<Tag<'_>> {
    lines(comment)
        .into_iter()
        .filter_map(|line| match line {
            Line::Tag(tag) => Some(tag),
            Line::Text(_) => None,
        })
        .collect()
}

/// タグの違反（期待したもの）。`plain` はデコレータ不可の箇所か。
pub(crate) fn mistake(tag: &Tag<'_>, plain: bool) -> Option<&'static str> {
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

/// 説明コメント内の最初のタグ違反（期待したものと該当タグ字句）。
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

/// 先頭から続く、タグでない行。
pub(crate) fn texts<'a>(lines: &[Line<'a>]) -> Vec<&'a str> {
    lines
        .iter()
        .map_while(|line| match line {
            Line::Text(text) => Some(*text),
            Line::Tag(_) => None,
        })
        .collect()
}

/// 説明コメント内の文章付きデコレータタグ名（`@` 以降、書いた順）。
pub(crate) fn decorator_names(token: &Token) -> Vec<Token> {
    let tags = decorator_tags(token).into_iter();
    tags.map(|(name, _)| name).collect()
}

/// 説明コメント内の文章付きデコレータタグの、名前（`@` 以降）と文章（続きの行を含む）。書いた順。
pub(crate) fn decorator_tags(token: &Token) -> Vec<(Token, String)> {
    let comment = token.text.as_str();
    let lines = lines(comment);
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Line::Tag(tag) = line else { continue };
        if !is_decorator_tag(tag.word) || tag.rest.trim().is_empty() {
            continue;
        }
        let mut text = vec![tag.rest];
        text.extend(texts(&lines[at + 1..]));
        found.push((tag.decorator(token), text.join("\n").trim().to_string()));
    }
    found
}
