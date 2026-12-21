//! 段 `declared`: 宣言一つを単位に、判定を呼ぶ。

use hozo_ir::generated::Program;
use hozo_runtime::Error;

use crate::generated::{DeclaredCalls, LintError};

/// 名前空間の順、その中は宣言の順に、宣言ごとに、判定を呼ぶ（LINT_REQ3）。
pub(crate) fn declared(
    calls: &dyn DeclaredCalls,
    program: &Program,
) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for namespace in &program.namespaces {
        for unit in &namespace.decls {
            errors.extend(calls.valid_naming(program, unit)?);
            errors.extend(calls.valid_exported(program, unit)?);
            errors.extend(calls.valid_exported_arguments(program, unit)?);
            errors.extend(calls.valid_repeats(program, unit)?);
            errors.extend(calls.valid_carried_calls(program, unit)?);
        }
    }
    Ok(errors)
}
