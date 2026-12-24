//! 配線本体の構文解析と誤り収集（ANALYZER_REQ4・ANALYZER_REQ13〜ANALYZER_REQ15）。
//!
//! 誤りは読み取り順（並び外れの要素→先端→内側ブロック→終端→ブロック末尾の要素不足）で記録し、
//! 先端の誤りか終端の誤りかは先端を読めたかで区別する。

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    Arm, ArmBody, Assign, Atom, Block, Call, CatchArms, Collect, Disjoint, ElseArm, Expr, For,
    Handler, ListLit, Match, MatchArm, MatchArms, Primary, RecordField, RecordLit, Stmt, StmtForm,
    Throw, Try, ValDecl, ValName,
};
use crate::generated::{ParseError, Token};
use crate::grammar::{
    decorator, lexical, out_of_order, out_of_sequence, span, type_expr, Checked, Failure, Reader,
};
use crate::lexeme::{lexeme, Lexeme};
use crate::ranges::{first_token, Chunk};
use crate::valid::{ElementKind, Judge, SequenceKind, Unit};

fn closing(chunk: &Chunk) -> &Token {
    chunk.tail.rest().first().unwrap_or(chunk.tail.end())
}

fn last_token(chunk: &Chunk) -> &Token {
    chunk
        .tail
        .rest()
        .last()
        .or(chunk.head.rest().last())
        .unwrap_or(chunk.tail.end())
}

fn braces(chunk: &Chunk) -> Range {
    span(
        chunk.head.rest().last().unwrap_or(chunk.head.end()),
        closing(chunk),
    )
}

fn head_word(chunk: &Chunk) -> &str {
    chunk.head.rest().first().map_or("", |token| &token.text)
}

fn opens(chunk: &Chunk) -> bool {
    chunk
        .head
        .rest()
        .last()
        .is_some_and(|token| token.text == "{")
}

fn is_name(r: &Reader<'_>) -> bool {
    matches!(r.kind(), Lexeme::Ident | Lexeme::Name)
}

fn is_call(r: &Reader<'_>) -> bool {
    r.is("@") || (is_name(r) && r.ahead(1).text == "(")
}

/// `:` が続けば名前と値（予約語名可）、それ以外は値省略形。
fn record_field(r: &mut Reader<'_>) -> Checked<RecordField> {
    if r.ahead(1).text == ":" {
        let name = r
            .expect_kind(&[Lexeme::Ident, Lexeme::Word], "フィールドの名前")?
            .clone();
        r.expect(":")?;
        let value = Some(atom(r)?);
        Ok(RecordField { name, value })
    } else {
        let name = r.ident()?.clone();
        Ok(RecordField { name, value: None })
    }
}

/// 囲み内の `,` 区切り要素（末尾 `,` 可）。
fn delimited<'a, T>(
    r: &mut Reader<'a>,
    close: &str,
    mut element: impl FnMut(&mut Reader<'a>) -> Checked<T>,
) -> Checked<(Vec<T>, Range)> {
    let open = r.bump()?;
    let mut elements = Vec::new();
    while !r.is(close) {
        elements.push(element(r)?);
        if !r.eat(",")? {
            break;
        }
    }
    let last = r.peek();
    r.expect(close)?;
    Ok((elements, span(open, last)))
}

fn primary(r: &mut Reader<'_>) -> Checked<Primary> {
    let text = r.peek().text.as_str();
    match r.kind() {
        Lexeme::Ident | Lexeme::Name => Ok(Primary::Path(r.bump()?.clone())),
        Lexeme::Str | Lexeme::Int | Lexeme::Float | Lexeme::Duration => {
            Ok(Primary::Literal(r.bump()?.clone()))
        }
        Lexeme::Word if text == "true" || text == "false" => {
            Ok(Primary::Literal(r.bump()?.clone()))
        }
        Lexeme::Word if text == "none" => Ok(Primary::None(r.bump()?.clone())),
        Lexeme::Symbol if text == "{" => {
            let (fields, range) = delimited(r, "}", record_field)?;
            Ok(Primary::Record(RecordLit { fields, range }))
        }
        Lexeme::Symbol if text == "[" => {
            let (items, range) = delimited(r, "]", atom)?;
            Ok(Primary::List(ListLit { items, range }))
        }
        _ => Err(r.fail("値（名前、リテラル、none、レコードリテラル、並びのリテラル）")),
    }
}

