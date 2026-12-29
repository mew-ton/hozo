use super::*;

pub(super) fn union_decl(chunk: &Chunk, named: &Step, judge: &mut dyn Judge) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("{")?;
    r.done()?;
    closed(&chunk.tail)?;
    let members = elements(&chunk.body, MemberKind::Union, judge, union_member);
    Ok(Tree::Union(UnionDecl {
        modifiers,
        name: named.token.clone(),
        members,
        range: chunk.range.clone(),
    }))
}

pub(super) fn parameter(at: &Cursor) -> Checked<Param> {
    let mut r = Reader::new(at);
    let decorators = decorators(&mut r)?;
    let name = r.ident()?.clone();
    r.expect(":")?;
    let type_ = last_type(&mut r)?;
    Ok(Param {
        range: Range {
            start: name.range.start.clone(),
            end: type_.range.end.clone(),
        },
        decorators,
        name,
        type_,
    })
}

pub(super) fn parameters(at: &Cursor) -> Checked<(Vec<Param>, Cursor)> {
    let (inside, next) = enclosed(at)?;
    let params = separated(&inside)
        .iter()
        .map(parameter)
        .collect::<Checked<Vec<Param>>>()?;
    Ok((params, next))
}

pub(super) fn op_end(r: &mut Reader<'_>, implicit: bool) -> Checked {
    match r.look()?.text.as_str() {
        "{" if !implicit => {
            r.bump()?;
            r.done()
        }
        "" => Ok(()),
        _ if implicit => Err(r.fail(";（implicit fn は、本体を持てない）")),
        _ => Err(r.fail("; か {")),
    }
}

pub(super) fn implicit_word(chunk: &Chunk) -> Option<Token> {
    chunk
        .head
        .rest()
        .first()
        .filter(|token| token.text == "implicit")
        .cloned()
}

/// op の修飾と `@extern` 引数（`implicit fn` は `@extern`・`export` 不可）。
pub(super) fn op_modifiers(
    modifiers: &Cursor,
    implicit: bool,
) -> Checked<(Modifiers, Option<Token>)> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let mut decorators = Vec::new();
    let mut location = None;
    while r.is("@") {
        if r.ahead(1).text == "extern" {
            r.bump()?;
            // 誤り位置は他の核の印と同じく `@` の後ろの名前。
            if implicit || location.is_some() {
                return Err(r.fail(
                    "デコレータの名前（核の印 @extern は、implicit でない op に、一度だけ書ける）",
                ));
            }
            r.bump()?;
            r.expect("(")?;
            let quoted = r.look()?;
            if lexeme(&quoted.text) != Lexeme::Str || quoted.text.starts_with("\"\"\"") {
                return Err(r.fail("既存のコードの場所（一行の文字列）"));
            }
            location = Some(r.bump()?.clone());
            r.expect(")")?;
        } else if location.is_some() {
            return Err(r.fail("export か fn（デコレータの適用は、核の印 @extern の前に書く）"));
        } else {
            decorators.push(decorator(&mut r)?);
        }
    }
    let exported = if !implicit && r.look()?.text == "export" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    r.done()?;
    let modifiers = Modifiers {
        doc,
        decorators,
        exported,
    };
    Ok((modifiers, location))
}

/// `OpDecl` の名前以降（`implicit fn` は `throws` 節のみで本体不可）。
pub(super) fn op_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let implicit = implicit_word(chunk);
    let (modifiers, location) = op_modifiers(&chunk.modifiers, implicit.is_some())?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    let at = if implicit.is_some() {
        ClauseAt::ImplicitFn
    } else {
        ClauseAt::Op
    };
    let type_ = if r.look()?.text == ":" {
        r.bump()?;
        let found = op_type(&mut r, at)?;
        op_end(&mut r, implicit.is_some())?;
        Some(found)
    } else {
        op_end(&mut r, implicit.is_some())?;
        None
    };
    finished(chunk)?;
    Ok(Tree::Op(OpDecl {
        modifiers,
        location,
        implicit,
        name: named.token.clone(),
        params,
        type_,
        body: None,
        range: chunk.range.clone(),
    }))
}

