//! 字句列とその読み取り位置。
//!
//! 字句列は [`Listing`] に共有保持し、[`Cursor`] で範囲参照して複製を避ける。

use std::rc::Rc;

use crate::generated::Token;
use crate::lexeme::end_before;

#[derive(Debug)]
pub(crate) struct Listing {
    tokens: Vec<Token>,
    /// 各添字の終端字句（文字なし）。末尾は名前空間の閉じ `}` またはファイル終端。
    ends: Vec<Token>,
}

impl Listing {
    pub(crate) fn new(tokens: Vec<Token>, end: Token) -> Rc<Listing> {
        let mut ends: Vec<Token> = tokens.iter().map(end_before).collect();
        ends.push(end);
        Rc::new(Listing { tokens, ends })
    }
}

/// 字句列の半開区間 `[from, to)`。終端字句（[`Cursor::end`]）は不足時の位置を表す（ANALYZER_REQ1）。
#[derive(Debug, Clone)]
pub(crate) struct Cursor {
    code: Rc<Listing>,
    from: usize,
    to: usize,
}

impl Cursor {
    pub(crate) fn all(code: &Rc<Listing>) -> Cursor {
        Cursor {
            code: Rc::clone(code),
            from: 0,
            to: code.tokens.len(),
        }
    }

    pub(crate) fn rest(&self) -> &[Token] {
        &self.code.tokens[self.from..self.to]
    }

    pub(crate) fn end(&self) -> &Token {
        &self.code.ends[self.to]
    }

    pub(crate) fn part(&self, from: usize, to: usize) -> Cursor {
        debug_assert!(from <= to && self.from + to <= self.to);
        Cursor {
            code: Rc::clone(&self.code),
            from: self.from + from,
            to: self.from + to,
        }
    }

    pub(crate) fn skip(&self, from: usize) -> Cursor {
        self.part(from, self.to - self.from)
    }

    pub(crate) fn extended(&self, count: usize) -> Cursor {
        debug_assert!(self.to + count <= self.code.tokens.len());
        Cursor {
            code: Rc::clone(&self.code),
            from: self.from,
            to: self.to + count,
        }
    }
}

pub(crate) struct Step {
    pub(crate) token: Token,
    pub(crate) next: Cursor,
}