fn atom(r: &mut Reader<'_>) -> Checked<Atom> {
    let mut terms = vec![primary(r)?];
    while r.eat("??")? {
        terms.push(primary(r)?);
    }
    Ok(Atom { terms })
}

fn atoms(r: &mut Reader<'_>) -> Checked<Vec<Atom>> {
    let mut found = vec![atom(r)?];
    while r.eat(",")? {
        found.push(atom(r)?);
    }
    Ok(found)
}

fn call(r: &mut Reader<'_>) -> Checked<Call> {
    let mut decorators = Vec::new();
    while r.is("@") {
        decorators.push(decorator(r)?);
    }
    let name = r.qualified()?;
    r.expect("(")?;
    let args = if r.is(")") { Vec::new() } else { atoms(r)? };
    let close = r.peek();
    r.expect(")")?;
    let range = match decorators.first() {
        Some(first) => Range {
            start: first.range.start.clone(),
            end: close.range.end.clone(),
        },
        None => span(name, close),
    };
    Ok(Call {
        decorators,
        name: name.clone(),
        args,
        range,
    })
}

fn throw(r: &mut Reader<'_>) -> Checked<Throw> {
    let first = r.peek();
    r.expect("throw")?;
    let exception = r.qualified()?;
    let (mut args, mut last) = (Vec::new(), exception);
    if r.eat("(")? {
        args = atoms(r)?;
        last = r.peek();
        r.expect(")")?;
    }
    Ok(Throw {
        exception: exception.clone(),
        args,
        range: span(first, last),
    })
}

fn call_or_atom(r: &mut Reader<'_>) -> Checked<Expr> {
    if is_call(r) {
        Ok(Expr::Call(call(r)?))
    } else {
        Ok(Expr::Atom(atom(r)?))
    }
}

struct MatchHead {
    first: Token,
    subject: Option<Atom>,
    classifier: Token,
}

fn match_head(r: &mut Reader<'_>) -> Checked<MatchHead> {
    let first = r.bump()?.clone();
    if !r.eat("(")? {
        return Err(r.fail("(（match の頭は、全体を、丸括弧で囲む: match (x by C) { … }）"));
    }
    let subject = if r.is("by") { None } else { Some(atom(r)?) };
    r.expect("by")?;
    let classifier = r.qualified()?.clone();
    r.expect(")")?;
    r.expect("{")?;
    Ok(MatchHead {
        first,
        subject,
        classifier,
    })
}

enum Slot {
    Val(ValName),
    Assign(Token),
    Collect(Token),
    Return,
}

impl Slot {
    fn form(self, value: Expr) -> StmtForm {
        match self {
            Slot::Val(name) => StmtForm::Val(ValDecl {
                names: vec![name],
                value: Some(value),
            }),
            Slot::Assign(name) => StmtForm::Assign(Assign { name, value }),
            Slot::Collect(name) => StmtForm::Collect(Collect { name, value }),
            Slot::Return => StmtForm::Return(value),
        }
    }
}

enum StmtHead {
    Done(Box<StmtForm>),
    Match(Option<Slot>, MatchHead),
    Disjoint,
    For {
        disjoint: Option<Token>,
        variable: Token,
        source: Atom,
    },
}

/// 値位置の式（`match` はアーム並びを範囲本体に持つ）。
fn valued(slot: Slot, r: &mut Reader<'_>) -> Checked<StmtHead> {
    if r.is("match") {
        Ok(StmtHead::Match(Some(slot), match_head(r)?))
    } else {
        Ok(StmtHead::Done(Box::new(slot.form(call_or_atom(r)?))))
    }
}

