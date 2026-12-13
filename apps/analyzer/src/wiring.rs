//! 葉 `wiringBody`: 配線の本体（`main/docs/grammar.md`「配線」の `Block`）を、入れ子の中のブロックまで、一度読み、木と、違反を、
//! 一緒に作る。設計は `spec/analyzer.hozo` の `Requirement.ANALYZER_REQ4`、`Requirement.ANALYZER_REQ13`、
//! `Requirement.ANALYZER_REQ14`、`Requirement.ANALYZER_REQ15` と、決定 ANALYZER_ADR8。分類 `Fault` の条件も、ここが持つ。
//!
//! - 要素（文とアーム）の区切りは、範囲（`Chunk.body`）のとおり。要素の頭（修飾、先端、終端）は、[`Reader`] で読み、最初の
//!   誤りを、その要素の違反にする（[`Wiring::unit`]、[`Wiring::end`]）。
//! - 要素の並びは、ブロックを読みながら確かめる（[`Wiring::block`]、[`Wiring::arms`]、[`Wiring::disjoint`]）。
//! - 違反は、読んだ順に足す: 並びを外した要素の違反、その要素の先端の違反、中のブロックの違反、終端の違反、要素の数が
//!   足りない違反（ブロックを閉じる `}`）の順。 `catch` のない `try` の違反は、`try` のブロックを読んだ後ろ。

use hozo_common::generated::Range;
use hozo_runtime::Error;

use crate::generated::{
    Arm, ArmBody, Assign, Atom, Block, Call, CatchArms, Chunk, Collect, Disjoint, ElseArm, Expr,
    Fault, For, Handler, ListLit, Match, MatchArm, MatchArms, OutOfOrder, OutOfRange, Primary,
    RecordField, RecordLit, Stmt, StmtForm, Throw, Token, Try, Unreadable, ValDecl, ValName,
    Violation, WiringRead,
};
use crate::grammar::{lexical, out_of_order, out_of_sequence, type_expr, Checked, Reader};
use crate::lexeme::{lexeme, out_of_range, Lexeme};
use crate::ranges::first_token;

// ---- 分類 Fault ----

/// 分類 `Fault` の条件: 来た字句で決まる。
pub(crate) fn fault(violation: &Violation) -> Fault {
    let found = &violation.found.text;
    if lexeme(found) == Lexeme::Unreadable {
        Fault::Lexical
    } else if out_of_range(found) {
        Fault::Range
    } else {
        Fault::Order
    }
}

// ---- 位置 ----

/// 字句 `first` の始まりから、字句 `last` の終わりまで。
fn span(first: &Token, last: &Token) -> Range {
    Range {
        start: first.range.start.clone(),
        end: last.range.end.clone(),
    }
}

/// 範囲の本体を閉じる `}`。閉じていなければ、終端の、並びの終わりを表す字句。
fn closing(chunk: &Chunk) -> &Token {
    chunk.tail.rest.first().unwrap_or(&chunk.tail.end)
}

/// 範囲の、最後の字句: 終端の最後。終端に字句がなければ、先端の最後。
fn last_token(chunk: &Chunk) -> &Token {
    chunk
        .tail
        .rest
        .last()
        .or(chunk.head.rest.last())
        .unwrap_or(&chunk.tail.end)
}

/// 範囲の本体の `range`: 先端の最後の `{` から、本体を閉じる `}` まで。
fn braces(chunk: &Chunk) -> Range {
    span(
        chunk.head.rest.last().unwrap_or(&chunk.head.end),
        closing(chunk),
    )
}

/// 先端の頭の語。先端に字句がなければ、空。
fn head_word(chunk: &Chunk) -> &str {
    chunk.head.rest.first().map_or("", |token| &token.text)
}

/// 先端が、本体を開く `{` で終わるか。
fn opens(chunk: &Chunk) -> bool {
    chunk
        .head
        .rest
        .last()
        .is_some_and(|token| token.text == "{")
}

// ---- 式（`Expr`、`Call`、`Atom`、`Primary`、`Throw`） ----

fn is_name(r: &Reader<'_>) -> bool {
    matches!(r.kind(), Lexeme::Ident | Lexeme::Name)
}

