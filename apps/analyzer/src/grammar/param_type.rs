use super::*;

/// `ParamType` / `RestType`（`RestType` では `?`・`[]` 不可）。
pub(super) fn param_type(r: &mut Reader<'_>, rest: bool) -> Checked<ParamType> {
    if r.eat("any")? {
        let at = if rest {
            CaseTypeAt::Plain
        } else {
            CaseTypeAt::Optional
        };
        return Ok(ParamType::Any(any_type(r, at)?));
    }
    let one = |r: &mut Reader<'_>| -> Checked<TypeExpr> {
        if rest {
            let mark = r.mark();
            let prefix = type_prefix(r)?;
            Ok(TypeExpr {
                range: r.since(&mark),
                prefix,
                suffixes: Vec::new(),
                cases: Vec::new(),
            })
        } else {
            type_expr(r)
        }
    };
    let mut types = vec![one(r)?];
    while r.eat("|")? {
        types.push(one(r)?);
    }
    Ok(ParamType::Types(types))
}

pub(super) struct DecoratorParams {
    pub(super) wrapped: Option<Token>,
    pub(super) params: Vec<DecoratorParam>,
    pub(super) rest: Option<DecoratorParam>,
}

/// `Params` / `FnParams`（`wrapped` が真なら先頭に `WrappedParam` を許す）。
pub(super) fn decorator_params(r: &mut Reader<'_>, wrapped: bool) -> Checked<DecoratorParams> {
    let mut found = DecoratorParams {
        wrapped: None,
        params: Vec::new(),
        rest: None,
    };
    r.expect("(")?;
    let mut first = true;
    while !r.is(")") {
        if !first {
            r.expect(",")?;
        }
        let rest = r.eat("...")?;
        let name = r.ident()?.clone();
        r.expect(":")?;
        if wrapped && first && !rest && r.is("fn") {
            r.bump()?;
            found.wrapped = Some(name);
        } else {
            let param = DecoratorParam {
                name,
                type_: param_type(r, rest)?,
            };
            if rest {
                found.rest = Some(param);
                break;
            }
            found.params.push(param);
        }
        first = false;
    }
    r.expect(")")?;
    Ok(found)
}

pub(super) fn target(r: &mut Reader<'_>) -> Checked<KindRef> {
    if r.is("case") {
        return Ok(KindRef::Case(case_kind(r, CaseTypeAt::Plain)?.0));
    }
    let targets = [
        "op",
        "field",
        "state",
        "exception",
        "scalar",
        "model",
        "union",
        "effect",
        "read",
        "classify",
        "decorator",
        "param",
        "ambient",
        "call",
    ];
    if !targets.contains(&r.peek().text.as_str()) {
        return Err(r.fail("付ける先の種類"));
    }
    let word = r.bump()?.clone();
    if matches!(word.text.as_str(), "read" | "effect") && r.is("fn") {
        return Ok(KindRef::Function(word, r.bump()?.clone()));
    }
    Ok(KindRef::Word(word))
}

/// デコレータ宣言の修飾と核の印と、`@deprecated(…)` の文字列（各印は一度まで、別名形不可、`@entry` は `decorator fn` のみ、
/// `@external` 不可）。
pub(super) fn decorator_modifiers(
    chunk: &Chunk,
    form: DecoratorForm,
) -> Checked<(Modifiers, Vec<Token>, Option<Token>)> {
    let mut r = Reader::new(&chunk.modifiers);
    let doc = if r.kind() == Lexeme::DocComment {
        Some(r.bump()?.clone())
    } else {
        None
    };
    let mut decorators = Vec::new();
    let mut marks: Vec<Token> = Vec::new();
    let mut deprecated = None;
    while r.is("@") {
        let name = r.ahead(1);
        if name.text == "deprecated" {
            let twice = marks.iter().any(|mark| mark.text == name.text);
            if form == DecoratorForm::Alias || twice {
                return Err(r.fail("この宣言に書ける核の印を、一度ずつ"));
            }
            if r.ahead(2).text != "(" {
                return Err(r.fail("理由の文字列を書いた @deprecated(\"…\")"));
            }
            marks.push(name.clone());
            r.bump()?;
            r.bump()?;
            r.expect("(")?;
            deprecated = Some(r.expect_kind(&[Lexeme::Str], "理由の文字列")?.clone());
            r.expect(")")?;
        } else if CORE_MARKS.contains(&name.text.as_str()) {
            let allowed = match form {
                DecoratorForm::Function => true,
                DecoratorForm::Targets => name.text != "entry",
                DecoratorForm::Alias => false,
            };
            let twice = marks.iter().any(|mark| mark.text == name.text);
            if !allowed || twice || r.ahead(2).text == "(" {
                return Err(r.fail("この宣言に書ける、引数のない核の印を、一度ずつ"));
            }
            marks.push(name.clone());
            r.bump()?;
            r.bump()?;
        } else if !marks.is_empty() {
            return Err(r.fail("核の印か、export か、decorator"));
        } else if name.text == "external" {
            return Err(r.fail("節 outer throws（@external は、書けない）"));
        } else {
            decorators.push(decorator(&mut r)?);
        }
    }
    let exported = if r.is("export") {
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
    Ok((modifiers, marks, deprecated))
}

/// 並びを外した要素の先頭字句で順序違反を作る。
pub(super) fn misplaced(expected: &str, element: &Chunk) -> Failure {
    out_of_sequence(expected, first_token(element))
}