fn val_name(r: &mut Reader<'_>) -> Checked<ValName> {
    let name = r.ident()?.clone();
    let type_ = if r.eat(":")? {
        Some(type_expr(r)?)
    } else {
        None
    };
    Ok(ValName { name, type_ })
}

/// 最初の `ValName` の後ろが `=` なら初期化付き、それ以外は空宣言の並び。
fn val_head(r: &mut Reader<'_>) -> Checked<StmtHead> {
    r.bump()?;
    let first = val_name(r)?;
    if r.eat("=")? {
        return valued(Slot::Val(first), r);
    }
    let mut names = vec![first];
    while r.eat(",")? {
        names.push(val_name(r)?);
    }
    if r.is("=") {
        return Err(r.fail("文の終わり（値と一緒の宣言は、一つの文に、名前一つ）"));
    }
    Ok(StmtHead::Done(Box::new(StmtForm::Val(ValDecl {
        names,
        value: None,
    }))))
}

fn for_head(r: &mut Reader<'_>, disjoint: Option<Token>) -> Checked<StmtHead> {
    r.expect("for")?;
    r.expect("(")?;
    r.expect("val")?;
    let variable = r.ident()?.clone();
    r.expect("of")?;
    let source = atom(r)?;
    r.expect(")")?;
    r.expect("{")?;
    Ok(StmtHead::For {
        disjoint,
        variable,
        source,
    })
}

/// 先頭字句で文種別を決める（ANALYZER_REQ14。`try`・`catch`・`throw` はブロック側で読み分ける）。
fn stmt_head(r: &mut Reader<'_>) -> Checked<StmtHead> {
    let next = r.ahead(1).text.as_str();
    match r.peek().text.as_str() {
        "val" => val_head(r),
        "return" => {
            r.bump()?;
            valued(Slot::Return, r)
        }
        "match" => Ok(StmtHead::Match(None, match_head(r)?)),
        "for" => for_head(r, None),
        "disjoint" if next == "for" => {
            let disjoint = r.bump()?.clone();
            for_head(r, Some(disjoint))
        }
        "disjoint" => {
            r.bump()?;
            r.expect("{")?;
            Ok(StmtHead::Disjoint)
        }
        "const" if lexeme(next) == Lexeme::Ident => {
            Err(r.fail("文（const 名前 = 式 は、val 名前 = 式 と書く）"))
        }
        _ if r.kind() == Lexeme::Ident && next == "=" => {
            let name = r.bump()?.clone();
            r.bump()?;
            valued(Slot::Assign(name), r)
        }
        _ if r.kind() == Lexeme::Ident && next == "collect" => {
            let name = r.bump()?.clone();
            r.bump()?;
            valued(Slot::Collect(name), r)
        }
        _ if is_name(r) => Ok(StmtHead::Done(Box::new(StmtForm::Call(call(r)?)))),
        _ => Err(r.fail("文")),
    }
}

fn catch_head(r: &mut Reader<'_>) -> Checked<(Token, Option<Token>)> {
    r.expect("catch")?;
    r.expect("(")?;
    let caught = r.ident()?.clone();
    let classifier = if r.eat("by")? {
        Some(r.qualified()?.clone())
    } else {
        None
    };
    r.expect(")")?;
    r.expect("{")?;
    Ok((caught, classifier))
}

struct ArmHead {
    cases: Option<Vec<Token>>,
    body: Option<ArmBody>,
}

