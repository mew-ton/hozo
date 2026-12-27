//! 診断の並び替えと終了判定（`Verdict`）。

use hozo_common::generated::{Diagnostic, Severity};

use crate::generated::{self, Ended};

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
        let v = &v.diagnostics;
        Ok(!has_config_error(v) && v.iter().any(|d| is_error(d) && !is_conflict(d)))
    }

    fn unknown(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(only_conflicts(&v.diagnostics) && !v.unknown.is_empty())
    }

    fn conflicted(&self, v: &Ended) -> Result<bool, hozo_runtime::Error> {
        Ok(only_conflicts(&v.diagnostics) && v.unknown.is_empty() && has_error(&v.diagnostics))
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

pub(crate) fn is_error(d: &Diagnostic) -> bool {
    d.severity == Severity::Error
}

fn has_error(v: &[Diagnostic]) -> bool {
    v.iter().any(is_error)
}

/// error 診断が、あっても `CFG_REQ1` だけか。
fn only_conflicts(v: &[Diagnostic]) -> bool {
    v.iter().filter(|d| is_error(d)).all(is_conflict)
}

/// error 診断も、出力を選ばない引数も、ないか。
fn passed(v: &Ended) -> bool {
    !has_error(&v.diagnostics) && v.unknown.is_empty()
}

fn is_conflict(d: &Diagnostic) -> bool {
    d.code == "CFG_REQ1"
}

/// `CFG_REQ1` のほかの `CFG_REQ` か、`MAN_REQ` の error 診断が含まれるか。
fn has_config_error(v: &[Diagnostic]) -> bool {
    let config = |d: &Diagnostic| d.code.starts_with("CFG_REQ") || d.code.starts_with("MAN_REQ");
    v.iter()
        .any(|d| is_error(d) && config(d) && !is_conflict(d))
}
