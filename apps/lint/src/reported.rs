//! 誤りを、規則の重さで、診断にする（LINT_REQ2）。

use hozo_common::generated::{Diagnostic, Position, Range, Severity};

use crate::generated::{Level, LintError, Rule, Setting};

/// 設定で重さを変えられる規則: 規則、設定の鍵、既定の重さ。
const CONFIGURABLE: &[(Rule, &str, Level)] = &[
    (Rule::NameReq1, "naming", Level::Warning),
    (Rule::DecReq6, "cancelling-catch", Level::Warning),
    (Rule::EffReq2, "extra-effect", Level::Warning),
    (Rule::ReadsReq2, "extra-read", Level::Warning),
    (Rule::RelReq2, "relation-without-effect", Level::Warning),
    (Rule::DecReq5, "unknown-effect-recovery", Level::Warning),
    (Rule::DecReq14, "unthrown-catch", Level::Warning),
    (Rule::DecReq29, "repeated-catch", Level::Warning),
    (Rule::DecReq30, "deprecated", Level::Warning),
    (Rule::WireReq6, "val-count", Level::Warning),
    (Rule::WireReq8, "unused-val", Level::Warning),
    (Rule::WireReq18, "nesting", Level::Warning),
    (
        Rule::WireReq21,
        "predicate-match-in-exception",
        Level::Error,
    ),
    (Rule::CfgReq2, "unsupported-decorator", Level::Warning),
    (Rule::CfgReq19, "uninterpreted-decorator", Level::Warning),
];

/// 誤りごとの診断。重さが `off` の規則の誤りは、捨てる。並びは、誤りの並び。
pub(crate) fn reported(errors: &[LintError], settings: &[Setting]) -> Vec<Diagnostic> {
    errors
        .iter()
        .filter_map(|error| {
            let severity = match level(&error.code, settings) {
                Level::Off => return None,
                Level::Warning => Severity::Warning,
                Level::Error => Severity::Error,
            };
            let position = |at: &hozo_ir::generated::Pos| Position {
                line: at.line,
                col: at.col,
            };
            Some(Diagnostic {
                severity,
                code: error.code.clone(),
                message: error.message.clone(),
                file: Some(error.at.file.clone()),
                range: Some(Range {
                    start: position(&error.at.start),
                    end: position(&error.at.end),
                }),
            })
        })
        .collect()
}

/// コード `code` の規則の重さ: 設定のうち、鍵が、その規則の鍵と同じものの重さ。なければ、既定の重さ。
fn level(code: &str, settings: &[Setting]) -> Level {
    let Some((_, key, default)) = CONFIGURABLE.iter().find(|(rule, _, _)| rule.name() == code)
    else {
        return Level::Error;
    };
    settings
        .iter()
        .find(|setting| setting.key == *key)
        .map_or(default, |setting| &setting.level)
        .clone()
}
