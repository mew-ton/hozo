//! 同じ所に、二度付けたデコレータ（DEC_REQ13）。

use std::collections::HashSet;

use hozo_ir::generated::{Decl, Program};

use crate::generated::{LintError, Rule};
use crate::{error, find};

/// 宣言と、その中の所ごとに、二度目からの適用のうち、指す宣言に `@repeatable` の印のないもの。
///
/// 比べるのは、適用が指す汎用デコレータの FQN（名前付きデコレータの適用は、展開した先）。指す宣言のない適用は、見ない。
pub(crate) fn repeated(program: &Program, unit: &Decl) -> Vec<LintError> {
    let mut errors = Vec::new();
    for site in find::sites(unit) {
        let mut seen = HashSet::new();
        for application in site.applications {
            let Some(decorator) = find::decorator(program, &application.decorator) else {
                continue;
            };
            if decorator.repeatable || seen.insert(application.decorator.as_str()) {
                continue;
            }
            errors.push(error(
                Rule::DecReq13,
                &application.span,
                format!(
                    "デコレータ {} が、{} に二度付いている（何度も付けられるのは、宣言に @repeatable を持つデコレータだけ）",
                    application.decorator, site.what
                ),
            ));
        }
    }
    errors
}
