//! 式の型を、短い文字列にする補助。

use super::*;

/// 値の中の `??` の型を、書いた順に。
pub(super) fn coalesced(atom: &Atom, found: &mut Vec<String>) {
    match atom {
        Atom::Coalesce(atom) => {
            found.push(format!("?? {}", type_said(&atom.type_)));
            coalesced(&atom.value, found);
            coalesced(&atom.fallback, found);
        }
        Atom::Record(atom) => atom
            .fields
            .iter()
            .for_each(|field| coalesced(&field.value, found)),
        Atom::List(atom) => atom
            .items
            .iter()
            .for_each(|item| coalesced(&item.value, found)),
        _ => {}
    }
}

pub(super) fn typed_call(call: &Call, found: &mut Vec<String>) {
    call.args
        .iter()
        .for_each(|arg| coalesced(&arg.value, found));
}

pub(super) fn typed_match(matched: &Match, found: &mut Vec<String>) {
    if let MatchSubject::Value(subject) = &matched.subject {
        coalesced(&subject.atom, found);
    }
    for arm in &matched.arms {
        let narrowed = arm.narrowed.iter().map(|narrowing| match &narrowing.state {
            Some(state) => format!("{state}: {}", type_said(&narrowing.type_)),
            None => type_said(&narrowing.type_),
        });
        let narrowed: Vec<String> = narrowed.collect();
        found.push(
            format!("{} => {}", arm.cases.join(","), narrowed.join(", "))
                .trim_end()
                .to_string(),
        );
        match &arm.body {
            ArmBody::Call(body) => typed_call(&body.call, found),
            ArmBody::Atom(body) => coalesced(&body.atom, found),
            ArmBody::None(_) => {}
            ArmBody::Throw(body) => body
                .args
                .iter()
                .for_each(|arg| coalesced(&arg.value, found)),
            ArmBody::Block(body) => {
                typed_statements(&body.statements, found);
                if let Some(value) = &body.value {
                    typed_expr(value, found);
                }
            }
        }
    }
}

pub(super) fn typed_expr(expr: &Expr, found: &mut Vec<String>) {
    match expr {
        Expr::Call(expr) => typed_call(&expr.call, found),
        Expr::Match(expr) => typed_match(&expr.match_, found),
        Expr::Atom(expr) => coalesced(&expr.atom, found),
    }
}

pub(super) fn typed_statements(statements: &[Statement], found: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                found.push(match &statement.type_ {
                    Some(type_) => format!("val {}: {}", statement.name, type_said(type_)),
                    None => format!("val {}", statement.name),
                });
                if let Some(expr) = &statement.expr {
                    typed_expr(expr, found);
                }
            }
            Statement::Assign(statement) => typed_expr(&statement.expr, found),
            Statement::Collect(statement) => typed_expr(&statement.expr, found),
            Statement::Return(statement) => typed_expr(&statement.expr, found),
            Statement::Call(statement) => typed_call(&statement.call, found),
            Statement::Match(statement) => typed_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                statement
                    .arms
                    .iter()
                    .for_each(|arm| typed_statements(&arm.statements, found));
            }
            Statement::For(statement) => {
                found.push(format!(
                    "for {}: {}",
                    statement.var,
                    type_said(&statement.var_type)
                ));
                coalesced(&statement.of, found);
                typed_statements(&statement.body, found);
            }
            Statement::Try(statement) => {
                typed_statements(&statement.body, found);
                typed_statements(&statement.catch.body, found);
            }
            Statement::Throw(statement) => {
                statement
                    .throw
                    .args
                    .iter()
                    .for_each(|arg| coalesced(&arg.value, found));
            }
        }
    }
}

/// 型で決まる項目（`Requirement.ANALYZER_REQ66`）の、短い書き方を、書いた順に: `val 名前: 型`（型を持たなければ、`val 名前`）、
/// `for 変数: 型`、`?? 型`、`ケース => アームの narrowed`。
pub(super) fn typings_in(statements: &[Statement]) -> Vec<String> {
    let mut found = Vec::new();
    typed_statements(statements, &mut found);
    found
}

/// 入るアームの、短い書き方。
pub(super) fn arm_said(at: &str, arm: &Option<ArmRef>, found: &mut Vec<String>) {
    if let Some(arm) = arm {
        found.push(format!("{at} -> {}.{}", arm.union, arm.arm));
    }
}
