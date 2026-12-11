//! 診断の順（葉 `hozo.cli.inOrder`）、終わり方（分類 `hozo.cli.Verdict`）、表示（text）。

use std::io::{Result as IoResult, Write};

use hozo_common::generated::{Diagnostic, Severity};
use hozo_runtime::cli::{Failure, Presenter, Shown};
use hozo_runtime::Error;

use crate::generated::{CheckFailed, CheckResult, ConfigInvalid, Leaves, VerdictCases};

/// 葉の実装。
pub struct Order;

impl Leaves for Order {
    fn in_order(
        &self,
        config: &Vec<Diagnostic>,
        spec: &Vec<Diagnostic>,
    ) -> Result<Vec<Diagnostic>, Error> {
        let mut all: Vec<Diagnostic> = config.iter().chain(spec).cloned().collect();
        all.sort_by(|a, b| key(a).cmp(&key(b)));
        Ok(all)
    }
}

/// 並べる鍵（`main/docs/diagnostics.md`「順序」）: ファイル（ないものが先。語彙のファイル `hozo:` は、ほかのファイルの後。パスは、
/// バイトごとの順）、始まり（ないものが先。行、列の、数の順）、コード、メッセージ（バイトごとの順）。
fn key(d: &Diagnostic) -> impl Ord + '_ {
    let file = d.file.as_deref().map(|f| (f.starts_with("hozo:"), f));
    let start = d.range.as_ref().map(|r| (r.start.line, r.start.col));
    (file, start, d.code.as_str(), d.message.as_str())
}

fn is_error(d: &Diagnostic) -> bool {
    d.severity == Severity::Error
}

/// 設定か、マニフェストの error（`main/docs/diagnostics.md`「終了コード」の 2）。
fn is_config_error(d: &Diagnostic) -> bool {
    is_error(d)
        && d.code != "CFG_REQ1"
        && (d.code.starts_with("CFG_REQ") || d.code.starts_with("MAN_REQ"))
}

/// 分類 `hozo.cli.Verdict` の述語。
pub struct Verdicts;

impl VerdictCases for Verdicts {
    fn misconfigured(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(v.iter().any(is_config_error))
    }

    fn failed(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(v.iter().any(is_error) && !v.iter().any(is_config_error))
    }

    fn passed(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(!v.iter().any(is_error))
    }
}

/// text の表示（`main/docs/diagnostics.md`「表示」の「text」）。
pub struct Text;

impl Presenter for Text {
    fn present(
        &self,
        w: &mut dyn Write,
        _: &str,
        _: Option<&dyn Shown>,
        result: Option<&dyn Shown>,
    ) -> IoResult<()> {
        match result.and_then(|r| r.as_any().downcast_ref::<CheckResult>()) {
            Some(result) => write_diagnostics(w, &result.warnings),
            None => Ok(()),
        }
    }

    fn present_error(
        &self,
        w: &mut dyn Write,
        _: &str,
        _: Option<&dyn Shown>,
        failure: &Failure<'_>,
    ) -> IoResult<()> {
        if let Some(e) = failure.error.downcast_ref::<ConfigInvalid>() {
            return write_diagnostics(w, &e.diagnostics);
        }
        if let Some(e) = failure.error.downcast_ref::<CheckFailed>() {
            return write_diagnostics(w, &e.diagnostics);
        }
        writeln!(w, "hozoc: {}", failure.error)
    }
}

/// 診断を、一つを一行で書き、最後に、件数の行を書く。
fn write_diagnostics(w: &mut dyn Write, diagnostics: &[Diagnostic]) -> IoResult<()> {
    for d in diagnostics {
        let place = match (&d.file, &d.range) {
            (Some(file), Some(range)) => format!("{file}:{}:{}", range.start.line, range.start.col),
            (Some(file), None) => file.clone(),
            (None, _) => "hozoc".to_string(),
        };
        let severity = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        writeln!(w, "{place}: {severity}[{}]: {}", d.code, d.message)?;
    }
    let errors = diagnostics.iter().filter(|d| is_error(d)).count();
    let warnings = diagnostics.len() - errors;
    writeln!(
        w,
        "{}, {}",
        counted(errors, "error"),
        counted(warnings, "warning")
    )
}

/// 件数: 数が 1 のときだけ、単数。
fn counted(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
