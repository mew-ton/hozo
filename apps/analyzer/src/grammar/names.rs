use super::*;

pub(super) fn names(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    let mut found = Vec::new();
    r.list(|r| {
        found.push(r.qualified()?.clone());
        Ok(())
    })?;
    Ok(found)
}

pub(super) fn throws_rest(r: &mut Reader<'_>, outer: Option<Token>) -> Checked<ThrowsClause> {
    let exceptions = names(r)?;
    let mut relations = Vec::new();
    while r.is("prevents") || r.is("keeps") {
        relations.push(r.bump()?.clone());
        r.expect("effects")?;
    }
    Ok(ThrowsClause {
        outer,
        exceptions,
        relations,
    })
}

/// 節を一つ読む。節の先頭でなければ `None`。
pub(super) fn clause(r: &mut Reader<'_>, at: ClauseAt) -> Checked<Option<Clause>> {
    let decorator = at == ClauseAt::Decorator;
    let full = at != ClauseAt::ImplicitFn;
    let outer = if decorator && r.is("outer") && r.ahead(1).text == "throws" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    let found = if r.eat("throws")? {
        Clause::Throws(throws_rest(r, outer)?)
    } else if full && r.eat("reads")? {
        Clause::Reads(names(r)?)
    } else if full && r.eat("effects")? {
        Clause::Effects(names(r)?)
    } else if at == ClauseAt::Op && r.eat("calls")? {
        Clause::Calls(names(r)?)
    } else if decorator && r.is("implicit") && r.ahead(1).text == "calls" {
        let implicit = r.bump()?.clone();
        r.bump()?;
        Clause::ImplicitCalls(implicit, names(r)?)
    } else if decorator && r.eat("catches")? {
        let exceptions = names(r)?;
        let handling = r.peek();
        let target = if r.eat("halts")? {
            Some(r.qualified()?.clone())
        } else if r.eat("recovers")? || r.eat("ignores")? {
            None
        } else {
            return Err(r.fail("recovers か halts か ignores"));
        };
        Clause::Catches(CatchesClause {
            exceptions,
            handling: handling.clone(),
            target,
        })
    } else {
        return Ok(None);
    };
    Ok(Some(found))
}

pub(super) fn clauses(r: &mut Reader<'_>, at: ClauseAt) -> Checked<Vec<Clause>> {
    let mut found = Vec::new();
    while let Some(one) = clause(r, at)? {
        found.push(one);
    }
    Ok(found)
}

pub(super) const STATE_OPS: &[&str] = &["post", "put", "delete"];

pub(super) fn is_state_op(token: &Token) -> bool {
    lexeme(&token.text) == Lexeme::Name && STATE_OPS.contains(&last_element(token))
}

pub(super) fn case_set(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    if r.is("any") {
        return Ok(vec![r.bump()?.clone()]);
    }
    let mut found = Vec::new();
    r.list(|r| {
        found.push(r.ident()?.clone());
        Ok(())
    })?;
    Ok(found)
}

/// 効果の宛先（末尾要素が状態操作なら `BuiltinEffect`、それ以外は `Transition`）。
pub(super) fn effect_target(r: &mut Reader<'_>) -> Checked<EffectTarget> {
    if is_state_op(r.peek()) {
        let target = r.bump()?.clone();
        let row = if r.eat("as")? {
            let row = if r.is("else") {
                r.bump()?
            } else {
                case_ref(r)?
            };
            Some(row.clone())
        } else {
            None
        };
        return Ok(EffectTarget::Builtin(BuiltinEffect { target, row }));
    }
    let subject = match r.qualified() {
        Ok(subject) => subject.clone(),
        Err(_) => return Err(r.fail("状態.操作か、状態の名前")),
    };
    r.expect("as")?;
    let before = case_set(r)?;
    r.expect("->")?;
    let after = case_set(r)?;
    Ok(EffectTarget::Transition(Transition {
        subject,
        before,
        after,
    }))
}