/// `=>` 直後の `{` が先端末尾なら `ArmBlock`（レコードリテラルの `{}` は先端内に完結する）。
fn arm_head(r: &mut Reader<'_>) -> Checked<ArmHead> {
    let cases = if r.eat("else")? {
        None
    } else {
        if r.is("default") {
            return Err(r.fail(
                "ケースの名前（default のアームは、ない: 受けるケースを名前で並べるか、最後のアームを else => … と書く）",
            ));
        }
        let mut cases = vec![r.ident()?.clone()];
        while r.eat(",")? {
            cases.push(r.ident()?.clone());
        }
        if r.is("|") {
            return Err(r.fail("=>（ケースの区切りは、`,`: A, B => …）"));
        }
        Some(cases)
    };
    r.expect("=>")?;
    let body = if r.is("{") && r.ahead(1).text.is_empty() {
        r.bump()?;
        None
    } else if r.is("throw") {
        Some(ArmBody::Throw(throw(r)?))
    } else if matches!(r.peek().text.as_str(), "match" | "for" | "disjoint" | "try") {
        return Err(
            r.fail("アームの本体（match、for、disjoint、try は、ブロックで囲む: A => { … };）")
        );
    } else {
        Some(if is_call(r) {
            ArmBody::Call(call(r)?)
        } else {
            ArmBody::Atom(atom(r)?)
        })
    };
    Ok(ArmHead { cases, body })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Required,
    Optional,
    Absent,
}

/// 要素の修飾（あれば違反）と先端を読む。
fn unit_head<'a, T>(
    chunk: &'a Chunk,
    parse: impl FnOnce(&mut Reader<'a>) -> Checked<T>,
) -> Checked<T> {
    match chunk.modifiers.rest().first() {
        Some(modifier) => Err(out_of_order(
            "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
            modifier,
        )),
        None => {
            let mut r = Reader::new(&chunk.head);
            let found = parse(&mut r)?;
            r.done()?;
            Ok(found)
        }
    }
}

fn unit_end(chunk: &Chunk, closes: bool, end: End) -> Checked {
    let mut r = Reader::new(&chunk.tail);
    if closes {
        r.expect("}")?;
    }
    match end {
        End::Required => r.expect(";")?,
        End::Optional => {
            r.eat(";")?;
        }
        End::Absent if r.is(";") => {
            return Err(r.fail("catch（try のブロックの `}` と catch の間に、`;` は、書けない）"));
        }
        End::Absent => {}
    }
    r.done()
}

/// 文の終端（`;` を省けるのは直前が `}` の場合のみ）。
fn statement_end(chunk: &Chunk, head: &StmtHead) -> (bool, End) {
    let closes = !matches!(head, StmtHead::Done(_));
    let braced = closes
        || chunk
            .head
            .rest()
            .last()
            .is_some_and(|token| token.text == "}");
    (closes, if braced { End::Optional } else { End::Required })
}

fn try_head(r: &mut Reader<'_>) -> Checked {
    r.expect("try")?;
    r.expect("{")
}

fn unarmed(r: &mut Reader<'_>) -> Checked {
    Err(r.fail("アームに書ける文（val、return、try、throw は、ブロックのアームの中に書く）"))
}

fn statement_head(chunk: &Chunk) -> Checked<StmtHead> {
    if chunk.modifiers.rest().is_empty() {
        return unit_head(chunk, stmt_head);
    }
    let first = &chunk.modifiers.rest()[0];
    if first.text != "@" {
        return Err(out_of_order(
            "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
            first,
        ));
    }
    let mut mr = Reader::new(&chunk.modifiers);
    let mut decorators = Vec::new();
    while mr.is("@") {
        decorators.push(decorator(&mut mr)?);
    }
    if !mr.is("") {
        return Err(out_of_order(
            "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
            mr.peek(),
        ));
    }
    let mut r = Reader::new(&chunk.head);
    let head = stmt_head(&mut r)?;
    r.done()?;
    match head {
        StmtHead::Done(form) => match *form {
            StmtForm::Call(mut called) => {
                decorators.extend(called.decorators);
                called.range = Range {
                    start: decorators[0].range.start.clone(),
                    end: called.range.end.clone(),
                };
                called.decorators = decorators;
                Ok(StmtHead::Done(Box::new(StmtForm::Call(called))))
            }
            _ => Err(out_of_order(
                "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
                first,
            )),
        },
        _ => Err(out_of_order(
            "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
            first,
        )),
    }
}