/// 名前の字句のすぐ後ろが `(` なら、`Call`。
fn is_call(r: &Reader<'_>) -> bool {
    is_name(r) && r.ahead(1).text == "("
}

/// `RecordField`: 名前のすぐ後ろが `:` なら、名前（予約語も書ける）と値。ほかは、値を省いた形。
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

/// `open` から `close` までの、`,` で区切った要素。最後の要素の後ろにも、`,` を書ける。戻り値は、要素と、囲みの位置。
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

/// `Primary`。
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

/// `Atom`: `??` で区切った `Primary` の並び。
fn atom(r: &mut Reader<'_>) -> Checked<Atom> {
    let mut terms = vec![primary(r)?];
    while r.eat("??")? {
        terms.push(primary(r)?);
    }
    Ok(Atom { terms })
}

/// `,` で区切った、一つ以上の `Atom`。
fn atoms(r: &mut Reader<'_>) -> Checked<Vec<Atom>> {
    let mut found = vec![atom(r)?];
    while r.eat(",")? {
        found.push(atom(r)?);
    }
    Ok(found)
}

/// `Call`。丸括弧は、空でもよい。
fn call(r: &mut Reader<'_>) -> Checked<Call> {
    let name = r.qualified()?;
    r.expect("(")?;
    let args = if r.is(")") { Vec::new() } else { atoms(r)? };
    let close = r.peek();
    r.expect(")")?;
    Ok(Call {
        name: name.clone(),
        args,
        range: span(name, close),
    })
}

/// `Throw`。丸括弧は、引数を一つ以上持つ。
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

/// `Call` か `Atom`。
fn call_or_atom(r: &mut Reader<'_>) -> Checked<Expr> {
    if is_call(r) {
        Ok(Expr::Call(call(r)?))
    } else {
        Ok(Expr::Atom(atom(r)?))
    }
}

// ---- 文とアームの先端 ----

/// `match` の頭: `match` から、アームの並びを開く `{` まで。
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

/// 値を持つ文の、値を受ける所。
enum Slot {
    Val(ValName),
    Assign(Token),
    Collect(Token),
    Return,
}

impl Slot {
    /// 値 `value` を受けた文の形。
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

/// 文の先端を読んだ結果。本体（`Chunk.body`）を持つ文は、本体を読んでから、文の形になる。
enum StmtHead {
    Done(Box<StmtForm>),
    /// `match` の文（値を受ける所がない）か、`match` を値に持つ文
    Match(Option<Slot>, MatchHead),
    Disjoint,
    For {
        disjoint: Option<Token>,
        variable: Token,
        source: Atom,
    },
}

/// 値の位置（`ValDecl`、`Assign`、`Collect`、`return`）の式。`match` は、アームの並びを、範囲の本体に持つ。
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

/// `ValDecl`: 最初の `ValName` の後ろが `=` なら、値と一緒の宣言。ほかは、名前の並び。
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

/// `For` の頭: `for` から、ブロックを開く `{` まで。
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

/// 文の先端。文の種類は、頭の字句で決まる（`Requirement.ANALYZER_REQ14`）。`try`、`catch`、`throw` は、ここに来ない:
/// 文の並びが読み分ける（[`Wiring::block`]）。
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

/// `catch` の頭: 受けた例外の名前と、`by` の後ろの分類の名前（書いていれば）。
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

/// アームの先端を読んだ結果。
struct ArmHead {
    /// 受けるケースの名前。`else` のアームでは、ない
    cases: Option<Vec<Token>>,
    /// アームの本体。`ArmBlock` は、範囲の本体を読んでから作るので、ない
    body: Option<ArmBody>,
}

/// `MatchArm` と `ElseArm` の先端。`=>` の後ろの `{` が、先端の最後の字句なら、`ArmBlock`（レコードリテラルの `{` は、対の `}`
/// までが、先端に入っている）。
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

// ---- 本体を読む ----

/// 終端の、`}` の後ろに来る、要素の終わりの `;`。
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// 要る
    Required,
    /// 省ける
    Optional,
    /// 書けない
    Absent,
}

/// 頭に誤りのある要素の、本体の種類。
enum Inner {
    Statements,
    Closing,
    Arms,
    Disjoint,
}

