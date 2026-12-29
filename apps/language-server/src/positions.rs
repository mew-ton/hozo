//! hozoc の位置（行と列が 1 から。列はコードポイントで数える）と、LSP の位置（0 から）の写し合い。

use hozo_common::generated::Position as At;

use crate::types::{Position, PositionEncoding};

/// LSP の位置: `line` は、行から 1 を引く。`character` は、その行の、列より前のコードポイントを、`encoding` で数えた長さ。
/// 行は、`content` を `\n` で分けたもの（行の終わりの `\r` は、行に入れない）。中身か行がなければ、列から 1 を引く。列が、
/// 行の長さより後ろなら、行の長さまでを数える。
pub(crate) fn counted(encoding: &PositionEncoding, content: Option<&str>, at: &At) -> Position {
    let before = usize::try_from(at.col - 1).unwrap_or(0);
    let row = usize::try_from(at.line - 1).ok();
    let line = content
        .zip(row)
        .and_then(|(text, row)| text.split('\n').nth(row));
    let character = match line {
        Some(line) => {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let width = |c: char| width(encoding, c);
            line.chars().take(before).map(width).sum()
        }
        None => before,
    };
    Position {
        line: at.line - 1,
        character: i64::try_from(character).unwrap_or(i64::MAX),
    }
}

/// [`counted`] の逆: `line` に 1 を足す。列は、その行の先頭から `encoding` で数えた長さが `character` を超えない、
/// いちばん長いコードポイントの並びの長さに、1 を足したもの。行がなければ、`character` に 1 を足したもの。
pub(crate) fn placed(encoding: &PositionEncoding, content: &str, position: &Position) -> At {
    let character = usize::try_from(position.character).unwrap_or(0);
    let row = usize::try_from(position.line).ok();
    let line = row.and_then(|row| content.split('\n').nth(row));
    let before = match line {
        Some(line) => {
            let mut length = 0;
            let fits = |c: &char| {
                length += width(encoding, *c);
                length <= character
            };
            line.chars().take_while(fits).count()
        }
        None => character,
    };
    At {
        line: position.line + 1,
        col: i64::try_from(before).unwrap_or(i64::MAX - 1) + 1,
    }
}

/// `Utf8` なら UTF-8 のバイト、`Utf16` なら UTF-16 の符号単位で数えた、`c` の長さ。
fn width(encoding: &PositionEncoding, c: char) -> usize {
    match encoding {
        PositionEncoding::Utf8 => c.len_utf8(),
        PositionEncoding::Utf16 => c.len_utf16(),
    }
}
