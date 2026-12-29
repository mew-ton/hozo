//! classify の宣言の IR（ANALYZER_REQ43）と、対象と、ケースの判定（ANALYZER_REQ44〜ANALYZER_REQ48、ANALYZER_REQ50、ANALYZER_REQ51）。

mod classify_of;
mod head;
mod subjects;

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    CaseTyping, Classify, ClassifyCase, ClassifySubject, CoreName, DecidedBy, Decl,
    ExceptionSubject, Literal, NarrowBy, NeverType, OpSubject, RefType, StatesSubject, Type,
    TypeSubject,
};

use crate::ambient::hozo::analyzer::{
    self as tree, ClassifyDecl, OpDecl, Tree, TypeExpr, TypeOrKeyword, TypePrefix, ValueTyping,
};
use crate::applied::{applied, applied_to_case, Classified};
use crate::built::{
    first_token, fqn, lowered, missing, ordered, same, span, state, state_of, target, written,
    Written, MISSING_STATE, MISSING_TYPE,
};
use crate::docs::described;
use crate::generated::{ParseError, Rule, Token, ValidCaseTypesCalls};
use crate::headed::{Entry, Sort};
use crate::message::error;
use crate::names::Names;
use crate::ops::op_of;
use crate::resolve::{bare, Lookup, Place};
use crate::unions::{arm_types, Opened, MISSING_EXCEPTION};
use hozo_common::generated::Range;
use hozo_runtime::Error;

use classify_of::*;
use head::*;

/// 代わりを含む型は、どの型とも、等しいとしない。
pub(crate) fn equal(left: &Type, right: &Type) -> bool {
    !missing(left) && !missing(right) && same(left, right)
}

/// classify の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let subjects = Subjects::new(names);
    written(names, classify_of)
        .iter()
        .map(|written| {
            let classify = subjects.classify(written);
            (written.order, written.namespace, Decl::Classify(classify))
        })
        .collect()
}

