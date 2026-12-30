//! 字句の順序検証と構文木の構築。
//!
//! 字句自体の誤り（[`Failure::Lexical`]・[`Failure::Range`]）は順序違反（[`Failure::Order`]）より優先する。

mod mark;
mod names;
mod param_type;

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    AliasDecorator, AnyType, Arg, ArgField, ArgList, ArgRecord, ArgValue, BuiltinEffect, CaseKind,
    CaseTyping, CatchesClause, ClassifySubject, Clause, Decorator, DecoratorDecl, DecoratorParam,
    EffectTarget, EffectType, ExceptionTyping, FnDecorator, FnType, ForDecorator, KindRef,
    Modifiers, ParamType, ShapedType, ThrowsClause, Transition, TypeExpr, TypeOrKeyword,
    TypePrefix, ValueTyping,
};
use crate::cursor::{Cursor, Step};
use crate::generated::Token;
use crate::lexeme::{elements, is_qualified_name, is_reserved, lexeme, out_of_range, Lexeme};
use crate::ranges::{first_token, model_member, Chunk, ModelMember};

use mark::*;
use names::*;
use param_type::*;

/// ファイルパス・メッセージ付与前の構文誤り。
#[derive(Debug, Clone)]
pub(crate) enum Failure {
    Order { expected: String, found: Token },
    Lexical(Token),
    Range(Token),
}

/// `first` の先頭から `last` の末尾までの範囲（ANALYZER_REQ8）。
pub(crate) fn span(first: &Token, last: &Token) -> Range {
    Range {
        start: first.range.start.clone(),
        end: last.range.end.clone(),
    }
}

pub(crate) type Checked<T = ()> = Result<T, Failure>;

pub(crate) fn lexical(token: &Token) -> Checked {
    if lexeme(&token.text) == Lexeme::Unreadable {
        return Err(Failure::Lexical(token.clone()));
    }
    if out_of_range(&token.text) {
        return Err(Failure::Range(token.clone()));
    }
    Ok(())
}

/// 順序違反。`found` 自体に字句誤りがあればそちらを優先する。
pub(crate) fn out_of_order(expected: &str, found: &Token) -> Failure {
    lexical(found)
        .err()
        .unwrap_or_else(|| out_of_sequence(expected, found))
}

/// 順序違反。`found` 自体の字句誤りは見ない。
pub(crate) fn out_of_sequence(expected: &str, found: &Token) -> Failure {
    Failure::Order {
        expected: expected.to_string(),
        found: found.clone(),
    }
}

/// 字句列の読み取り位置。末尾では終端字句（[`Cursor::end`]）を返す。
pub(crate) struct Reader<'a> {
    base: &'a Cursor,
    all: &'a [Token],
    rest: &'a [Token],
    end: &'a Token,
}

/// `(` と対の `)` の内側と `)` の後ろの位置を返す（`(`・`)` 自体の誤りは見ない）。
pub(crate) fn enclosed(at: &Cursor) -> Checked<(Cursor, Cursor)> {
    let rest = at.rest();
    let first = rest.first().unwrap_or(at.end());
    if first.text != "(" {
        return Err(out_of_sequence("(", first));
    }
    let mut depth = 0;
    for (index, token) in rest.iter().enumerate() {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Ok((at.part(1, index), at.skip(index + 1)));
        }
    }
    Err(out_of_sequence(")", at.end()))
}

/// 丸括弧外の `,` で区切った要素群（各要素の終端は後続の `,` または全体の終端）。
pub(crate) fn separated(at: &Cursor) -> Vec<Cursor> {
    let rest = at.rest();
    let mut items = Vec::new();
    if rest.is_empty() {
        return items;
    }
    let mut depth = 0usize;
    let mut from = 0;
    for (index, token) in rest.iter().enumerate() {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                items.push(at.part(from, index));
                from = index + 1;
            }
            _ => {}
        }
    }
    items.push(at.skip(from));
    items
}

pub(crate) fn type_expr(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let mark = r.mark();
    let prefix = type_prefix(r)?;
    let suffixes = type_suffixes(r)?.into_iter().cloned().collect();
    let cases = on_cases(r)?;
    Ok(TypeExpr {
        range: r.since(&mark),
        prefix,
        suffixes,
        cases,
    })
}

pub(crate) fn return_type(r: &mut Reader<'_>) -> Checked<TypeOrKeyword> {
    if r.is("void") || r.is("never") {
        Ok(TypeOrKeyword::Keyword(r.bump()?.clone()))
    } else {
        Ok(TypeOrKeyword::Typed(type_expr(r)?))
    }
}

