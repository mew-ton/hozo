//! 結果と例外の表示（CLI_REQ13、CLI_REQ23、CLI_REQ27）。

use std::io::{Result, Write};

use hozo_common::generated::Diagnostic;
use hozo_runtime::cli::{Failure, JsonPresenter, Presenter, Shown};

use crate::diagnostics::is_error;
use crate::generated::{
    BuildInput, BuildResult, CheckFailed, ConfigInvalid, CoverageInput, CoverageResult,
    CoverageUnusable, TestsNotRun, UnknownNamespace,
};

pub(crate) struct Text;

/// 入力のフラグ `--format` が `json` か（CLI_REQ27）。
fn wants_json(input: Option<&dyn Shown>) -> bool {
    let input = input.map(|i| i.as_any());
    let build = input.and_then(|i| i.downcast_ref::<BuildInput>());
    let coverage = input.and_then(|i| i.downcast_ref::<CoverageInput>());
    let format = build
        .and_then(|i| i.format.as_ref())
        .or(coverage.and_then(|i| i.format.as_ref()));
    format.is_some_and(|format| format.0 == "json")
}

impl Presenter for Text {
    /// 成功結果の warning と件数行、その後ろに、結果ごとの行を出す。
    fn present(
        &self,
        w: &mut dyn Write,
        command: &str,
        input: Option<&dyn Shown>,
        result: Option<&dyn Shown>,
    ) -> Result<()> {
        if wants_json(input) {
            return JsonPresenter.present(w, command, input, result);
        }
        let shown = result.map(|r| r.as_any());
        if let Some(result) = shown.and_then(|r| r.downcast_ref::<CoverageResult>()) {
            report(w, &result.warnings)?;
            for name in &result.ran {
                writeln!(w, "ran: {name}")?;
            }
            return Ok(());
        }
        let Some(result) = shown.and_then(|r| r.downcast_ref::<BuildResult>()) else {
            return Ok(());
        };
        report(w, &result.warnings)?;
        for path in &result.written {
            writeln!(w, "written: {path}")?;
        }
        for path in &result.removed {
            writeln!(w, "removed: {path}")?;
        }
        Ok(())
    }

    /// 例外診断と件数行を出す（診断を持たない例外は、`hozoc: ` で始まる一行）。
    fn present_error(
        &self,
        w: &mut dyn Write,
        command: &str,
        input: Option<&dyn Shown>,
        failure: &Failure<'_>,
    ) -> Result<()> {
        if wants_json(input) {
            return JsonPresenter.present_error(w, command, input, failure);
        }
        if let Some(e) = failure.error.downcast_ref::<ConfigInvalid>() {
            report(w, &e.diagnostics)
        } else if let Some(e) = failure.error.downcast_ref::<CheckFailed>() {
            report(w, &e.diagnostics)
        } else if let Some(e) = failure.error.downcast_ref::<CoverageUnusable>() {
            report(w, &e.diagnostics)
        } else if let Some(e) = failure.error.downcast_ref::<TestsNotRun>() {
            report(w, &e.diagnostics)
        } else if let Some(e) = failure.error.downcast_ref::<UnknownNamespace>() {
            let names = e.names.join("、");
            writeln!(w, "hozoc: 名前空間 {names} も、その子孫も、hozo.toml のどの単位の対象でもない（仕様にない名前空間も同じ）")
        } else {
            writeln!(w, "hozoc: {}", told(failure.error))
        }
    }
}

/// プラグインのせいの例外の、プラグインの名前と、理由。
fn blamed(error: &hozo_runtime::Error) -> Option<(&str, &str)> {
    if let Some(e) = error.downcast_ref::<hozo_plugin_host::generated::Crashed>() {
        Some((&e.plugin, &e.reason))
    } else if let Some(e) = error.downcast_ref::<hozo_plugin_host::generated::MalformedOutput>() {
        Some((&e.plugin, &e.reason))
    } else if let Some(e) = error.downcast_ref::<hozo_transpile::generated::MalformedOutput>() {
        Some((&e.plugin, &e.reason))
    } else {
        None
    }
}

/// 例外の文。プラグインのせいの例外は、後ろに、プラグインの名前と、理由。
pub(crate) fn told(error: &hozo_runtime::Error) -> String {
    match blamed(error) {
        Some((plugin, reason)) => format!("{error}: {plugin}: {reason}"),
        None => error.to_string(),
    }
}

fn report(w: &mut dyn Write, diagnostics: &[Diagnostic]) -> Result<()> {
    for d in diagnostics {
        writeln!(w, "{}", line(d))?;
    }
    let errors = diagnostics.iter().filter(|d| is_error(d)).count();
    let warnings = diagnostics.len() - errors;
    writeln!(
        w,
        "{}, {}",
        count(errors, "error"),
        count(warnings, "warning")
    )
}

/// 診断 1 行の整形（開始位置を使用。位置なしは `ファイル: `、ファイルなしは `hozoc: `）。
fn line(d: &Diagnostic) -> String {
    let place = match (&d.file, &d.range) {
        (Some(file), Some(range)) => format!("{file}:{}:{}", range.start.line, range.start.col),
        (Some(file), None) => file.clone(),
        (None, _) => "hozoc".to_string(),
    };
    let severity = if is_error(d) { "error" } else { "warning" };
    format!("{place}: {severity}[{}]: {}", d.code, d.message)
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
