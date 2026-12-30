//! 非推奨のデコレータの使用（DEC_REQ30）。

use hozo_ir::generated::{Decl, Program};

use crate::generated::{LintError, Rule};
use crate::{error, find};

/// 宣言と、その中の所に付けた適用のうち、指す宣言が `@deprecated` の印を持つもの。名前付きデコレータの宣言は、`=` の後ろの
/// デコレータが印を持てば、その宣言も。
///
/// 適用が指す宣言は、名前付きデコレータを経た適用でも、展開した先。
pub(crate) fn used(program: &Program, unit: &Decl) -> Vec<LintError> {
    let reason = |name: &str| find::decorator(program, name)?.deprecated.clone();
    let mut errors = Vec::new();
    for site in find::sites(unit) {
        for application in site.applications {
            if let Some(reason) = reason(&application.decorator) {
                errors.push(error(
                    Rule::DecReq30,
                    &application.span,
                    format!("デコレータ {} は、非推奨: {reason}", application.decorator),
                ));
            }
        }
    }
    if let Decl::Decorator(decorator) = unit {
        let alias = decorator.alias.as_ref();
        if let Some((target, reason)) =
            alias.and_then(|alias| Some((&alias.target, reason(&alias.target)?)))
        {
            errors.push(error(
                Rule::DecReq30,
                &decorator.span,
                format!("デコレータ {target} は、非推奨: {reason}"),
            ));
        }
    }
    errors
}
