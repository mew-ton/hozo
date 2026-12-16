//! 字句の並びと、その中を読む位置。
//!
//! 字句は、ファイルごとに一度だけ分け（[`crate::lexeme::tokens`]）、名前空間ごとの直下のコード（[`Listing`]）に置く。その後は、
//! どの葉も、[`Cursor`]（並びへの共有の参照と、添字の範囲）で読み、字句の並びを写さない。

use std::rc::Rc;

use crate::generated::Token;
use crate::lexeme::end_before;

/// 名前空間一つの直下の字句の並び。
#[derive(Debug)]
pub(crate) struct Listing {
    tokens: Vec<Token>,
    /// 添字ごとの、並びの終わりを表す字句（文字を持たない）: `ends[i]` は、`tokens[i]` の位置にある。`ends[tokens.len()]` は、
    /// 並びの後ろの位置（名前空間を閉じる `}` か、ファイルの終わり）にある
    ends: Vec<Token>,
}

impl Listing {
    /// 字句の並び `tokens` と、その後ろの位置にある、文字を持たない字句 `end`。
    pub(crate) fn new(tokens: Vec<Token>, end: Token) -> Rc<Listing> {
        let mut ends: Vec<Token> = tokens.iter().map(end_before).collect();
        ends.push(end);
        Rc::new(Listing { tokens, ends })
    }
}

/// 読んでいる位置: 並び `code` の、添字 `from` から `to` の前まで。
///
/// 並びの終わりを表す字句（[`Cursor::end`]）は、`to` の字句の位置にある、文字を持たない字句: 字句が足りない所の位置
/// （`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ1`）。
#[derive(Debug, Clone)]
pub(crate) struct Cursor {
    code: Rc<Listing>,
    from: usize,
    to: usize,
}

impl Cursor {
    /// 並び `code` の全部。
    pub(crate) fn all(code: &Rc<Listing>) -> Cursor {
        Cursor {
            code: Rc::clone(code),
            from: 0,
            to: code.tokens.len(),
        }
    }

    /// まだ読んでいない字句。
    pub(crate) fn rest(&self) -> &[Token] {
        &self.code.tokens[self.from..self.to]
    }

    /// 並びの終わりを表す字句。
    pub(crate) fn end(&self) -> &Token {
        &self.code.ends[self.to]
    }

    /// まだ読んでいない字句のうち、`from` から `to` の前まで（添字は、[`Cursor::rest`] の中の位置）。
    pub(crate) fn part(&self, from: usize, to: usize) -> Cursor {
        debug_assert!(from <= to && self.from + to <= self.to);
        Cursor {
            code: Rc::clone(&self.code),
            from: self.from + from,
            to: self.from + to,
        }
    }

    /// まだ読んでいない字句のうち、`from` から後ろ。
    pub(crate) fn skip(&self, from: usize) -> Cursor {
        self.part(from, self.to - self.from)
    }

    /// 並びの後ろに、続く字句を `count` 個、足した位置。
    pub(crate) fn extended(&self, count: usize) -> Cursor {
        debug_assert!(self.to + count <= self.code.tokens.len());
        Cursor {
            code: Rc::clone(&self.code),
            from: self.from,
            to: self.to + count,
        }
    }
}

/// 字句を一つ読んだ結果: 読んだ字句と、その後ろの位置。
pub(crate) struct Step {
    pub(crate) token: Token,
    pub(crate) next: Cursor,
}