pub(super) fn case_typing(r: &mut Reader<'_>) -> Checked<CaseTyping> {
    let mark = r.mark();
    if r.eat("any")? {
        r.expect("exception")?;
        r.expect("as")?;
        if r.is("else") {
            let rest = Some(r.bump()?.clone());
            return Ok(CaseTyping::Exception(ExceptionTyping {
                range: r.since(&mark),
                exceptions: Vec::new(),
                rest,
            }));
        }
        let mut exceptions = vec![r.qualified()?.clone()];
        while r.eat("|")? {
            exceptions.push(r.qualified()?.clone());
        }
        return Ok(CaseTyping::Exception(ExceptionTyping {
            range: r.since(&mark),
            exceptions,
            rest: None,
        }));
    }
    let subject = type_expr(r)?;
    r.expect("as")?;
    let type_ = if r.is("else") || r.is("none") {
        TypeOrKeyword::Keyword(r.bump()?.clone())
    } else {
        TypeOrKeyword::Typed(type_expr(r)?)
    };
    Ok(CaseTyping::Value(ValueTyping {
        subject,
        type_,
        range: r.since(&mark),
    }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DecoratorForm {
    Function,
    Targets,
    Alias,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CaseTypeAt {
    /// `Target`・`RestType`（省略可印なし）。
    Plain,
    /// `ParamType`（末尾の `?` を省略可印とする）。
    Optional,
}

/// `CaseKind` と末尾の省略可印（対象型に最外の `?`・`nullable<...>` は不可）。
pub(super) fn case_kind(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<(CaseKind, Option<Token>)> {
    r.expect("case")?;
    if !r.eat("of")? {
        return Ok((CaseKind { subject: None }, optional_mark(r, at)?));
    }
    if r.is("any") || r.is("never") {
        let subject = Some(TypeOrKeyword::Keyword(r.bump()?.clone()));
        return Ok((CaseKind { subject }, optional_mark(r, at)?));
    }
    let mark = r.mark();
    let first = mark.first;
    let nullable = first.text == "nullable";
    let prefix = type_prefix(r)?;
    let mut suffixes = type_suffixes(r)?;
    // 省略可印の位置では末尾の `?` 一つを印とし、`??` は一つを型に残す。
    // `on` 付きの型には省略可印が付かないため `on` の前の `?` は型のもの。
    let marked = at == CaseTypeAt::Optional && !r.is("on");
    let optional = if marked && suffixes.last().is_some_and(|mark| mark.text == "?") {
        suffixes.pop().cloned()
    } else {
        None
    };
    let expected = "省略可能でない型（省略可能な型を対象にする分類のケースは、case of 分類の名前）";
    match suffixes.last() {
        Some(mark) if mark.text != "[" => return Err(out_of_order(expected, mark)),
        None if nullable => return Err(out_of_order(expected, first)),
        _ => {}
    }
    // 省略可印は型の式の範囲に含めない。
    let mut typed = r.after(&mark);
    if optional.is_some() {
        typed.next_back();
    }
    let last = typed.next_back().unwrap_or(first);
    let cases = on_cases(r)?;
    let range = if cases.is_empty() {
        span(first, last)
    } else {
        r.since(&mark)
    };
    let subject = TypeExpr {
        range,
        prefix,
        suffixes: suffixes.into_iter().cloned().collect(),
        cases,
    };
    let kind = CaseKind {
        subject: Some(TypeOrKeyword::Typed(subject)),
    };
    Ok((kind, optional))
}

/// 型の式と、省略可印の位置での、末尾の `?` 一つ（印。`??` は、一つを型に残す。`on` 付きの型は、印を持たない）。
fn marked_type(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<(TypeExpr, Option<Token>)> {
    let mark = r.mark();
    let first = mark.first;
    let prefix = type_prefix(r)?;
    let mut suffixes = type_suffixes(r)?;
    let marked = at == CaseTypeAt::Optional && !r.is("on");
    let optional = if marked && suffixes.last().is_some_and(|mark| mark.text == "?") {
        suffixes.pop().cloned()
    } else {
        None
    };
    let mut typed = r.after(&mark);
    if optional.is_some() {
        typed.next_back();
    }
    let last = typed.next_back().unwrap_or(first);
    let cases = on_cases(r)?;
    let range = if cases.is_empty() {
        span(first, last)
    } else {
        r.since(&mark)
    };
    let of = TypeExpr {
        range,
        prefix,
        suffixes: suffixes.into_iter().cloned().collect(),
        cases,
    };
    Ok((of, optional))
}

pub(super) fn optional_mark(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<Option<Token>> {
    if at == CaseTypeAt::Optional && r.is("?") {
        return Ok(Some(r.bump()?.clone()));
    }
    Ok(None)
}

pub(super) fn any_type(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<AnyType> {
    if r.is("case") {
        let (kind, optional) = case_kind(r, at)?;
        return Ok(AnyType {
            kind: KindRef::Case(kind),
            on: None,
            optional,
            of: None,
        });
    }
    if r.is("ambient") {
        let kind = KindRef::Word(r.bump()?.clone());
        if !r.eat("of")? {
            let optional = optional_mark(r, at)?;
            return Ok(AnyType {
                kind,
                on: None,
                optional,
                of: None,
            });
        }
        let (of, optional) = marked_type(r, at)?;
        return Ok(AnyType {
            kind,
            on: None,
            optional,
            of: Some(of),
        });
    }
    let kinds = ["exception", "effect", "state", "op", "model", "variant"];
    if !kinds.contains(&r.peek().text.as_str()) {
        return Err(r.fail("any の種類"));
    }
    let kind = KindRef::Word(r.bump()?.clone());
    let on = if r.eat("on")? {
        if !is_state_op(r.peek()) {
            return Err(r.fail("状態.操作"));
        }
        Some(r.qualified()?.clone())
    } else {
        None
    };
    let optional = optional_mark(r, at)?;
    Ok(AnyType {
        kind,
        on,
        optional,
        of: None,
    })
}
