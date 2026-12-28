//! 診断の並び替えと終了判定（`Verdict`、`Analysis`）。

use hozo_common::generated::{Diagnostic, Severity};

use crate::generated::{self, Analysis, Ended};

/// 渡した順に結合し、診断順序の鍵で安定ソートする。
pub(crate) fn in_order(
    first: &[Diagnostic],
    second: &[Diagnostic],
    third: &[Diagnostic],
) -> Vec<Diagnostic> {
    let mut all: Vec<Diagnostic> = first.iter().chain(second).chain(third).cloned().collect();
    all.sort_by(|a, b| key(a).cmp(&key(b)));
    all
}

/// ソート鍵（ファイル順・開始位置・コード・メッセージ。重さと終了位置は含まない）。
fn key(d: &Diagnostic) -> (FileOrder<'_>, Option<(i64, i64)>, &str, &str) {
    let start = d.range.as_ref().map(|r| (r.start.line, r.start.col));
    (file_order(d.file.as_deref()), start, &d.code, &d.message)
}

/// ファイル順（ファイルなし→ユーザーファイル→`hozo:` 語彙ファイル、同一区分内は辞書順）。
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum FileOrder<'a> {
    None,
    User(&'a str),
    Vocabulary(&'a str),
}

fn file_order(file: Option<&str>) -> FileOrder<'_> {
    match file {
        None => FileOrder::None,
        Some(path) if path.starts_with("hozo:") => FileOrder::Vocabulary(path),
        Some(path) => FileOrder::User(path),
    }
}

impl generated::ChecksCases for crate::Cli {
    fn broken(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(v.iter().any(is_error))
    }

    fn sound(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(!v.iter().any(is_error))
    }
}

/// 分類 `hozo.cli.Verdict` の述語（CLI_REQ12）。
impl generated::VerdictCases for crate::Cli {
    fn misconfigured(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(has_config_error(&v.diagnostics))
    }

    fn failed(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(!has_config_error(&v.diagnostics) && has_error(&v.diagnostics))
    }

    fn unconfigured(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(!has_error(&v.diagnostics) && unconfigured(v))
    }

    fn unknown(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(!has_error(&v.diagnostics) && !unconfigured(v) && !v.unknown.is_empty())
    }

    fn checked(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(passed(v) && v.no_emit)
    }

    fn previewed(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(passed(v) && !v.no_emit && v.dry_run)
    }

    fn emitted(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(passed(v) && !v.no_emit && !v.dry_run)
    }
}

/// 分類 `hozo.cli.Analysis` の述語（CLI_REQ23）。
impl generated::AnalysisCases for crate::Cli {
    fn misconfigured(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(analysis(v) == Some(Analysis::Misconfigured))
    }

    fn failed(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(analysis(v) == Some(Analysis::Failed))
    }

    fn unusable(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(analysis(v) == Some(Analysis::Unusable))
    }

    fn not_run(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(analysis(v) == Some(Analysis::NotRun))
    }

    fn ran(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(analysis(v).is_none())
    }
}

/// error の診断のあるときの、ケース。表の上の行が、先。
fn analysis(v: &[Diagnostic]) -> Option<Analysis> {
    let errors = || v.iter().filter(|d| is_error(d));
    let unusable = |d: &Diagnostic| d.code == "TESTS_REQ2" || d.code == "TESTS_REQ3";
    if has_config_error(v) {
        Some(Analysis::Misconfigured)
    } else if errors().any(|d| !d.code.starts_with("TESTS_REQ")) {
        Some(Analysis::Failed)
    } else if errors().any(unusable) {
        Some(Analysis::Unusable)
    } else if errors().next().is_some() {
        Some(Analysis::NotRun)
    } else {
        None
    }
}

pub(crate) fn is_error(d: &Diagnostic) -> bool {
    d.severity == Severity::Error
}

fn has_error(v: &[Diagnostic]) -> bool {
    v.iter().any(is_error)
}

/// 設定のファイルがないのに、書くか、書く予定を見ようとしたか。
fn unconfigured(v: &Ended) -> bool {
    v.config.is_none() && !v.no_emit
}

/// error 診断も、設定のファイルがないことも、出力を選ばない引数も、ないか。
fn passed(v: &Ended) -> bool {
    !has_error(&v.diagnostics) && !unconfigured(v) && v.unknown.is_empty()
}

/// `CFG_REQ` か、`MAN_REQ` の error 診断が含まれるか。
fn has_config_error(v: &[Diagnostic]) -> bool {
    let config = |d: &Diagnostic| d.code.starts_with("CFG_REQ") || d.code.starts_with("MAN_REQ");
    v.iter().any(|d| is_error(d) && config(d))
}