pub(super) fn read_target(r: &mut Reader<'_>) -> Checked<Token> {
    if r.look()?.text != "reads" {
        return Err(r.fail("reads"));
    }
    r.bump()?;
    let target = r.qualified()?.clone();
    r.done()?;
    Ok(target)
}

/// `ReadDecl` の名前以降（`implicit read fn` は戻り値必須・宛先不可）。
pub(super) fn read_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let implicit = implicit_word(chunk);
    let modifiers = decorated(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let mut r = Reader::new(&next);
    r.expect(":")?;
    let (returns, target) = if implicit.is_some() {
        let returns = return_type(&mut r)?;
        r.done()?;
        (Some(returns), None)
    } else {
        let returns = if r.look()?.text == "reads" {
            None
        } else {
            Some(return_type(&mut r)?)
        };
        (returns, Some(read_target(&mut r)?))
    };
    terminated(&chunk.tail)?;
    Ok(Tree::Read(ReadDecl {
        modifiers,
        implicit,
        name: named.token.clone(),
        params,
        type_: ReadType { returns, target },
        range: chunk.range.clone(),
    }))
}

/// `EffectDecl` の名前以降（`implicit effect fn` は `:` 省略可・宛先不可）。
pub(super) fn effect_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let implicit = implicit_word(chunk);
    let modifiers = decorated(&chunk.modifiers)?;
    let (params, next) = parameters(&named.next)?;
    let type_ = if implicit.is_some() {
        implicit_effect_type(&next)?
    } else {
        let mut r = Reader::new(&next);
        r.expect(":")?;
        effect_type(&r.cursor())?
    };
    terminated(&chunk.tail)?;
    Ok(Tree::Effect(EffectDecl {
        modifiers,
        implicit,
        name: named.token.clone(),
        params,
        type_,
        range: chunk.range.clone(),
    }))
}

/// 例外の引数並び（括弧を書く場合は 1 つ以上）。
pub(super) fn exception_params(at: &Cursor) -> Checked<(Vec<Param>, Cursor)> {
    let r = Reader::new(at);
    if matches!(r.look()?.text.as_str(), ":" | "") {
        return Ok((Vec::new(), at.clone()));
    }
    let (inside, _) = enclosed(at)?;
    let first = Reader::new(&inside).look()?.clone();
    if first.text.is_empty() {
        return Err(out_of_sequence("引数", &first));
    }
    parameters(at)
}

pub(super) fn exception_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let (params, next) = exception_params(&named.next)?;
    let mut r = Reader::new(&next);
    let shape = if at_end(&r)? {
        None
    } else {
        r.expect(":")?;
        let shape = type_expr(&mut r)?;
        r.expect("{")?;
        r.done()?;
        Some(shape)
    };
    finished(chunk)?;
    Ok(Tree::Exception(ExceptionDecl {
        modifiers,
        name: named.token.clone(),
        params,
        shape,
        body: None,
        range: chunk.range.clone(),
    }))
}

pub(super) fn bind_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    unmodified(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("to")?;
    let target = r.qualified()?.clone();
    r.expect(".")?;
    if !matches!(r.look()?.text.as_str(), "*" | "**") {
        return Err(r.fail("* か **"));
    }
    let wildcard = r.bump()?.clone();
    r.done()?;
    terminated(&chunk.tail)?;
    Ok(Tree::Bind(BindDecl {
        name: named.token.clone(),
        target,
        wildcard,
        range: chunk.range.clone(),
    }))
}

pub(super) fn classify_decl(chunk: &Chunk, named: &Step, judge: &mut dyn Judge) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let subject = classify_subject(&named.next)?;
    closed(&chunk.tail)?;
    let cases = elements(&chunk.body, MemberKind::Classify, judge, |chunk, _| {
        classify_case(chunk)
    });
    Ok(Tree::Classify(ClassifyDecl {
        modifiers,
        name: named.token.clone(),
        subject,
        cases,
        range: chunk.range.clone(),
    }))
}
