//! 型を書けない位置の誤り（ANALYZER_REQ77、ANALYZER_REQ78）。

use std::collections::HashSet;

use hozo_ir::generated::{CoreName, Type};

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::{Tree, TypeExpr, TypeOrKeyword};
use crate::built::{first_token, fqn, lowered, ordered, scalars, written, MISSING_TYPE};
use crate::generated::{ParseError, Rule};
use crate::headed::Sort;
use crate::message::error;
use crate::names::Names;
use crate::resolve::{bare, Place};

/// 型の式と、それを写す位置。
type Placed<'a> = (&'a TypeExpr, Place);

/// 型の式を一つ書いた classify の、対象。
fn subject(decl: &tree::ClassifyDecl) -> Option<Placed<'_>> {
    let tree::ClassifySubject::Types(exprs) = &decl.subject else {
        return None;
    };
    let [only] = exprs.as_slice() else {
        return None;
    };
    let place = if bare(only) {
        Place::Subject
    } else {
        Place::Type
    };
    Some((only, place))
}

/// `unknown` か、それを中に持つ、省略できる型か。
fn unknown(type_: &Type) -> bool {
    match type_ {
        Type::Core(core) => core.name == CoreName::Unknown,
        Type::Optional(inner) => {
            matches!(&inner.of, Type::Core(core) if core.name == CoreName::Unknown)
        }
        _ => false,
    }
}

/// ANALYZER_REQ77
pub(crate) fn valid_known_types(names: &Names) -> Vec<ParseError> {
    let mut found = Vec::new();
    for written in written(names, Some) {
        let mut judged: Vec<(Placed<'_>, String)> = Vec::new();
        match written.decl {
            Tree::Scalar(decl) if decl.ambient.is_none() => {
                if let Some(base) = decl.base.as_ref().filter(|base| bare(base)) {
                    let message = format!("scalar {} の元に、unknown は書けない", decl.name.text);
                    judged.push(((base, Place::Type), message));
                }
            }
            Tree::Classify(decl) => {
                if let Some(placed) = subject(decl) {
                    let message =
                        format!("classify {} の対象に、unknown は書けない", decl.name.text);
                    judged.push((placed, message));
                }
            }
            Tree::Union(decl) => {
                for member in &decl.members {
                    if let Some(tree::ArmType::Typed(expr)) = &member.type_ {
                        let message = format!(
                            "union {} のアーム {} の型に、unknown は書けない",
                            decl.name.text, member.name.text
                        );
                        judged.push(((expr, Place::Type), message));
                    }
                }
            }
            _ => {}
        }
        for ((expr, place), message) in judged {
            if !unknown(&lowered(
                names,
                expr,
                written.namespace,
                place,
                MISSING_TYPE,
            )) {
                continue;
            }
            let at = first_token(expr).clone();
            let mistake = error(Rule::TypeReq20, written.file, at, message);
            found.push((written.order, mistake));
        }
    }
    ordered(found)
}

/// ambient の型を含む型か。`ambients` は、ambient の scalar の `name`。
fn opaque(ambients: &HashSet<String>, type_: &Type) -> bool {
    match type_ {
        Type::Ref(pointed) => ambients.contains(&pointed.target),
        Type::Optional(inner) => opaque(ambients, &inner.of),
        Type::Array(inner) => opaque(ambients, &inner.of),
        Type::Case(inner) => opaque(ambients, &inner.of),
        _ => false,
    }
}

fn members<'a>(members: &'a [tree::Member], found: &mut Vec<Placed<'a>>) {
    for member in members {
        match member {
            tree::Member::Field(field) => found.push((&field.type_, Place::Type)),
            tree::Member::Override(overridden) => {
                if let Some(TypeOrKeyword::Typed(expr)) = &overridden.type_ {
                    found.push((expr, Place::Type));
                }
            }
            tree::Member::Index(index) => found.push((&index.value, Place::Type)),
        }
    }
}

/// 宣言一つの、ambient の型を書けない位置の、型の式（書いた順）。
fn inspected(tree: &Tree) -> Vec<Placed<'_>> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(decl) => members(&decl.members, &mut found),
        Tree::State(decl) => found.push((&decl.type_, Place::Type)),
        Tree::Union(decl) => {
            for member in &decl.members {
                match &member.type_ {
                    None => {}
                    Some(tree::ArmType::Typed(expr)) => found.push((expr, Place::Type)),
                    Some(tree::ArmType::Inline(inline)) => members(&inline.members, &mut found),
                }
            }
        }
        Tree::Exception(decl) => {
            found.extend(decl.params.iter().map(|param| (&param.type_, Place::Type)));
        }
        Tree::Classify(decl) => found.extend(subject(decl)),
        _ => {}
    }
    found
}

/// ANALYZER_REQ78
pub(crate) fn valid_inspectable_types(names: &Names) -> Vec<ParseError> {
    let mut ambients = HashSet::new();
    let mut seen = HashSet::new();
    for scalar in scalars(names) {
        let name = fqn(scalar.namespace, &scalar.decl.name.text);
        let first = seen.insert(name.clone());
        if first && scalar.decl.ambient.is_some() && names.index().sort(&name) == Some(Sort::Scalar)
        {
            ambients.insert(name);
        }
    }
    let mut found = Vec::new();
    for written in written(names, Some) {
        for (expr, place) in inspected(written.decl) {
            let type_ = lowered(names, expr, written.namespace, place, MISSING_TYPE);
            if opaque(&ambients, &type_) {
                let message = "この位置に、ambient の型は書けない".to_string();
                let at = first_token(expr).clone();
                let mistake = error(Rule::TypeReq24, written.file, at, message);
                found.push((written.order, mistake));
            }
        }
    }
    ordered(found)
}
