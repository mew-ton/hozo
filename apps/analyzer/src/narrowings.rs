//! 絞り込んだ型の誤り（ANALYZER_REQ65）。

use hozo_ir::generated::{ClassifySubject, Decl, Type};
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree, TypeExpr, TypeOrKeyword, TypePrefix};
use crate::built::{
    case_classify, case_name, first_token, lowered, ordered, written, MISSING_TYPE,
};
use crate::classifies;
use crate::generated::{ParseError, Rule, ValidNarrowedTypesCalls};
use crate::message::error;
use crate::names::Names;
use crate::resolve::{val_types, Place};

/// `on` の付いた型の式と、それを書いた位置。
type Narrowed<'a> = (&'a TypeExpr, Place);

/// 型の式と、その中の型の式のうち、`on` の付いたもの。
fn placed<'a>(expr: &'a TypeExpr, place: Place, found: &mut Vec<Narrowed<'a>>) {
    if !expr.cases.is_empty() {
        found.push((expr, place));
    }
    if let TypePrefix::Shaped(shaped) = &expr.prefix {
        placed(&shaped.inner, place, found);
    }
}

fn narrowed<'a>(expr: &'a TypeExpr, found: &mut Vec<Narrowed<'a>>) {
    placed(expr, Place::Type, found);
}

fn returned<'a>(returns: Option<&'a TypeOrKeyword>, found: &mut Vec<Narrowed<'a>>) {
    if let Some(TypeOrKeyword::Typed(expr)) = returns {
        narrowed(expr, found);
    }
}

fn members<'a>(members: &'a [tree::Member], found: &mut Vec<Narrowed<'a>>) {
    for member in members {
        match member {
            tree::Member::Field(field) => narrowed(&field.type_, found),
            tree::Member::Override(overridden) => returned(overridden.type_.as_ref(), found),
            tree::Member::Index(index) => {
                narrowed(&index.key, found);
                narrowed(&index.value, found);
            }
        }
    }
}

fn params<'a>(params: &'a [tree::Param], found: &mut Vec<Narrowed<'a>>) {
    for param in params {
        narrowed(&param.type_, found);
    }
}

fn decorator_params<'a>(
    params: impl Iterator<Item = &'a tree::DecoratorParam>,
    found: &mut Vec<Narrowed<'a>>,
) {
    for param in params {
        if let tree::ParamType::Types(exprs) = &param.type_ {
            for expr in exprs {
                placed(expr, Place::ParamType, found);
            }
        }
    }
}

fn body<'a>(block: Option<&'a tree::Block>, found: &mut Vec<Narrowed<'a>>) {
    for expr in block.map(val_types).unwrap_or_default() {
        narrowed(expr, found);
    }
}

