//! 誤りメッセージの整形と診断型の組み立て。

use crate::generated::{ParseError, Rule, Token};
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

/// 規則 `rule` の誤り一つ。
pub(crate) fn error(rule: Rule, file: &str, at: Token, message: String) -> ParseError {
    ParseError {
        code: rule.name().to_string(),
        file: file.to_string(),
        at,
        message,
    }
}

/// 順序の違反（SYN_REQ3）。
pub(crate) fn misplaced(file: &str, expected: &str, found: Token) -> ParseError {
    let message = order_message(expected, &found);
    error(Rule::SynReq3, file, found, message)
}

/// 構文の段の誤り: 順序の違反と読めない字句は SYN_REQ3、範囲を超えるリテラルは LIT_REQ1。
pub(crate) fn mistake(file: &str, failure: Failure) -> ParseError {
    match failure {
        Failure::Order { expected, found } => misplaced(file, &expected, found),
        Failure::Lexical(found) => {
            let message = format!("字句として読めない文字の並び: {}", shown(&found));
            error(Rule::SynReq3, file, found, message)
        }
        Failure::Range(found) => {
            let message = format!(
                "型の範囲を超えるリテラル: {}（整数は、64 ビット符号付きの範囲。duration は、ナノ秒で同じ範囲）",
                shown(&found)
            );
            error(Rule::LitReq1, file, found, message)
        }
    }
}

/// 名前の段の誤り一つ: 位置は、名前の字句。
pub(crate) fn named(
    rule: Rule,
    file: &str,
    name: &Token,
    say: impl FnOnce(&str) -> String,
) -> ParseError {
    error(rule, file, name.clone(), say(&shown(name)))
}
