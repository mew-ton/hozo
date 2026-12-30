use super::*;

/// 先頭字句で文種別を決める（ANALYZER_REQ14。`try`・`catch`・`throw` はブロック側で読み分ける）。
pub(super) fn stmt_head(r: &mut Reader<'_>) -> Checked<StmtHead> {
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
        _ if r.is("@") || is_name(r) => Ok(StmtHead::Done(Box::new(StmtForm::Call(call(r)?)))),
        _ => Err(r.fail("文")),
    }
}

pub(super) fn catch_head(r: &mut Reader<'_>) -> Checked<(Token, Option<Token>)> {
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

pub(super) struct ArmHead {
    pub(super) cases: Option<Vec<Token>>,
    pub(super) body: Option<ArmBody>,
}

/// `=>` 直後の `{` が先端末尾なら `ArmBlock`（レコードリテラルの `{}` は先端内に完結する）。
pub(super) fn arm_head(r: &mut Reader<'_>) -> Checked<ArmHead> {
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
pub(super) enum End {
    Required,
    Optional,
    Absent,
}

/// 要素の修飾（あれば違反。`@` で始まるものは、呼び出しの前のデコレータの適用として先端と読む）と先端を読む。
pub(super) fn unit_head<'a, T>(
    chunk: &'a Chunk,
    parse: impl FnOnce(&mut Reader<'a>) -> Checked<T>,
) -> Checked<T> {
    let code = match chunk.modifiers.rest().first() {
        Some(modifier) if modifier.text == "@" => &chunk.adorned,
        Some(modifier) => {
            return Err(out_of_order(
                "文かアーム（説明のコメントも、デコレータの適用も、付けられない）",
                modifier,
            ))
        }
        None => &chunk.head,
    };
    let mut r = Reader::new(code);
    let found = parse(&mut r)?;
    r.done()?;
    Ok(found)
}

pub(super) fn unit_end(chunk: &Chunk, closes: bool, end: End) -> Checked {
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
pub(super) fn statement_end(chunk: &Chunk, head: &StmtHead) -> (bool, End) {
    let closes = !matches!(head, StmtHead::Done(_));
    let braced = closes
        || chunk
            .head
            .rest()
            .last()
            .is_some_and(|token| token.text == "}");
    (closes, if braced { End::Optional } else { End::Required })
}

pub(super) fn try_head(r: &mut Reader<'_>) -> Checked {
    r.expect("try")?;
    r.expect("{")
}

pub(super) fn unarmed(r: &mut Reader<'_>) -> Checked {
    Err(r.fail("アームに書ける文（val、return、try、throw は、ブロックのアームの中に書く）"))
}

/// 並び外れの違反（字句自体に誤りがある場合は要素の頭の誤りに譲る）。
pub(super) fn out_of_place(expected: &str, found: &Token) -> Option<Failure> {
    lexical(found)
        .ok()
        .map(|()| out_of_sequence(expected, found))
}

pub(super) enum Inner {
    Statements,
    Closing,
    Arms,
    Disjoint,
}

pub(super) fn inner_of(chunk: &Chunk) -> Inner {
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

pub(super) enum ArmRead {
    Case(MatchArm),
    Else(ElseArm),
}

pub(super) struct Wiring<'j> {
    pub(super) judge: &'j mut dyn Judge,
}
