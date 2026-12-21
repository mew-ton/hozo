//! 段 `decorated`: デコレータの宣言一つを単位に、節と本体を確かめる。

use std::collections::{BTreeSet, HashSet};

use hozo_ir::generated::{
    ArmBody, AssignStmt, CollectStmt, Decl, Decorator, Expr, MatchArm, Program, RelationKind, Span,
    Statement, ThrowsClause, ValStmt,
};
use hozo_runtime::Error;

use crate::error;
use crate::generated::{DecoratedCalls, LintError, Rule};

/// 名前空間の順、その中は宣言の順に、デコレータの宣言ごとに、判定を呼ぶ（LINT_REQ3）。
pub(crate) fn decorated(
    calls: &dyn DecoratedCalls,
    program: &Program,
) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            let Decl::Decorator(unit) = decl else {
                continue;
            };
            errors.extend(calls.valid_net_throws(program, unit)?);
            errors.extend(calls.valid_no_return(program, unit)?);
            errors.extend(calls.valid_body_clauses(program, unit)?);
            errors.extend(calls.valid_hint(program, unit)?);
            errors.extend(calls.valid_decorator_throws_once(program, unit)?);
            errors.extend(calls.valid_decorator_relation_kind(program, unit)?);
        }
    }
    Ok(errors)
}

/// DEC_REQ6: `catches` と `throws` の両方にある例外。宣言ごとに一つ。
pub(crate) fn cancelled(unit: &Decorator) -> Vec<LintError> {
    let caught: HashSet<&str> = unit
        .catches
        .iter()
        .flat_map(|clause| &clause.exceptions)
        .map(String::as_str)
        .collect();
    let same: BTreeSet<&str> = unit
        .throws
        .iter()
        .flat_map(|clause| &clause.exceptions)
        .map(String::as_str)
        .filter(|exception| caught.contains(exception))
        .collect();
    if same.is_empty() {
        return Vec::new();
    }
    let same: Vec<&str> = same.into_iter().collect();
    let message = format!(
        "デコレータ {} は、{} を受けて、投げ直すので、差し引きがゼロになる",
        unit.name,
        same.join("、")
    );
    vec![error(Rule::DecReq6, &unit.span, message)]
}

/// DEC_REQ17: 本体の `return`。位置は、その文。
pub(crate) fn returned(unit: &Decorator) -> Vec<LintError> {
    let mut found = Vec::new();
    if let Some(body) = &unit.body {
        returns(&body.statements, &mut found);
    }
    found
        .into_iter()
        .map(|span| {
            let message = format!(
                "デコレータ {} の本体に、return は書けない。包んだ op の結果が、そのまま、呼び元に返る",
                unit.name
            );
            error(Rule::DecReq17, span, message)
        })
        .collect()
}

/// 文の並びの中の `return` の位置（書いた順）。
fn returns<'a>(statements: &'a [Statement], found: &mut Vec<&'a Span>) {
    for statement in statements {
        match statement {
            Statement::Return(returned) => found.push(&returned.span),
            Statement::Match(matched) => arm_returns(&matched.match_.arms, found),
            Statement::Val(ValStmt {
                expr: Some(Expr::Match(matched)),
                ..
            })
            | Statement::Assign(AssignStmt {
                expr: Expr::Match(matched),
                ..
            })
            | Statement::Collect(CollectStmt {
                expr: Expr::Match(matched),
                ..
            }) => arm_returns(&matched.match_.arms, found),
            Statement::Val(_) | Statement::Assign(_) | Statement::Collect(_) => {}
            Statement::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    returns(&arm.statements, found);
                }
            }
            Statement::For(looped) => returns(&looped.body, found),
            Statement::Try(tried) => {
                returns(&tried.body, found);
                returns(&tried.catch.body, found);
            }
            Statement::Call(_) | Statement::Throw(_) => {}
        }
    }
}

/// `match` のアームのブロックの中の `return`。
fn arm_returns<'a>(arms: &'a [MatchArm], found: &mut Vec<&'a Span>) {
    for arm in arms {
        if let ArmBody::Block(block) = &arm.body {
            returns(&block.statements, found);
        }
    }
}

/// DEC_REQ18: 本体のあるデコレータの、`catches` の節。宣言ごとに一つ。
pub(crate) fn caught_with_body(unit: &Decorator) -> Vec<LintError> {
    if unit.body.is_none() || unit.catches.is_empty() {
        return Vec::new();
    }
    let message = format!(
        "本体のあるデコレータ {} に、catches の節は書けない。例外を受けるデコレータは、本体を持たない形で宣言する",
        unit.name
    );
    vec![error(Rule::DecReq18, &unit.span, message)]
}

/// DEC_REQ22: 振る舞いを言う節か、本体か、`@entry` を持つ宣言の `@hint`。宣言ごとに一つ。
pub(crate) fn hinted(unit: &Decorator) -> Vec<LintError> {
    if !unit.hint {
        return Vec::new();
    }
    let why = [
        (!unit.throws.is_empty(), "throws"),
        (!unit.outer_throws.is_empty(), "outer throws"),
        (!unit.catches.is_empty(), "catches"),
        (!unit.reads.is_empty(), "reads"),
        (!unit.effects.is_empty(), "effects"),
        (!unit.implicit_calls.is_empty(), "implicit calls"),
        (unit.body.is_some(), "本体"),
        (unit.entry, "@entry"),
    ];
    let why: Vec<&str> = why
        .iter()
        .filter(|(has, _)| *has)
        .map(|(_, what)| *what)
        .collect();
    if why.is_empty() {
        return Vec::new();
    }
    let message = format!(
        "デコレータ {} は、{} を持つので、@hint は付けられない",
        unit.name,
        why.join("、")
    );
    vec![error(Rule::DecReq22, &unit.span, message)]
}

/// REL_REQ1: `throws` の節と、`outer throws` の節の、それぞれで、二度目からの例外。
pub(crate) fn thrown_twice(unit: &Decorator) -> Vec<LintError> {
    [
        ("throws", &unit.throws),
        ("outer throws", &unit.outer_throws),
    ]
    .into_iter()
    .flat_map(|(clause, clauses)| twice(unit, clause, clauses))
    .collect()
}

/// 節の並び `clauses` の、二度目からの例外。
fn twice(unit: &Decorator, clause: &str, clauses: &[ThrowsClause]) -> Vec<LintError> {
    let mut seen = HashSet::new();
    let exceptions = clauses.iter().flat_map(|each| &each.exceptions);
    exceptions
        .filter(|exception| !seen.insert(exception.as_str()))
        .map(|exception| {
            let message = format!(
                "デコレータ {} の {clause} に、例外 {exception} が二度ある",
                unit.name
            );
            error(Rule::RelReq1, &unit.span, message)
        })
        .collect()
}

/// REL_REQ4: `prevents` と `keeps` の両方を持つ節。節ごとに一つ。
pub(crate) fn mixed_relations(unit: &Decorator) -> Vec<LintError> {
    unit.throws
        .iter()
        .chain(&unit.outer_throws)
        .filter(|clause| {
            let has = |kind: RelationKind| clause.relations.iter().any(|each| each.kind == kind);
            has(RelationKind::Prevents) && has(RelationKind::Keeps)
        })
        .map(|clause| {
            let message = format!(
                "デコレータ {} の、例外 {} の throws の節に、prevents と keeps の両方がある",
                unit.name,
                clause.exceptions.join("、")
            );
            error(Rule::RelReq4, &unit.span, message)
        })
        .collect()
}
