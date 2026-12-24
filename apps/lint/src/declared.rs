//! 段 `declared`: 宣言一つを単位に、判定を呼ぶ。

use hozo_ir::generated::Program;
use hozo_runtime::Error;

use crate::find;
use crate::generated::{DeclaredCalls, LintError};

/// 単位の宣言ごとに、判定を呼ぶ。
pub(crate) fn declared(
    calls: &dyn DeclaredCalls,
    program: &Program,
) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for unit in find::units(program) {
        errors.extend(calls.valid_naming(program, unit)?);
        errors.extend(calls.valid_exported(program, unit)?);
        errors.extend(calls.valid_exported_arguments(program, unit)?);
        errors.extend(calls.valid_repeats(program, unit)?);
        errors.extend(calls.valid_carried_calls(program, unit)?);
    }
    Ok(errors)
}