/// デコレータ適用（核の印や `@extern` はここでは順序違反）。
pub(crate) fn decorator(r: &mut Reader<'_>) -> Checked<Decorator> {
    let mark = r.mark();
    r.expect("@")?;
    if CORE_MARKS.contains(&r.peek().text.as_str()) || r.is("deprecated") {
        return Err(r.fail("デコレータの名前（核の印は、デコレータの宣言の前にだけ書ける）"));
    }
    if r.is("extern") {
        return Err(r.fail("デコレータの名前（核の印 @extern は、op の宣言の前にだけ書ける）"));
    }
    let name = decorator_ref(r)?.clone();
    let args = if r.is("(") { args(r)? } else { Vec::new() };
    Ok(Decorator {
        name,
        args,
        range: r.since(&mark),
    })
}

pub(crate) fn decorators(r: &mut Reader<'_>) -> Checked<Vec<Decorator>> {
    let mut found = Vec::new();
    while r.is("@") {
        found.push(decorator(r)?);
    }
    Ok(found)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClauseAt {
    Op,
    ImplicitFn,
    /// デコレータ宣言の節（`outer throws`・`catches`・`implicit calls` を許す）。
    Decorator,
}

/// op の関数型（戻り値または節が 1 つ以上必要）。
pub(crate) fn op_type(r: &mut Reader<'_>, at: ClauseAt) -> Checked<FnType> {
    let (returns, first) = match clause(r, at)? {
        Some(first) => (None, Some(first)),
        None => (Some(return_type(r)?), None),
    };
    let mut found: Vec<Clause> = first.into_iter().collect();
    found.extend(clauses(r, at)?);
    Ok(FnType {
        returns,
        clauses: found,
    })
}

pub(crate) fn effect_type(at: &Cursor) -> Checked<EffectType> {
    let mut r = Reader::new(at);
    let returns = if r.is("throws") || r.is("effects") {
        None
    } else {
        Some(return_type(&mut r)?)
    };
    let throws = if r.eat("throws")? {
        names(&mut r)?
    } else {
        Vec::new()
    };
    r.expect("effects")?;
    let target = Some(effect_target(&mut r)?);
    r.done()?;
    Ok(EffectType {
        returns,
        throws,
        target,
    })
}

/// `implicit effect fn` の型（`:`・戻り値・`throws` は省略可、宛先は不可）。
pub(crate) fn implicit_effect_type(at: &Cursor) -> Checked<EffectType> {
    let mut r = Reader::new(at);
    let mut returns = None;
    let mut throws = Vec::new();
    if r.eat(":")? {
        if !r.is("throws") {
            returns = Some(return_type(&mut r)?);
        }
        if r.eat("throws")? {
            throws = names(&mut r)?;
        }
    }
    r.done()?;
    Ok(EffectType {
        returns,
        throws,
        target: None,
    })
}

pub(crate) fn classify_subject(at: &Cursor) -> Checked<ClassifySubject> {
    let mut r = Reader::new(at);
    r.expect("of")?;
    let subject = if r.is("never") {
        ClassifySubject::Never(r.bump()?.clone())
    } else if r.is("any") {
        let any = r.bump()?.clone();
        r.expect("exception")?;
        ClassifySubject::AnyException(any)
    } else {
        let mut types = Vec::new();
        r.list(|r| {
            types.push(type_expr(r)?);
            Ok(())
        })?;
        ClassifySubject::Types(types)
    };
    r.expect("{")?;
    r.done()?;
    Ok(subject)
}

pub(crate) fn case_typings(at: &Cursor) -> Checked<Vec<CaseTyping>> {
    let mut r = Reader::new(at);
    let mut found = Vec::new();
    if r.eat(":")? {
        r.list(|r| {
            found.push(case_typing(r)?);
            Ok(())
        })?;
    }
    r.done()?;
    Ok(found)
}

/// デコレータ宣言の頭（`body` は未読）。名前直前が `fn` なら関数形、直後が `=` なら別名形、それ以外は `for` 形。
#[allow(clippy::too_many_lines)]
pub(crate) fn decorator_head(chunk: &Chunk, named: &Step) -> Checked<DecoratorDecl> {
    let head = chunk.head.rest();
    let before = head
        .len()
        .checked_sub(named.next.rest().len() + 2)
        .and_then(|at| head.get(at));
    let mut r = Reader::new(&named.next);
    let form = if before.is_some_and(|token| token.text == "fn") {
        DecoratorForm::Function
    } else if r.is("=") {
        DecoratorForm::Alias
    } else {
        DecoratorForm::Targets
    };
    let (modifiers, marks, deprecated) = decorator_modifiers(chunk, form)?;
    let implicit = head
        .first()
        .filter(|token| token.text == "implicit")
        .cloned();
    if let Some(implicit) = &implicit {
        if form != DecoratorForm::Function {
            return Err(out_of_sequence(
                "decorator（implicit を付けられるのは、decorator fn の形だけ）",
                implicit,
            ));
        }
    }
    let name = named.token.clone();
    let tree = match form {
        DecoratorForm::Function => {
            let params = decorator_params(&mut r, true)?;
            let found = if r.eat(":")? {
                let found = clauses(&mut r, ClauseAt::Decorator)?;
                if found.is_empty() {
                    return Err(r.fail("節"));
                }
                found
            } else {
                Vec::new()
            };
            let tree = DecoratorDecl::Fn(FnDecorator {
                range: chunk.range.clone(),
                modifiers,
                marks,
                deprecated,
                implicit,
                name,
                wrapped: params.wrapped,
                params: params.params,
                rest: params.rest,
                clauses: found,
                body: None,
            });
            if r.eat("{")? {
                r.done()?;
                tail(chunk, &["}"])?;
                return Ok(tree);
            }
            tree
        }
        DecoratorForm::Targets => {
            let params = if r.is("(") {
                decorator_params(&mut r, false)?
            } else {
                DecoratorParams {
                    wrapped: None,
                    params: Vec::new(),
                    rest: None,
                }
            };
            r.expect("for")?;
            let first = r.peek();
            let mut targets = Vec::new();
            r.list(|r| {
                targets.push(target(r)?);
                Ok(())
            })?;
            // 付け先が `op` のみの形は不可。
            if targets.len() == 1 && first.text == "op" {
                return Err(out_of_order(
                    "op のほかの、付ける先（op だけに付けるデコレータは、decorator fn 名前(…) と書く）",
                    first,
                ));
            }
            // `for` 形が持てる節は `implicit calls` のみ。
            let mut found = Vec::new();
            if r.eat(":")? {
                while r.is("implicit") && r.ahead(1).text == "calls" {
                    found.extend(clause(&mut r, ClauseAt::Decorator)?);
                }
                if found.is_empty() {
                    return Err(r.fail(
                        "implicit calls（for の形が持てる節は、implicit calls だけ。throws、catches、reads、effects の節と、本体を書けるのは、decorator fn だけ）",
                    ));
                }
            }
            DecoratorDecl::For(ForDecorator {
                range: chunk.range.clone(),
                modifiers,
                marks,
                deprecated,
                name,
                params: params.params,
                rest: params.rest,
                targets,
                clauses: found,
            })
        }
        DecoratorForm::Alias => {
            r.expect("=")?;
            let mark = r.mark();
            let target = Decorator {
                name: decorator_ref(&mut r)?.clone(),
                args: args(&mut r)?,
                range: r.since(&mark),
            };
            DecoratorDecl::Alias(AliasDecorator {
                range: chunk.range.clone(),
                modifiers,
                name,
                target,
            })
        }
    };
    r.done()?;
    tail(chunk, &[";"])?;
    Ok(tree)
}

/// model 本体の要素並び（`Field`・`Override` の並び、または `extends` なし model での `Index` 単体）。
pub(crate) fn member_sequence(owner: &Chunk) -> Checked {
    let is_index = |chunk: &Chunk| model_member(chunk) == ModelMember::Index;
    let head = owner.head.rest();
    let indexable = head.first().is_some_and(|token| token.text == "model")
        && head.iter().all(|token| token.text != "extends");
    if !indexable {
        return match owner.body.iter().find(|element| is_index(element)) {
            Some(element) => Err(misplaced(
                "フィールドか override（インデックスを書けるのは、extends のない model の宣言の本体だけ）",
                element,
            )),
            None => Ok(()),
        };
    }
    let first_is_index = owner.body.first().is_some_and(is_index);
    let offender = owner
        .body
        .iter()
        .skip(1)
        .find(|element| first_is_index || is_index(element));
    match offender {
        Some(element) if first_is_index => {
            Err(misplaced("インデックス一つだけの本体の終わり", element))
        }
        Some(element) => Err(misplaced("フィールドか override", element)),
        None => Ok(()),
    }
}