/// 配線ブロック内要素の頭の最初の誤り（内側ブロックは見ない）。
pub(crate) fn element_failure(chunk: &Chunk, of: ElementKind) -> Option<Failure> {
    let checked = match of {
        ElementKind::Statement => statement_head(chunk).and_then(|head| {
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

/// 並び外れの違反（字句自体に誤りがある場合は要素の頭の誤りに譲る）。
fn out_of_place(expected: &str, found: &Token) -> Option<Failure> {
    lexical(found)
        .ok()
        .map(|()| out_of_sequence(expected, found))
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

enum Inner {
    Statements,
    Closing,
    Arms,
    Disjoint,
}

fn inner_of(chunk: &Chunk) -> Inner {
    let head = chunk.head.rest();
    let has = |text: &str| head.iter().any(|token| token.text == text);
    let second = head.get(1).map_or("", |token| token.text.as_str());
    match head_word(chunk) {
        "catch" if has("by") => Inner::Arms,
        "catch" => Inner::Closing,
        _ if has("match") => Inner::Arms,
        "disjoint" if second == "{" => Inner::Disjoint,
        _ if has("=>") => Inner::Closing,
        _ => Inner::Statements,
    }
}

enum ArmRead {
    Case(MatchArm),
    Else(ElseArm),
}

struct Wiring<'j> {
    judge: &'j mut dyn Judge,
}

impl Wiring<'_> {
    /// 要素の判定を求めて先端を読む。先端失敗時は本体を読み捨て、終端誤りは本体後に記録する。
    fn headed<'a, T>(
        &mut self,
        chunk: &'a Chunk,
        of: ElementKind,
        parse: impl FnOnce(&mut Reader<'a>) -> Checked<T>,
    ) -> Option<(T, Option<ParseError>)> {
        let verdict = self.judge.judge(Unit::Element(chunk.clone(), of));
        match unit_head(chunk, parse) {
            Ok(head) => Some((head, verdict)),
            Err(_) => {
                if let Some(mistake) = verdict {
                    self.judge.record(mistake);
                }
                self.discard(chunk);
                None
            }
        }
    }

    fn ended(&mut self, tail: Option<ParseError>) -> Option<()> {
        match tail {
            Some(mistake) => {
                self.judge.record(mistake);
                None
            }
            None => Some(()),
        }
    }

    /// ブロックの並び判定。誤りは並び外れの要素または末尾の要素不足の位置で記録する。
    fn sequence(&mut self, owner: &Chunk, of: SequenceKind) -> Option<ParseError> {
        self.judge.judge(Unit::Sequence(owner.clone(), of))
    }

    fn misplaced(&mut self, reported: &mut bool, pending: &mut Option<ParseError>) {
        if !*reported {
            *reported = true;
            self.flush(pending);
        }
    }

    fn short(&mut self, pending: &mut Option<ParseError>) {
        self.flush(pending);
    }

    fn flush(&mut self, pending: &mut Option<ParseError>) {
        if let Some(mistake) = pending.take() {
            self.judge.record(mistake);
        }
    }

    fn discard(&mut self, chunk: &Chunk) {
        if !opens(chunk) {
            return;
        }
        match inner_of(chunk) {
            Inner::Statements => drop(self.block(chunk, false)),
            Inner::Closing => drop(self.block(chunk, true)),
            Inner::Arms => drop(self.arms(chunk)),
            Inner::Disjoint => drop(self.disjoint(chunk)),
        }
    }

    /// 文の並び（`throwable` は末尾の `throw` 文を許すブロック）。
    fn block(&mut self, owner: &Chunk, throwable: bool) -> Block {
        let mut block = Block {
            statements: Vec::new(),
            closing: None,
            unread: Vec::new(),
            range: braces(owner),
        };
        let mut pending = self.sequence(owner, SequenceKind::Statements { throwable });
        let mut reported = false;
        let mut elements = owner.body.iter().peekable();
        while let Some(element) = elements.next() {
            let read = match head_word(element) {
                "try" => match elements.next_if(|next| head_word(next) == "catch") {
                    Some(catch) => self.try_statement(element, catch),
                    None => {
                        self.try_part(element);
                        self.misplaced(&mut reported, &mut pending);
                        None
                    }
                },
                "catch" => {
                    self.misplaced(&mut reported, &mut pending);
                    self.catch_part(element);
                    None
                }
                "throw" => {
                    let last = throwable && elements.peek().is_none();
                    if !last {
                        self.misplaced(&mut reported, &mut pending);
                    }
                    let thrown = self.throw_statement(element);
                    if last && thrown.is_some() {
                        block.closing = thrown;
                        continue;
                    }
                    None
                }
                _ => self.statement(element, ElementKind::Statement),
            };
            match read {
                Some(statement) => block.statements.push(statement),
                None => block.unread.push(first_token(element).clone()),
            }
        }
        self.flush(&mut pending);
        block
    }

    fn throw_statement(&mut self, chunk: &Chunk) -> Option<Throw> {
        let (thrown, tail) = self.headed(chunk, ElementKind::Throw, throw)?;
        self.ended(tail)?;
        Some(thrown)
    }

    /// 単文（`try`・`catch`・`throw` 以外。`disjoint` アームでは `of` に `DisjointArm` を渡す）。
    fn statement(&mut self, chunk: &Chunk, of: ElementKind) -> Option<Stmt> {
        let verdict = self.judge.judge(Unit::Element(chunk.clone(), of));
        let (head, tail) = match statement_head(chunk) {
            Ok(head) => (head, verdict),
            Err(_) => {
                if let Some(mistake) = verdict {
                    self.judge.record(mistake);
                }
                self.discard(chunk);
                return None;
            }
        };
        let form = match head {
            StmtHead::Done(form) => Some(*form),
            StmtHead::Match(slot, head) => {
                let (body, enough) = self.arms(chunk);
                let found = Match {
                    subject: head.subject,
                    classifier: head.classifier,
                    body,
                    range: span(&head.first, closing(chunk)),
                };
                let form = match slot {
                    Some(slot) => slot.form(Expr::Match(found)),
                    None => StmtForm::Match(found),
                };
                enough.then_some(form)
            }
            StmtHead::Disjoint => {
                let (found, enough) = self.disjoint(chunk);
                enough.then_some(StmtForm::Disjoint(found))
            }
            StmtHead::For {
                disjoint,
                variable,
                source,
            } => {
                let body = self.block(chunk, false);
                Some(StmtForm::For(For {
                    disjoint,
                    variable,
                    source,
                    body,
                }))
            }
        };
        let ended = self.ended(tail);
        let form = form?;
        ended?;
        Some(Stmt {
            form,
            range: span(first_token(chunk), last_token(chunk)),
        })
    }

    fn try_statement(&mut self, tried: &Chunk, catch: &Chunk) -> Option<Stmt> {
        let body = self.try_part(tried);
        let handler = self.catch_part(catch);
        let body = body?;
        let (caught, handler) = handler?;
        let found = Try {
            body,
            caught,
            handler,
            catching: span(first_token(catch), closing(catch)),
        };
        Some(Stmt {
            form: StmtForm::Try(found),
            range: span(first_token(tried), last_token(catch)),
        })
    }

    /// `try` 部（`}` の後ろに `;` は不可）。
    fn try_part(&mut self, chunk: &Chunk) -> Option<Block> {
        let ((), tail) = self.headed(chunk, ElementKind::TryPart, try_head)?;
        let body = self.block(chunk, false);
        self.ended(tail)?;
        Some(body)
    }

    fn catch_part(&mut self, chunk: &Chunk) -> Option<(Token, Handler)> {
        let ((caught, classifier), tail) =
            self.headed(chunk, ElementKind::CatchPart, catch_head)?;
        let handler = match classifier {
            Some(classifier) => {
                let (body, enough) = self.arms(chunk);
                enough.then_some(Handler::Arms(CatchArms { classifier, body }))
            }
            None => Some(Handler::Block(self.block(chunk, true))),
        };
        let ended = self.ended(tail);
        let handler = handler?;
        ended?;
        Some((caught, handler))
    }

    /// アーム並びと 1 つ以上あるかの組（頭に誤りのある `else` も並びの 1 要素に数える）。
    fn arms(&mut self, owner: &Chunk) -> (MatchArms, bool) {
        let mut arms = MatchArms {
            arms: Vec::new(),
            rest: None,
            unread: Vec::new(),
        };
        let mut pending = self.sequence(owner, SequenceKind::Arms);
        let mut reported = false;
        let (mut cased, mut closed) = (false, false);
        for element in &owner.body {
            let is_else = head_word(element) == "else";
            let placed = !closed && (cased || !is_else);
            if !placed {
                self.misplaced(&mut reported, &mut pending);
            }
            cased |= !is_else;
            closed |= is_else;
            match self.arm(element) {
                Some(ArmRead::Case(arm)) if placed => arms.arms.push(arm),
                Some(ArmRead::Else(arm)) if placed => arms.rest = Some(arm),
                _ => arms.unread.push(first_token(element).clone()),
            }
        }
        let enough = !owner.body.is_empty();
        if !enough {
            self.short(&mut pending);
        }
        self.flush(&mut pending);
        (arms, enough)
    }

    /// アーム一つ（末尾の `;` は省略不可）。
    fn arm(&mut self, chunk: &Chunk) -> Option<ArmRead> {
        let (head, tail) = self.headed(chunk, ElementKind::Arm, arm_head)?;
        let body = match head.body {
            Some(body) => body,
            None => ArmBody::Block(self.block(chunk, true)),
        };
        self.ended(tail)?;
        let range = span(first_token(chunk), last_token(chunk));
        Some(match head.cases {
            Some(cases) => ArmRead::Case(MatchArm { cases, body, range }),
            None => ArmRead::Else(ElseArm { body, range }),
        })
    }

    fn disjoint(&mut self, owner: &Chunk) -> (Disjoint, bool) {
        let mut found = Disjoint {
            arms: Vec::new(),
            unread: Vec::new(),
        };
        let mut pending = self.sequence(owner, SequenceKind::Disjoint);
        for element in &owner.body {
            match self.disjoint_arm(element) {
                Some(arm) => found.arms.push(arm),
                None => found.unread.push(first_token(element).clone()),
            }
        }
        let enough = owner.body.len() >= 2;
        if !enough {
            self.short(&mut pending);
        }
        self.flush(&mut pending);
        (found, enough)
    }

    fn disjoint_arm(&mut self, chunk: &Chunk) -> Option<Arm> {
        match head_word(chunk) {
            "{" => {
                let ((), tail) = self.headed(chunk, ElementKind::DisjointArm, |r| r.expect("{"))?;
                let body = self.block(chunk, false);
                self.ended(tail)?;
                Some(Arm::Block(body))
            }
            "val" | "return" | "try" | "catch" | "throw" => {
                self.headed(chunk, ElementKind::DisjointArm, unarmed);
                None
            }
            _ => self
                .statement(chunk, ElementKind::DisjointArm)
                .map(Arm::Single),
        }
    }
}

pub(crate) fn wiring_body(owner: &Chunk, judge: &mut dyn Judge) -> Option<Block> {
    if !opens(owner) {
        return None;
    }
    Some(Wiring { judge }.block(owner, false))
}
