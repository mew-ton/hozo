//! 段 `classified`: 分類の宣言一つを単位に、ケースを確かめる。

use std::collections::HashSet;

use hozo_ir::generated::{Classify, ClassifySubject, Decl, NarrowBy, Program, Type};
use hozo_runtime::Error;

use crate::error;
use crate::generated::{ClassifiedCalls, LintError, Rule};

/// 名前空間の順、その中は宣言の順に、分類の宣言ごとに、判定を呼ぶ（LINT_REQ3）。
pub(crate) fn classified(
    calls: &dyn ClassifiedCalls,
    program: &Program,
) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            let Decl::Classify(unit) = decl else {
                continue;
            };
            errors.extend(calls.valid_case_names(program, unit)?);
            errors.extend(calls.valid_case_count(program, unit)?);
            errors.extend(calls.valid_bare_cases(program, unit)?);
        }
    }
    Ok(errors)
}

/// CLS_REQ1: 二つ目からの、同じ名前のケースと、残りのケース（`as else`）と、ない側のケース（`as none`）。
pub(crate) fn repeated(unit: &Classify) -> Vec<LintError> {
    let mut names = HashSet::new();
    let mut rest = false;
    let mut absent = false;
    let mut errors = Vec::new();
    for case in &unit.cases {
        if !names.insert(case.name.as_str()) {
            let message = format!("classify {} のケース {} は、二度目", unit.name, case.name);
            errors.push(error(Rule::ClsReq1, &case.span, message));
        }
        for typing in &case.as_ {
            let seen = match typing.by {
                NarrowBy::Else => &mut rest,
                NarrowBy::None => &mut absent,
                _ => continue,
            };
            if std::mem::replace(seen, true) {
                let message = format!(
                    "classify {} のケース {}: 残りのケースと、ない側のケースは、それぞれ一つまで",
                    unit.name, case.name
                );
                errors.push(error(Rule::ClsReq1, &typing.span, message));
            }
        }
        if case.rest == Some(true) && std::mem::replace(&mut rest, true) {
            let message = format!(
                "classify {} のケース {}: 残りのケース（any exception as else）は、一つまで",
                unit.name, case.name
            );
            errors.push(error(Rule::ClsReq1, &case.span, message));
        }
    }
    errors
}

/// CLS_REQ2: ケースを一つも持たない分類。
pub(crate) fn empty(unit: &Classify) -> Vec<LintError> {
    if !unit.cases.is_empty() {
        return Vec::new();
    }
    let message = format!("classify {} は、ケースを一つも持たない", unit.name);
    vec![error(Rule::ClsReq2, &unit.span, message)]
}

/// CLS_REQ9: 対象のない分類（`of never`）の、`as` を持つケース。位置は、最初の `as`。
pub(crate) fn typed(unit: &Classify) -> Vec<LintError> {
    let ClassifySubject::Type(subject) = &unit.subject else {
        return Vec::new();
    };
    if !matches!(subject.type_, Type::Never(_)) {
        return Vec::new();
    }
    let typed = unit.cases.iter().filter_map(|case| {
        let first = case.as_.first()?;
        let message = format!(
            "classify {} は、対象がない（of never）ので、ケース {} に as は書けない",
            unit.name, case.name
        );
        Some(error(Rule::ClsReq9, &first.span, message))
    });
    typed.collect()
}