/// 頭に誤りのある要素の、本体の種類を、先端の字句から決める。
fn inner_of(chunk: &Chunk) -> Inner {
    let head = &chunk.head.rest;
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

/// 読んだアーム。
enum ArmRead {
    Case(MatchArm),
    Else(ElseArm),
}

/// 本体一つを読んでいる間の、違反の並び。
struct Wiring {
    violations: Vec<Violation>,
    /// 違反にならない誤り（葉 `step` の例外でも、順序の違反でもないもの）の、最初のもの
    failure: Option<Error>,
}

impl Wiring {
    /// 誤りを、違反にして、足す。
    fn violate(&mut self, error: Error) {
        let violation = if let Some(order) = error.downcast_ref::<OutOfOrder>() {
            Violation {
                expected: order.expected.clone(),
                found: order.found.clone(),
            }
        } else if let Some(unreadable) = error.downcast_ref::<Unreadable>() {
            Violation {
                expected: String::new(),
                found: unreadable.found.clone(),
            }
        } else if let Some(range) = error.downcast_ref::<OutOfRange>() {
            Violation {
                expected: String::new(),
                found: range.found.clone(),
            }
        } else {
            self.failure.get_or_insert(error);
            return;
        };
        self.violations.push(violation);
    }

    fn caught<T>(&mut self, read: Checked<T>) -> Option<T> {
        match read {
            Ok(found) => Some(found),
            Err(error) => {
                self.violate(error);
                None
            }
        }
    }

    /// 要素の、修飾と先端を読む。修飾があれば、その最初の字句が、違反。先端は、`parse` が読んで、並びが終わる。
    fn unit<'a, T>(
        &mut self,
        chunk: &'a Chunk,
        parse: impl FnOnce(&mut Reader<'a>) -> Checked<T>,
    ) -> Option<T> {
        let read = match chunk.modifiers.rest.first() {
            Some(modifier) => Err(out_of_order(
                "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
                modifier,
            )),
            None => {
                let mut r = Reader::new(&chunk.head);
                parse(&mut r).and_then(|found| r.done().map(|()| found))
            }
        };
        self.caught(read)
    }

    /// 要素の終端を読む: 本体を持つ要素（`closes`）は、`}`。その後ろに、要素の終わりの `;`。
    fn end(&mut self, chunk: &Chunk, closes: bool, end: End) -> Option<()> {
        let mut r = Reader::new(&chunk.tail);
        let read = (|| {
            if closes {
                r.expect("}")?;
            }
            match end {
                End::Required => r.expect(";")?,
                End::Optional => {
                    r.eat(";")?;
                }
                End::Absent if r.is(";") => {
                    return Err(
                        r.fail("catch（try のブロックの `}` と catch の間に、`;` は、書けない）")
                    );
                }
                End::Absent => {}
            }
            r.done()
        })();
        self.caught(read)
    }

    /// 並びの誤り。ブロック一つにつき、最初の一つだけが、違反になる。来た字句 `found` が、読めない字句か、範囲を超える
    /// リテラルなら、違反にしない: その字句を持つ要素の、頭の誤りが、その字句を言う。
    fn misplaced(&mut self, reported: &mut bool, expected: &str, found: &Token) {
        if !*reported {
            *reported = true;
            if lexical(found).is_ok() {
                self.violate(out_of_sequence(expected, found));
            }
        }
    }

    /// 要素の数が足りないブロック。違反の位置は、ブロックを閉じる `}`。
    fn short(&mut self, expected: &str, owner: &Chunk) {
        self.violate(out_of_sequence(expected, closing(owner)));
    }

    /// 頭に誤りのある要素の本体を読む。木は、捨てる。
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

    /// 文の並び（`Block`、`ArmBlock`、`CatchBlock`）。`throwable` は、最後の文に、`throw` の文を書けるブロック。
    fn block(&mut self, owner: &Chunk, throwable: bool) -> Block {
        let mut block = Block {
            statements: Vec::new(),
            closing: None,
            unread: Vec::new(),
            range: braces(owner),
        };
        let mut reported = false;
        let mut elements = owner.body.iter().peekable();
        while let Some(element) = elements.next() {
            let read = match head_word(element) {
                "try" => match elements.next_if(|next| head_word(next) == "catch") {
                    Some(catch) => self.try_statement(element, catch),
                    None => {
                        self.try_part(element);
                        // `catch` が足りない所: `try` のブロックを閉じる `}` の、すぐ後ろの字句
                        let after = elements
                            .peek()
                            .map_or(closing(owner), |next| first_token(next));
                        self.misplaced(
                            &mut reported,
                            "catch（try の後ろには、catch が要る）",
                            after,
                        );
                        None
                    }
                },
                "catch" => {
                    self.misplaced(
                        &mut reported,
                        "文（catch は、try のすぐ後ろに書く）",
                        first_token(element),
                    );
                    self.catch_part(element);
                    None
                }
                "throw" => {
                    let last = throwable && elements.peek().is_none();
                    if !last {
                        let expected = if throwable {
                            "文（throw の文は、ブロックの最後にだけ書ける）"
                        } else {
                            "文（throw の文を書けるのは、アームのブロックと、catch のブロックの、最後だけ）"
                        };
                        self.misplaced(&mut reported, expected, first_token(element));
                    }
                    let thrown = self.throw_statement(element);
                    if last && thrown.is_some() {
                        block.closing = thrown;
                        continue;
                    }
                    None
                }
                _ => self.statement(element),
            };
            match read {
                Some(statement) => block.statements.push(statement),
                None => block.unread.push(first_token(element).clone()),
            }
        }
        block
    }

    /// `throw` の文: `Throw` と、文の終わりの `;`。
    fn throw_statement(&mut self, chunk: &Chunk) -> Option<Throw> {
        let head = self.unit(chunk, throw);
        if head.is_none() {
            self.discard(chunk);
        }
        let thrown = head?;
        self.end(chunk, false, End::Required)?;
        Some(thrown)
    }

    /// 文一つ（`try`、`catch`、`throw` のほか）。
    fn statement(&mut self, chunk: &Chunk) -> Option<Stmt> {
        let Some(head) = self.unit(chunk, stmt_head) else {
            self.discard(chunk);
            return None;
        };
        let (form, closes) = match head {
            StmtHead::Done(form) => (Some(*form), false),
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
                (enough.then_some(form), true)
            }
            StmtHead::Disjoint => {
                let (found, enough) = self.disjoint(chunk);
                (enough.then_some(StmtForm::Disjoint(found)), true)
            }
            StmtHead::For {
                disjoint,
                variable,
                source,
            } => {
                let body = self.block(chunk, false);
                let found = For {
                    disjoint,
                    variable,
                    source,
                    body,
                };
                (Some(StmtForm::For(found)), true)
            }
        };
        // `;` を省けるのは、すぐ前の字句が `}` のときだけ
        let braced = closes
            || chunk
                .head
                .rest
                .last()
                .is_some_and(|token| token.text == "}");
        let end = if braced { End::Optional } else { End::Required };
        let ended = self.end(chunk, closes, end);
        let form = form?;
        ended?;
        Some(Stmt {
            form,
            range: span(first_token(chunk), last_token(chunk)),
        })
    }

    /// `try` の文: `try` とそのブロックの範囲と、`catch` とそのブロックの範囲。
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

    /// `try` とそのブロック。`}` の後ろに、`;` は、書けない。
    fn try_part(&mut self, chunk: &Chunk) -> Option<Block> {
        let head = self.unit(chunk, |r| {
            r.expect("try")?;
            r.expect("{")
        });
        if head.is_none() {
            self.discard(chunk);
            return None;
        }
        let body = self.block(chunk, false);
        self.end(chunk, true, End::Absent)?;
        Some(body)
    }

    /// `catch` とそのブロック: 受けた例外の名前と、`CatchBlock` か `CatchArms`。
    fn catch_part(&mut self, chunk: &Chunk) -> Option<(Token, Handler)> {
        let Some((caught, classifier)) = self.unit(chunk, catch_head) else {
            self.discard(chunk);
            return None;
        };
        let handler = match classifier {
            Some(classifier) => {
                let (body, enough) = self.arms(chunk);
                enough.then_some(Handler::Arms(CatchArms { classifier, body }))
            }
            None => Some(Handler::Block(self.block(chunk, true))),
        };
        let ended = self.end(chunk, true, End::Optional);
        let handler = handler?;
        ended?;
        Some((caught, handler))
    }

    /// `match` と `CatchArms` のアームの並び。戻り値の二つ目は、アームを一つ以上書いているか。
    ///
    /// アームが `else` のアームかは、先端の頭の語で決める: 頭に誤りのあるアームも、並びの中の一つに数える。
    fn arms(&mut self, owner: &Chunk) -> (MatchArms, bool) {
        let mut arms = MatchArms {
            arms: Vec::new(),
            rest: None,
            unread: Vec::new(),
        };
        let mut reported = false;
        let (mut cased, mut closed) = (false, false);
        for element in &owner.body {
            let is_else = head_word(element) == "else";
            let placed = if closed {
                self.misplaced(
                    &mut reported,
                    "アームの並びの終わり（else のアームは、最後に一つだけ）",
                    first_token(element),
                );
                false
            } else if is_else && !cased {
                self.misplaced(
                    &mut reported,
                    "ケースの名前（else のアームは、ほかのアームを一つ以上書いた後ろに書く）",
                    first_token(element),
                );
                false
            } else {
                true
            };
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
            self.short("アーム（アームは、一つ以上）", owner);
        }
        (arms, enough)
    }

    /// アーム一つ（`MatchArm`、`ElseArm`）。アームの終わりの `;` は、省けない。
    fn arm(&mut self, chunk: &Chunk) -> Option<ArmRead> {
        let Some(head) = self.unit(chunk, arm_head) else {
            self.discard(chunk);
            return None;
        };
        let (body, closes) = match head.body {
            Some(body) => (body, false),
            None => (ArmBody::Block(self.block(chunk, true)), true),
        };
        self.end(chunk, closes, End::Required)?;
        let range = span(first_token(chunk), last_token(chunk));
        Some(match head.cases {
            Some(cases) => ArmRead::Case(MatchArm { cases, body, range }),
            None => ArmRead::Else(ElseArm { body, range }),
        })
    }

    /// `disjoint` のアームの並び。戻り値の二つ目は、アームを二つ以上書いているか。
    fn disjoint(&mut self, owner: &Chunk) -> (Disjoint, bool) {
        let mut found = Disjoint {
            arms: Vec::new(),
            unread: Vec::new(),
        };
        for element in &owner.body {
            match self.disjoint_arm(element) {
                Some(arm) => found.arms.push(arm),
                None => found.unread.push(first_token(element).clone()),
            }
        }
        let enough = owner.body.len() >= 2;
        if !enough {
            self.short("アーム（disjoint のアームは、二つ以上）", owner);
        }
        (found, enough)
    }

    /// `disjoint` のアーム一つ: 頭の字句が `{` なら、ブロック。ほかは、文の一つ（`ArmStmt`）。
    fn disjoint_arm(&mut self, chunk: &Chunk) -> Option<Arm> {
        match head_word(chunk) {
            "{" => {
                if self.unit(chunk, |r| r.expect("{")).is_none() {
                    self.discard(chunk);
                    return None;
                }
                let body = self.block(chunk, false);
                self.end(chunk, true, End::Optional)?;
                Some(Arm::Block(body))
            }
            "val" | "return" | "try" | "catch" | "throw" => {
                self.unit(chunk, |r| -> Checked {
                    Err(r.fail(
                        "アームに書ける文（val、return、try、throw は、ブロックのアームの中に書く）",
                    ))
                });
                self.discard(chunk);
                None
            }
            _ => self.statement(chunk).map(Arm::Single),
        }
    }
}

/// 葉 `wiringBody`。
pub(crate) fn wiring_body(owner: &Chunk) -> Checked<WiringRead> {
    if !opens(owner) {
        return Ok(WiringRead {
            block: None,
            violations: Vec::new(),
        });
    }
    let mut wiring = Wiring {
        violations: Vec::new(),
        failure: None,
    };
    let block = wiring.block(owner, false);
    match wiring.failure {
        Some(error) => Err(error),
        None => Ok(WiringRead {
            block: Some(block),
            violations: wiring.violations,
        }),
    }
}
