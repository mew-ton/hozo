use super::*;

pub(super) fn implicit(tree: &Tree) -> bool {
    match tree {
        Tree::Op(decl) => decl.implicit.is_some(),
        Tree::Read(decl) => decl.implicit.is_some(),
        Tree::Effect(decl) => decl.implicit.is_some(),
        _ => false,
    }
}

pub(super) fn exported(tree: &Tree) -> bool {
    let modifiers = match tree {
        Tree::Scalar(decl) => &decl.modifiers,
        Tree::Model(decl) => &decl.modifiers,
        Tree::Union(decl) => &decl.modifiers,
        Tree::Exception(decl) => &decl.modifiers,
        Tree::Classify(decl) => &decl.modifiers,
        Tree::Ambient(decl) => &decl.modifiers,
        Tree::Op(decl) => &decl.modifiers,
        Tree::Decorator(DecoratorDecl::Fn(decl)) => &decl.modifiers,
        Tree::Decorator(DecoratorDecl::For(decl)) => &decl.modifiers,
        Tree::Decorator(DecoratorDecl::Alias(decl)) => &decl.modifiers,
        _ => return false,
    };
    modifiers.exported.is_some()
}

pub(super) fn sort(tree: &Tree) -> Option<Sort> {
    Some(match tree {
        Tree::Model(_) => Sort::Model,
        Tree::Scalar(_) => Sort::Scalar,
        Tree::Union(union) => {
            if union.members.iter().any(|member| member.type_.is_some()) {
                Sort::Arms
            } else {
                Sort::Names
            }
        }
        Tree::State(_) => Sort::State,
        Tree::Ambient(_) => Sort::Ambient,
        Tree::Op(_) => Sort::Op,
        Tree::Read(_) => Sort::Read,
        Tree::Effect(_) => Sort::Effect,
        Tree::Exception(_) => Sort::Exception,
        Tree::Classify(decl) => match decl.subject {
            ClassifySubject::AnyException(_) => Sort::Raised,
            _ => Sort::Classify,
        },
        Tree::Decorator(_) => Sort::Decorator,
        Tree::Bind(_) => return None,
    })
}

pub(super) fn field_name<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    r.expect_kind(&[Lexeme::Ident, Lexeme::Word], "フィールドの名前")
}

pub(super) fn doc_comment(r: &mut Reader<'_>) -> Checked<Option<Token>> {
    if lexeme(&r.look()?.text) == Lexeme::DocComment {
        return Ok(Some(r.bump()?.clone()));
    }
    Ok(None)
}

pub(super) fn at_end(r: &Reader<'_>) -> Checked<bool> {
    Ok(r.look()?.text.is_empty())
}

pub(super) fn described(modifiers: &Cursor) -> Checked<Modifiers> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    r.done()?;
    Ok(Modifiers {
        doc,
        decorators: Vec::new(),
        exported: None,
    })
}

pub(super) fn decorated(modifiers: &Cursor) -> Checked<Modifiers> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let decorators = decorators(&mut r)?;
    r.done()?;
    Ok(Modifiers {
        doc,
        decorators,
        exported: None,
    })
}

pub(super) fn exportable(modifiers: &Cursor) -> Checked<Modifiers> {
    let mut r = Reader::new(modifiers);
    let doc = doc_comment(&mut r)?;
    let decorators = decorators(&mut r)?;
    let exported = if r.look()?.text == "export" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    r.done()?;
    Ok(Modifiers {
        doc,
        decorators,
        exported,
    })
}

pub(super) fn unmodified(modifiers: &Cursor) -> Checked {
    Reader::new(modifiers).done()
}

pub(super) fn terminated(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    r.expect(";")?;
    r.done()
}

pub(super) fn closed(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    r.expect("}")?;
    r.done()
}

pub(super) fn finished(chunk: &Chunk) -> Checked {
    let bodied = chunk
        .head
        .rest()
        .last()
        .is_some_and(|token| token.text == "{");
    if bodied {
        closed(&chunk.tail)
    } else {
        terminated(&chunk.tail)
    }
}

