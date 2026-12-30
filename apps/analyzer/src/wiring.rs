//! 配線本体の構文解析と誤り収集（ANALYZER_REQ4・ANALYZER_REQ13〜ANALYZER_REQ15）。
//!
//! 誤りは読み取り順（並び外れの要素→先端→内側ブロック→終端→ブロック末尾の要素不足）で記録し、
//! 先端の誤りか終端の誤りかは先端を読めたかで区別する。

mod closing;
mod stmt_head;
mod wiring_impl;

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    Arm, ArmBody, Assign, Atom, Block, Call, CatchArms, Collect, Disjoint, ElseArm, Expr, For,
    Handler, ListLit, Match, MatchArm, MatchArms, Primary, RecordField, RecordLit, Stmt, StmtForm,
    Throw, Try, ValDecl, ValName,
};
use crate::generated::{ParseError, Token};
use crate::grammar::{
    decorators, lexical, out_of_order, out_of_sequence, span, type_expr, Checked, Failure, Reader,
};
use crate::lexeme::{lexeme, Lexeme};
use crate::ranges::{first_token, Chunk};
use crate::valid::{ElementKind, Judge, SequenceKind, Unit};

use closing::*;
use stmt_head::*;

/// 配線ブロック内要素の頭の最初の誤り（内側ブロックは見ない）。
pub(crate) fn element_failure(chunk: &Chunk, of: ElementKind) -> Option<Failure> {
    let checked = match of {
        ElementKind::Statement => unit_head(chunk, stmt_head).and_then(|head| {
            let (closes, end) = statement_end(chunk, &head);
            unit_end(chunk, closes, end)
        }),
        ElementKind::Throw => {
            unit_head(chunk, throw).and_then(|_| unit_end(chunk, false, End::Required))
        }
        ElementKind::TryPart => {
            unit_head(chunk, try_head).and_then(|()| unit_end(chunk, true, End::Absent))
        }
        ElementKind::CatchPart => {
            unit_head(chunk, catch_head).and_then(|_| unit_end(chunk, true, End::Optional))
        }
        ElementKind::Arm => unit_head(chunk, arm_head)
            .and_then(|head| unit_end(chunk, head.body.is_none(), End::Required)),
        ElementKind::DisjointArm => match head_word(chunk) {
            "{" => unit_head(chunk, |r| r.expect("{"))
                .and_then(|()| unit_end(chunk, true, End::Optional)),
            "val" | "return" | "try" | "catch" | "throw" => unit_head(chunk, unarmed),
            _ => return element_failure(chunk, ElementKind::Statement),
        },
    };
    checked.err()
}

/// 配線ブロック内の並びの最初の誤り（1 ブロックにつき最初の 1 件のみ）。
pub(crate) fn sequence_failure(owner: &Chunk, of: SequenceKind) -> Option<Failure> {
    match of {
        SequenceKind::Statements { throwable } => {
            let mut elements = owner.body.iter().peekable();
            while let Some(element) = elements.next() {
                match head_word(element) {
                    "try" => {
                        if elements
                            .next_if(|next| head_word(next) == "catch")
                            .is_none()
                        {
                            // `catch` 不足の位置は `try` ブロックの閉じ `}` の直後。
                            let after = elements
                                .peek()
                                .map_or(closing(owner), |next| first_token(next));
                            return out_of_place("catch（try の後ろには、catch が要る）", after);
                        }
                    }
                    "catch" => {
                        return out_of_place(
                            "文（catch は、try のすぐ後ろに書く）",
                            first_token(element),
                        )
                    }
                    "throw" if !(throwable && elements.peek().is_none()) => {
                        let expected = if throwable {
                            "文（throw の文は、ブロックの最後にだけ書ける）"
                        } else {
                            "文（throw の文を書けるのは、アームのブロックと、catch のブロックの、最後だけ）"
                        };
                        return out_of_place(expected, first_token(element));
                    }
                    _ => {}
                }
            }
            None
        }
        SequenceKind::Arms => {
            let (mut cased, mut closed) = (false, false);
            for element in &owner.body {
                let is_else = head_word(element) == "else";
                if closed {
                    return out_of_place(
                        "アームの並びの終わり（else のアームは、最後に一つだけ）",
                        first_token(element),
                    );
                }
                if is_else && !cased {
                    return out_of_place(
                        "ケースの名前（else のアームは、ほかのアームを一つ以上書いた後ろに書く）",
                        first_token(element),
                    );
                }
                cased |= !is_else;
                closed |= is_else;
            }
            owner
                .body
                .is_empty()
                .then(|| out_of_sequence("アーム（アームは、一つ以上）", closing(owner)))
        }
        SequenceKind::Disjoint => (owner.body.len() < 2)
            .then(|| out_of_sequence("アーム（disjoint のアームは、二つ以上）", closing(owner))),
    }
}

pub(crate) fn wiring_body(owner: &Chunk, judge: &mut dyn Judge) -> Option<Block> {
    if !opens(owner) {
        return None;
    }
    Some(Wiring { judge }.block(owner, false))
}
