//! 段 `stated`: 状態、効果、`bind` の宣言一つを単位に、状態の形と操作、行の遷移の形、効果の例外、`bind` の状態の形を確かめる。

use std::collections::HashSet;

use hozo_ir::generated::{
    Bind, BuiltinTarget, Decl, Effect, EffectTarget, OpParam, Operation, Program, State,
    StateShape, Type,
};
use hozo_runtime::Error;

use crate::error;
use crate::find;
use crate::generated::{LintError, Rule, StatedCalls};

/// IR 生成が、ちょうど一つでない行の引数の代わりに置く名前。
const MISSING_PARAM: &str = "$missing:param";
/// IR 生成が、行の分類とケースに結びつかない `as` の、分類の代わりに置く名前。
const MISSING_CLASSIFY: &str = "$missing:classify";

/// 名前空間の順、その中は宣言の順に、状態と効果の宣言ごとに、判定を呼び、その後ろで、`bind` ごとに、判定を呼ぶ（LINT_REQ3）。
pub(crate) fn stated(calls: &dyn StatedCalls, program: &Program) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            match decl {
                Decl::State(unit) => errors.extend(calls.valid_element(program, unit)?),
                Decl::Effect(unit) => {
                    errors.extend(calls.valid_target_operation(program, unit)?);
                    errors.extend(calls.valid_row_form(program, unit)?);
                    errors.extend(calls.valid_effect_throws_once(program, unit)?);
                }
                _ => {}
            }
        }
    }
    for unit in &program.binds {
        errors.extend(calls.valid_bind_shape(program, unit)?);
    }
    Ok(errors)
}

/// STATE_REQ3: 並びの状態の、省略できる型の要素。
pub(crate) fn optional_element(unit: &State) -> Vec<LintError> {
    if !matches!(&unit.type_, Type::Array(many) if matches!(many.of, Type::Optional(_))) {
        return Vec::new();
    }
    let message = format!(
        "状態 {} は list で、要素の型を、省略できる型にできない（列は、値を持つ）",
        unit.name
    );
    vec![error(Rule::StateReq3, &unit.span, message)]
}

/// 効果の宛先の、組み込みの効果と、その状態。
fn written<'a>(program: &'a Program, unit: &'a Effect) -> Option<(&'a BuiltinTarget, &'a State)> {
    let EffectTarget::Builtin(target) = unit.target.as_ref()? else {
        return None;
    };
    Some((target, find::state(program, &target.state)?))
}

/// STATE_REQ1: `single` の状態への、`put` でない操作。
pub(crate) fn unshaped(program: &Program, unit: &Effect) -> Vec<LintError> {
    let Some((target, state)) = written(program, unit) else {
        return Vec::new();
    };
    if state.shape != StateShape::Single || target.operation == Operation::Put {
        return Vec::new();
    }
    let message = format!(
        "状態 {} は single で、{} は、できない（single にできるのは、put だけ）",
        state.name,
        find::operation(&target.operation)
    );
    vec![error(Rule::StateReq1, &unit.span, message)]
}

/// 分類 `classify` の、ない側のケースの名前。
fn absent<'a>(program: &'a Program, classify: &str) -> Option<&'a str> {
    match find::decl(program, classify)? {
        Decl::Classify(classify) => classify.absent.as_deref(),
        _ => None,
    }
}

/// 代わりを含む型か。
fn missing(type_: &Type) -> bool {
    match type_ {
        Type::Ref(named) => named.target.starts_with("$missing:"),
        Type::Optional(inner) => missing(&inner.of),
        Type::Array(inner) => missing(&inner.of),
        Type::Case(inner) => missing(&inner.of),
        _ => false,
    }
}

/// 行の引数（型が、状態の要素の型か、それを絞り込んだ型の、ただ一つの引数）の型が含む、ない側のケースと、その引数。
/// 要素の型が、代わりを含む状態は、行の引数を持たない。
fn absent_row<'a>(
    program: &'a Program,
    unit: &'a Effect,
    state: &State,
) -> Option<(&'a OpParam, &'a str)> {
    if missing(&state.element) {
        return None;
    }
    let mut rows = unit.params.iter().filter(|param| {
        param.type_ == state.element
            || matches!(&param.type_, Type::Case(narrowed) if narrowed.of == state.element)
    });
    let (Some(row), None) = (rows.next(), rows.next()) else {
        return None;
    };
    let Type::Case(narrowed) = &row.type_ else {
        return None;
    };
    let gone = absent(program, &narrowed.classify)?;
    let held = narrowed.cases.iter().any(|case| case == gone);
    held.then_some((row, gone))
}

/// STATE_REQ8: `put` と `delete` の行の引数を、ない側のケースに絞り込んだ型（位置は、その引数）と、操作に合わない行の遷移
/// （位置は、効果の宣言）。効果ごとに一つ。
pub(crate) fn misformed(program: &Program, unit: &Effect) -> Vec<LintError> {
    let Some((target, state)) = written(program, unit) else {
        return Vec::new();
    };
    let operation = find::operation(&target.operation);
    if target.operation != Operation::Post {
        if let Some((row, gone)) = absent_row(program, unit, state) {
            let message = format!(
                "効果 {} の行の引数 {} の型は、ない側のケース {gone} を含む（{operation} は、ある行を受け取る）",
                unit.name, row.name
            );
            return vec![error(Rule::StateReq8, &row.span, message)];
        }
    }
    let Some(row) = &unit.row else {
        return Vec::new();
    };
    if row.param == MISSING_PARAM || row.classify.as_deref() == Some(MISSING_CLASSIFY) {
        return Vec::new();
    }
    let gone = row
        .classify
        .as_deref()
        .and_then(|classify| absent(program, classify));
    let message = match (&target.operation, row.to.as_deref()) {
        (Operation::Post | Operation::Delete, None) => {
            format!("{operation} の as に、else は、書けない")
        }
        (Operation::Post | Operation::Put, Some(to)) if Some(to) == gone => {
            format!("{to} は、ない側のケースで、{operation} の後のケースには、書けない")
        }
        (Operation::Delete, Some(to)) if Some(to) != gone => {
            format!("delete の後のケースに書けるのは、ない側のケースだけで、{to} は、書けない")
        }
        _ => return Vec::new(),
    };
    let message = format!("効果 {} の行の遷移: {message}", unit.name);
    vec![error(Rule::StateReq8, &unit.span, message)]
}

/// REL_REQ1: `throws` の、二度目からの例外。
pub(crate) fn thrown_twice(unit: &Effect) -> Vec<LintError> {
    let mut seen = HashSet::new();
    unit.throws
        .iter()
        .filter(|exception| !seen.insert(exception.as_str()))
        .map(|exception| {
            let message = format!(
                "効果 {} の throws に、例外 {exception} が二度ある",
                unit.name
            );
            error(Rule::RelReq1, &unit.span, message)
        })
        .collect()
}

/// BIND_REQ6: `list` の状態の `bind`。
pub(crate) fn listed(program: &Program, unit: &Bind) -> Vec<LintError> {
    let list =
        find::state(program, &unit.state).is_some_and(|state| state.shape == StateShape::List);
    if !list {
        return Vec::new();
    }
    let message = format!(
        "bind に、list の状態 {} は、書けない（bind できるのは、single と nullable の状態だけ）",
        unit.state
    );
    vec![error(Rule::BindReq6, &unit.span, message)]
}
