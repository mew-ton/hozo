//! 誤りメッセージの整形と診断型の組み立て。

use crate::generated::{Misplaced, Named, OutOfRange, SyntaxError, Token, Unreadable};
use crate::grammar::Failure;

/// メッセージ表示用の字句文字列（先頭行の 40 文字まで）。
pub(crate) fn shown(token: &Token) -> String {
    let line = token.text.lines().next().unwrap_or("");
    let head: String = line.chars().take(40).collect();
    let cut = if head.len() < token.text.len() {
        "…"
    } else {
        ""
    };
    format!("`{head}{cut}`")
}

fn order_message(expected: &str, found: &Token) -> String {
    let came = if found.text.is_empty() {
        "字句の並びの終わり".to_string()
    } else {
        shown(found)
    };
    format!("字句の順序が、文法と違う。来るはずのもの: {expected}。来たもの: {came}")
}

pub(crate) fn misplaced(file: &str, expected: &str, found: Token) -> Misplaced {
    Misplaced {
        file: file.to_string(),
        message: order_message(expected, &found),
        found,
    }
}

pub(crate) fn mistake(file: &str, failure: Failure) -> SyntaxError {
    match failure {
        Failure::Order { expected, found } => SyntaxError::OrderError(misplaced(file, &expected, found)),
        Failure::Lexical(found) => SyntaxError::LexicalError(Unreadable {
            file: file.to_string(),
            message: format!("字句として読めない文字の並び: {}", shown(&found)),
            found,
        }),
        Failure::Range(found) => SyntaxError::RangeError(OutOfRange {
            file: file.to_string(),
            message: format!(
                "型の範囲を超えるリテラル: {}（整数は、64 ビット符号付きの範囲。duration は、ナノ秒で同じ範囲）",
                shown(&found)
            ),
            found,
        }),
    }
}

pub(crate) fn named(file: &str, name: &Token, say: impl FnOnce(&str) -> String) -> Named {
    Named {
        file: file.to_string(),
        message: say(&shown(name)),
        name: name.clone(),
    }
}
