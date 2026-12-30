use super::*;

pub(super) fn closing(chunk: &Chunk) -> &Token {
    chunk.tail.rest().first().unwrap_or(chunk.tail.end())
}

pub(super) fn last_token(chunk: &Chunk) -> &Token {
    chunk
        .tail
        .rest()
        .last()
        .or(chunk.head.rest().last())
        .unwrap_or(chunk.tail.end())
}

pub(super) fn braces(chunk: &Chunk) -> Range {
    span(
        chunk.head.rest().last().unwrap_or(chunk.head.end()),
        closing(chunk),
    )
}

pub(super) fn head_word(chunk: &Chunk) -> &str {
    chunk.head.rest().first().map_or("", |token| &token.text)
}

pub(super) fn opens(chunk: &Chunk) -> bool {
    chunk
        .head
        .rest()
        .last()
        .is_some_and(|token| token.text == "{")
}

pub(super) fn is_name(r: &Reader<'_>) -> bool {
    matches!(r.kind(), Lexeme::Ident | Lexeme::Name)
}

pub(super) fn is_call(r: &Reader<'_>) -> bool {
    r.is("@") || (is_name(r) && r.ahead(1).text == "(")
}

/// `:` が続けば名前と値（予約語名可）、それ以外は値省略形。
pub(super) fn record_field(r: &mut Reader<'_>) -> Checked<RecordField> {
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
pub(super) fn delimited<'a, T>(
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

pub(super) fn primary(r: &mut Reader<'_>) -> Checked<Primary> {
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

pub(super) fn atom(r: &mut Reader<'_>) -> Checked<Atom> {
    let mut terms = vec![primary(r)?];
    while r.eat("??")? {
        terms.push(primary(r)?);
    }
    Ok(Atom { terms })
}

pub(super) fn atoms(r: &mut Reader<'_>) -> Checked<Vec<Atom>> {
    let mut found = vec![atom(r)?];
    while r.eat(",")? {
        found.push(atom(r)?);
    }
    Ok(found)
}

pub(super) fn call(r: &mut Reader<'_>) -> Checked<Call> {
    let decorators = decorators(r)?;
    if !decorators.is_empty() && !is_name(r) {
        return Err(r.fail("呼び出し（デコレータの適用を前に書けるのは、呼び出しだけ）"));
    }
    let name = r.qualified()?;
    r.expect("(")?;
    let args = if r.is(")") { Vec::new() } else { atoms(r)? };
    let close = r.peek();
    r.expect(")")?;
    Ok(Call {
        decorators,
        name: name.clone(),
        args,
        range: span(name, close),
    })
}

pub(super) fn throw(r: &mut Reader<'_>) -> Checked<Throw> {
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

pub(super) fn call_or_atom(r: &mut Reader<'_>) -> Checked<Expr> {
    if is_call(r) {
        Ok(Expr::Call(call(r)?))
    } else {
        Ok(Expr::Atom(atom(r)?))
    }
}

pub(super) struct MatchHead {
    pub(super) first: Token,
    pub(super) subject: Option<Atom>,
    pub(super) classifier: Token,
}

pub(super) fn match_head(r: &mut Reader<'_>) -> Checked<MatchHead> {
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

pub(super) enum Slot {
    Val(ValName),
    Assign(Token),
    Collect(Token),
    Return,
}

impl Slot {
    pub(super) fn form(self, value: Expr) -> StmtForm {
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

pub(super) enum StmtHead {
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
pub(super) fn valued(slot: Slot, r: &mut Reader<'_>) -> Checked<StmtHead> {
    if r.is("match") {
        Ok(StmtHead::Match(Some(slot), match_head(r)?))
    } else {
        Ok(StmtHead::Done(Box::new(slot.form(call_or_atom(r)?))))
    }
}

pub(super) fn val_name(r: &mut Reader<'_>) -> Checked<ValName> {
    let name = r.ident()?.clone();
    let type_ = if r.eat(":")? {
        Some(type_expr(r)?)
    } else {
        None
    };
    Ok(ValName { name, type_ })
}

/// 最初の `ValName` の後ろが `=` なら初期化付き、それ以外は空宣言の並び。
pub(super) fn val_head(r: &mut Reader<'_>) -> Checked<StmtHead> {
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

pub(super) fn for_head(r: &mut Reader<'_>, disjoint: Option<Token>) -> Checked<StmtHead> {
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