pub(super) fn member_tail(tail: &Cursor) -> Checked {
    let mut r = Reader::new(tail);
    match r.look()?.text.as_str() {
        "}" => {
            r.bump()?;
            r.expect(";")?;
        }
        ";" => {
            r.bump()?;
        }
        _ => return Err(r.fail(";")),
    }
    r.done()
}

/// デコレータ名（`fn` 以外の予約語も可。`decorator` 直後の `fn` は常に `decorator fn` の先頭）。
pub(super) fn decorator_name<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    if r.look()?.text == "fn" {
        r.bump()?;
    }
    let token = r.look()?;
    if token.text == "fn" || !matches!(lexeme(&token.text), Lexeme::Ident | Lexeme::Word) {
        return Err(out_of_sequence("名前", token));
    }
    r.bump()
}

pub(super) fn last_type(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let found = type_expr(r)?;
    r.done()?;
    Ok(found)
}

pub(super) fn typed_rest(at: &Cursor) -> Checked<TypeExpr> {
    let mut r = Reader::new(at);
    r.expect(":")?;
    last_type(&mut r)
}

/// 本体要素ごとに判定を求め、誤りのない要素を並べる（`plain` はデコレータ不可の要素）。
pub(super) fn elements<T>(
    body: &[Chunk],
    of: MemberKind,
    judge: &mut dyn Judge,
    mut element: impl FnMut(&Chunk, &mut dyn Judge) -> Checked<T>,
) -> Vec<T> {
    let plain = of == MemberKind::Union;
    let mut found = Vec::new();
    for chunk in body {
        judge_comments(judge, &chunk.modifiers, plain);
        if let Some(mistake) = judge.judge(Unit::Member(chunk.clone(), of)) {
            judge.record(mistake);
            continue;
        }
        if let Ok(one) = element(chunk, judge) {
            found.push(one);
        }
    }
    found
}

pub(super) fn model_body(body: &[Chunk], judge: &mut dyn Judge) -> Vec<Member> {
    elements(body, MemberKind::Model, judge, |chunk, _| member(chunk))
}

pub(super) fn model_decl(chunk: &Chunk, named: &Step, judge: &mut dyn Judge) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    let base = if r.look()?.text == "extends" {
        r.bump()?;
        Some(r.qualified()?.clone())
    } else {
        None
    };
    r.expect("{")?;
    r.done()?;
    closed(&chunk.tail)?;
    member_sequence(chunk)?;
    let members = model_body(&chunk.body, judge);
    Ok(Tree::Model(ModelDecl {
        modifiers,
        name: named.token.clone(),
        base,
        members,
        range: chunk.range.clone(),
    }))
}

pub(super) fn scalar_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let mut r = Reader::new(&named.next);
    r.expect("extends")?;
    let base = last_type(&mut r)?;
    terminated(&chunk.tail)?;
    Ok(Tree::Scalar(ScalarDecl {
        modifiers,
        ambient: None,
        name: named.token.clone(),
        base: Some(base),
        range: chunk.range.clone(),
    }))
}

pub(super) fn ambient_scalar_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let ambient = Reader::new(&chunk.head).bump()?.clone();
    let mut r = Reader::new(&named.next);
    let base = if r.look()?.text == "extends" {
        r.bump()?;
        Some(last_type(&mut r)?)
    } else {
        r.done()?;
        None
    };
    terminated(&chunk.tail)?;
    Ok(Tree::Scalar(ScalarDecl {
        modifiers,
        ambient: Some(ambient),
        name: named.token.clone(),
        base,
        range: chunk.range.clone(),
    }))
}

pub(super) fn state_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = decorated(&chunk.modifiers)?;
    let type_ = typed_rest(&named.next)?;
    terminated(&chunk.tail)?;
    Ok(Tree::State(StateDecl {
        modifiers,
        name: named.token.clone(),
        type_,
        range: chunk.range.clone(),
    }))
}

pub(super) fn ambient_decl(chunk: &Chunk, named: &Step) -> Checked<Tree> {
    let modifiers = exportable(&chunk.modifiers)?;
    let type_ = typed_rest(&named.next)?;
    terminated(&chunk.tail)?;
    Ok(Tree::Ambient(AmbientDecl {
        modifiers,
        name: named.token.clone(),
        type_,
        range: chunk.range.clone(),
    }))
}
