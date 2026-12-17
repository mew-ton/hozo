//! 結果と例外の表示: `main/spec/diagnostics.hozo`「表示」の「text」（`spec/cli.hozo` の `Requirement.CLI_REQ13`）。

use std::io::{Result, Write};

use hozo_common::generated::Diagnostic;
use hozo_runtime::cli::{Failure, Presenter, Shown};

use crate::diagnostics::is_error;
use crate::generated::{CheckFailed, CheckResult, ConfigInvalid};

/// text の表示。
pub(crate) struct Text;

impl Presenter for Text {
    /// 成功の結果（`CheckResult`）の warning を、一行ずつ出し、最後に、件数の行を出す。
    fn present(
        &self,
        w: &mut dyn Write,
        _: &str,
        _: Option<&dyn Shown>,
        result: Option<&dyn Shown>,
    ) -> Result<()> {
        match result.and_then(|r| r.as_any().downcast_ref::<CheckResult>()) {
            Some(result) => report(w, &result.warnings),
            None => Ok(()),
        }
    }

    /// 例外 `ConfigInvalid` と `CheckFailed` の診断を、一行ずつ出し、最後に、件数の行を出す。
    /// 宣言にない誤りは、`hozoc: <誤り>` の一行。
    fn present_error(
        &self,
        w: &mut dyn Write,
        _: &str,
        _: Option<&dyn Shown>,
        failure: &Failure<'_>,
    ) -> Result<()> {
        if let Some(e) = failure.error.downcast_ref::<ConfigInvalid>() {
            report(w, &e.diagnostics)
        } else if let Some(e) = failure.error.downcast_ref::<CheckFailed>() {
            report(w, &e.diagnostics)
        } else {
            writeln!(w, "hozoc: {}", failure.error)
        }
    }
}

/// 診断を、受け取った並びのまま、一行ずつ出し、最後に、件数の行を出す。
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

/// 診断の一行: `ファイル:行:列: 重さ[コード]: メッセージ`。位置がなければ `ファイル: `、ファイルもなければ `hozoc: ` で始まる。
/// 位置は、範囲の始まり。
fn line(d: &Diagnostic) -> String {
    let place = match (&d.file, &d.range) {
        (Some(file), Some(range)) => format!("{file}:{}:{}", range.start.line, range.start.col),
        (Some(file), None) => file.clone(),
        (None, _) => "hozoc".to_string(),
    };
    let severity = if is_error(d) { "error" } else { "warning" };
    format!("{place}: {severity}[{}]: {}", d.code, d.message)
}

/// 件数: 数が 1 のときだけ、単数。
fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