/// 宣言一つに書いた、`on` の付いた型の式。
fn written_in(tree: &Tree) -> Vec<Narrowed<'_>> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(decl) => members(&decl.members, &mut found),
        Tree::Scalar(decl) => {
            if let Some(base) = &decl.base {
                narrowed(base, &mut found);
            }
        }
        Tree::Union(decl) => {
            for member in &decl.members {
                match &member.type_ {
                    None => {}
                    Some(tree::ArmType::Typed(expr)) => narrowed(expr, &mut found),
                    Some(tree::ArmType::Inline(inline)) => members(&inline.members, &mut found),
                }
            }
        }
        Tree::State(decl) => narrowed(&decl.type_, &mut found),
        Tree::Ambient(decl) => narrowed(&decl.type_, &mut found),
        Tree::Op(decl) => {
            params(&decl.params, &mut found);
            if let Some(type_) = &decl.type_ {
                returned(type_.returns.as_ref(), &mut found);
            }
            body(decl.body.as_ref(), &mut found);
        }
        Tree::Read(decl) => {
            params(&decl.params, &mut found);
            returned(decl.type_.returns.as_ref(), &mut found);
        }
        Tree::Effect(decl) => {
            params(&decl.params, &mut found);
            returned(decl.type_.returns.as_ref(), &mut found);
        }
        Tree::Exception(decl) => {
            params(&decl.params, &mut found);
            if let Some(shape) = &decl.shape {
                narrowed(shape, &mut found);
            }
            body(decl.body.as_ref(), &mut found);
        }
        Tree::Classify(decl) => {
            if let tree::ClassifySubject::Types(exprs) = &decl.subject {
                for expr in exprs {
                    narrowed(expr, &mut found);
                }
            }
            for case in &decl.cases {
                for typing in &case.typings {
                    if let tree::CaseTyping::Value(typing) = typing {
                        returned(Some(&typing.type_), &mut found);
                    }
                }
            }
        }
        Tree::Decorator(DecoratorDecl::Fn(decl)) => {
            decorator_params(decl.params.iter().chain(&decl.rest), &mut found);
            body(decl.body.as_ref(), &mut found);
        }
        Tree::Decorator(DecoratorDecl::For(decl)) => {
            decorator_params(decl.params.iter().chain(&decl.rest), &mut found);
        }
        Tree::Decorator(DecoratorDecl::Alias(_)) | Tree::Bind(_) => {}
    }
    found
}

/// ANALYZER_REQ65
pub(crate) fn valid_narrowed_types(
    calls: &dyn ValidNarrowedTypesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let classifies = classifies::built(names);
    let declared = |name: &str| {
        classifies.iter().find_map(|(_, _, decl)| match decl {
            Decl::Classify(decl) if decl.name == name => Some(decl),
            _ => None,
        })
    };
    let mut found = Vec::new();
    for written in written(names, Some) {
        let mut mistakes = Vec::new();
        for (expr, place) in written_in(written.decl) {
            let pointed: Option<Vec<_>> = expr
                .cases
                .iter()
                .map(|case| {
                    let name = case_classify(names, case, written.namespace)?;
                    let classify = declared(&name)?;
                    let known = classify
                        .cases
                        .iter()
                        .any(|each| each.name == case_name(case));
                    known.then_some(classify)
                })
                .collect();
            let Some(pointed) = pointed else { continue };
            let first = pointed[0];
            let before = mistakes.len();
            for (at, case) in expr.cases.iter().enumerate() {
                let message = if pointed[at].name != first.name {
                    format!(
                        "絞り込んだ型のケース {} は、最初のケースの classify {} のケースでない",
                        case.text, first.name
                    )
                } else if (0..at).any(|before| {
                    pointed[before].name == first.name
                        && case_name(&expr.cases[before]) == case_name(case)
                }) {
                    format!("絞り込んだ型に、ケース {} が、二度ある", case_name(case))
                } else {
                    continue;
                };
                mistakes.push(error(Rule::TypeReq12, written.file, case.clone(), message));
            }
            if mistakes.len() > before {
                continue;
            }
            let subject = match &first.subject {
                ClassifySubject::Type(of) => &of.type_,
                ClassifySubject::Op(of) => &of.type_,
                ClassifySubject::States(_) | ClassifySubject::Exception(_) => continue,
            };
            let Type::Case(narrowed) = lowered(names, expr, written.namespace, place, MISSING_TYPE)
            else {
                continue;
            };
            if !calls.subset(names, &narrowed.of, subject)? {
                let message = format!(
                    "絞り込んだ型の、on の前の型が、classify {} の対象の型の部分集合でない",
                    first.name
                );
                let at = first_token(expr).clone();
                mistakes.push(error(Rule::TypeReq12, written.file, at, message));
            }
        }
        mistakes.sort_by_key(|mistake| {
            let start = &mistake.at.range.start;
            (start.line, start.col)
        });
        found.extend(mistakes.into_iter().map(|mistake| (written.order, mistake)));
    }
    Ok(ordered(found))
}