/// ANALYZER_REQ44
pub(crate) fn valid_classify_subjects(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let exprs = subjects(written.decl);
        let many = exprs.len() > 1;
        let mut seen = HashSet::new();
        for expr in exprs {
            if bare(expr) && !settled(names, expr, written.namespace) {
                continue;
            }
            let state = tables.pointed(expr, written.namespace, Sort::State);
            let reason = match state {
                Some(entry) if entry.namespace != written.namespace => {
                    Some("別の名前空間の state は、対象にできない")
                }
                Some(entry) if !seen.insert(fqn(&entry.namespace, &entry.name.text)) => {
                    Some("同じ state を、二度、対象に書いている")
                }
                Some(_) => None,
                None if many => Some("対象を、二つ以上並べられるのは、state だけ"),
                None if tables
                    .pointed(expr, written.namespace, Sort::States)
                    .is_some() =>
                {
                    Some("状態の分類は、対象にできない")
                }
                None => None,
            };
            if let Some(reason) = reason {
                let message = format!("classify {} の対象: {reason}", written.decl.name.text);
                let at = first_token(expr).clone();
                found.push((
                    written.order,
                    error(Rule::ClsReq3, written.file, at, message),
                ));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ45
pub(crate) fn valid_op_subjects(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let [expr] = subjects(written.decl) else {
            continue;
        };
        let Some(entry) = tables.pointed(expr, written.namespace, Sort::Op) else {
            continue;
        };
        let op = fqn(&entry.namespace, &entry.name.text);
        if tables.valued(&op) {
            continue;
        }
        let message = format!(
            "classify {} の対象の fn {op} は、値を返さない。対象にできるのは、値を返す fn",
            written.decl.name.text
        );
        let at = first_token(expr).clone();
        found.push((
            written.order,
            error(Rule::ClsReq4, written.file, at, message),
        ));
    }
    ordered(found)
}

/// ANALYZER_REQ46
pub(crate) fn valid_case_subjects(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        if subjects(written.decl).is_empty() {
            continue;
        }
        let namespace = written.namespace;
        let (subject, _) = tables.subject(&written.decl.subject, namespace);
        let broken = match &subject {
            ClassifySubject::Type(of) => missing(&of.type_),
            ClassifySubject::States(of) => of.states.iter().any(|state| state == MISSING_STATE),
            _ => false,
        };
        if broken {
            continue;
        }
        for case in &written.decl.cases {
            let mut seen = HashSet::new();
            for typing in &case.typings {
                let tree::CaseTyping::Value(typing) = typing else {
                    continue;
                };
                let expr = &typing.subject;
                if !settled(names, expr, namespace) {
                    continue;
                }
                // 同じ対象を見分ける鍵。state でない対象は、どの `X` も、同じ鍵
                let key = match &subject {
                    ClassifySubject::Type(of) => {
                        let written = lowered(names, expr, namespace, Place::Type, MISSING_TYPE);
                        same(&written, &of.type_).then(String::new)
                    }
                    ClassifySubject::Op(of) => tables
                        .pointed(expr, namespace, Sort::Op)
                        .map(|entry| fqn(&entry.namespace, &entry.name.text))
                        .filter(|op| op == &of.op)
                        .map(|_| String::new()),
                    ClassifySubject::States(of) => tables
                        .pointed(expr, namespace, Sort::State)
                        .map(|entry| fqn(&entry.namespace, &entry.name.text))
                        .filter(|state| of.states.contains(state)),
                    ClassifySubject::Exception(_) => continue,
                };
                let reason = match key {
                    None => "その classify の対象でない",
                    Some(key) => {
                        if seen.insert(key) {
                            continue;
                        }
                        "同じケースに、同じ対象を、二度書いている"
                    }
                };
                let message = format!(
                    "classify {} のケース {} の as の前: {reason}",
                    written.decl.name.text, case.name.text
                );
                let at = first_token(expr).clone();
                found.push((
                    written.order,
                    error(Rule::ClsReq5, written.file, at, message),
                ));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ47、ANALYZER_REQ48
pub(crate) fn valid_remainder_cases(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let exprs = subjects(written.decl);
        if exprs.is_empty() {
            continue;
        }
        let classify = tables.classify(&written);
        let types: Vec<Type> = match &classify.subject {
            ClassifySubject::Type(of) => vec![of.type_.clone()],
            ClassifySubject::Op(of) => vec![of.type_.clone()],
            ClassifySubject::States(_) => exprs
                .iter()
                .map(|expr| tables.stated(expr, written.namespace).1)
                .collect(),
            ClassifySubject::Exception(_) => continue,
        };
        let typings = || classify.cases.iter().flat_map(|case| &case.as_);
        // 代わりの型と、対象を分けられないリテラルの型は、その元の誤りの診断に任せる
        let unknown = types.iter().any(missing) || typings().any(|typing| missing(&typing.type_));
        let undivided = typings().any(|typing| {
            typing.by == NarrowBy::Predicate && matches!(typing.type_, Type::Literal(_))
        });
        if unknown || undivided {
            continue;
        }
        let rest = unremaining(&tables, &classify, &types[0], types.len() > 1);
        let absent = absent(&classify);
        let name = &written.decl.name.text;
        for case in &written.decl.cases {
            for typing in &case.typings {
                let tree::CaseTyping::Value(typing) = typing else {
                    continue;
                };
                let TypeOrKeyword::Keyword(word) = &typing.type_ else {
                    continue;
                };
                let (rule, message) = match (word.text.as_str(), rest) {
                    ("none", _) if !absent => (
                        Rule::ClsReq8,
                        format!(
                            "classify {name} のケース {} の as none: 書けるのは、対象の型が T? で、ほかのケースが、どれも T? as T の、値か op の分類",
                            case.name.text
                        ),
                    ),
                    ("else", Some(reason)) => (
                        Rule::ClsReq7,
                        format!(
                            "classify {name} のケース {} の as else: {reason}",
                            case.name.text
                        ),
                    ),
                    _ => continue,
                };
                found.push((
                    written.order,
                    error(rule, written.file, word.clone(), message),
                ));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ50、ANALYZER_REQ51
pub(crate) fn valid_case_types(
    calls: &dyn ValidCaseTypesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        if subjects(written.decl).is_empty() {
            continue;
        }
        let subject = match tables.classify(&written).subject {
            ClassifySubject::Type(of) => Some(of.type_),
            ClassifySubject::Op(of) => Some(of.type_),
            ClassifySubject::States(_) => None,
            ClassifySubject::Exception(_) => continue,
        };
        let name = &written.decl.name.text;
        for case in &written.decl.cases {
            for typing in &case.typings {
                let tree::CaseTyping::Value(typing) = typing else {
                    continue;
                };
                let TypeOrKeyword::Typed(expr) = &typing.type_ else {
                    continue;
                };
                let to = lowered(names, expr, written.namespace, Place::Type, MISSING_TYPE);
                let subject = match &subject {
                    Some(subject) => subject.clone(),
                    None => tables.stated(&typing.subject, written.namespace).1,
                };
                let (rule, message) = if !calls.subset(names, &to, &subject)? {
                    (
                        Rule::ClsReq6,
                        format!(
                            "classify {name} のケース {} の as の後ろの型が、対象の型の部分集合でない",
                            case.name.text
                        ),
                    )
                } else if matches!(to, Type::Literal(_))
                    && !missing(&subject)
                    && tables.narrowed(&subject, &to) == NarrowBy::Predicate
                {
                    (
                        Rule::ClsReq11,
                        format!(
                            "classify {name} のケース {} の as の後ろのリテラルの型: リテラルの型で分けられるのは、対象が boolean か、その値のアームを持つ union のときだけ",
                            case.name.text
                        ),
                    )
                } else {
                    continue;
                };
                found.push((
                    written.order,
                    error(rule, written.file, first_token(expr).clone(), message),
                ));
            }
        }
    }
    Ok(ordered(found))
}

/// ANALYZER_REQ90
pub(crate) fn valid_exception_cases(names: &Names) -> Vec<ParseError> {
    let opened = Opened::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let decl = written.decl;
        let name = &decl.name.text;
        let exceptional = matches!(decl.subject, tree::ClassifySubject::AnyException(_));
        let mut seen: HashSet<String> = HashSet::new();
        for case in &decl.cases {
            let typed: Vec<&tree::ExceptionTyping> = case
                .typings
                .iter()
                .filter_map(|typing| match typing {
                    tree::CaseTyping::Exception(typing) => Some(typing),
                    tree::CaseTyping::Value(_) => None,
                })
                .collect();
            if !exceptional {
                for typing in typed {
                    let mut end = typing.range.start.clone();
                    end.col += "any".len() as i64;
                    let any = Token {
                        text: "any".to_string(),
                        range: Range {
                            start: typing.range.start.clone(),
                            end,
                        },
                    };
                    let message = format!(
                        "classify {name} は、例外の分類（of any exception）でないので、ケース {} に any exception as … は書けない",
                        case.name.text
                    );
                    found.push(error(Rule::ClsReq10, written.file, any, message));
                }
                continue;
            }
            if typed.len() != 1 || typed.len() != case.typings.len() {
                let message = format!(
                    "classify {name} は、例外の分類（of any exception）なので、ケース {} は、any exception as … を、ちょうど一つだけ持つ",
                    case.name.text
                );
                found.push(error(
                    Rule::ClsReq10,
                    written.file,
                    case.name.clone(),
                    message,
                ));
                continue;
            }
            for exception in &typed[0].exceptions {
                let pointed: Vec<String> = opened
                    .exceptions(exception, written.namespace)
                    .into_iter()
                    .filter(|pointed| pointed != MISSING_EXCEPTION)
                    .collect();
                if pointed.iter().any(|pointed| seen.contains(pointed)) {
                    let message = format!(
                        "classify {name} のケース {}: {} の指す例外は、前に書いた名前も指す（同じ例外は、二つの名前に書けない）",
                        case.name.text, exception.text
                    );
                    found.push(error(
                        Rule::ClsReq10,
                        written.file,
                        exception.clone(),
                        message,
                    ));
                }
                seen.extend(pointed);
            }
        }
    }
    found
}

/// ANALYZER_REQ105
pub(crate) fn valid_disjoint_cases(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let classify = tables.classify(&written);
        if classify.decided_by != DecidedBy::Type {
            continue;
        }
        let name = &written.decl.name.text;
        // 直前に書いた、「値がある」ケースと、値を細かく分けるケースの名前
        let (mut present, mut divided) = (None, None);
        for (case, built) in written.decl.cases.iter().zip(&classify.cases) {
            let typed = case.typings.iter().filter_map(|typing| match typing {
                tree::CaseTyping::Value(typing) => Some(&typing.type_),
                tree::CaseTyping::Exception(_) => None,
            });
            for (type_, typing) in typed.zip(&built.as_) {
                let TypeOrKeyword::Typed(expr) = type_ else {
                    continue;
                };
                let other = match typing.by {
                    NarrowBy::Presence => {
                        present = Some(&case.name.text);
                        divided
                    }
                    _ => {
                        divided = Some(&case.name.text);
                        present
                    }
                };
                let Some(other) = other else {
                    continue;
                };
                let message = format!(
                    "classify {name} のケース {} は、前に書いたケース {other} と、共通の値を持つ。型で決まる分類では、どの値も、当たるケースは一つまで。残りの値を受けるなら as else と書く",
                    case.name.text
                );
                let at = first_token(expr).clone();
                let error = error(Rule::ClsReq12, written.file, at, message);
                found.push((written.order, error));
            }
        }
    }
    ordered(found)
}
