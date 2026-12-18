//! 診断の並び替えと終了判定（`Verdict`）。

use hozo_common::generated::{Diagnostic, Severity};

use crate::generated;

pub(crate) struct InOrder;

impl generated::Leaves for InOrder {
    /// 設定・語彙・仕様の順に結合し、診断順序の鍵で安定ソートする。
    fn in_order(
        &self,
        config: &Vec<Diagnostic>,
        plugins: &Vec<Diagnostic>,
        spec: &Vec<Diagnostic>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        let mut all: Vec<Diagnostic> = config.iter().chain(plugins).chain(spec).cloned().collect();
        all.sort_by(|a, b| key(a).cmp(&key(b)));
        Ok(all)
    }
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

/// 分類 `hozo.cli.Verdict` の述語（CLI_REQ12）。
pub(crate) struct ByErrors;

impl generated::VerdictCases for ByErrors {
    fn misconfigured(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(has_config_error(v))
    }

    fn failed(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(v.iter().any(is_error) && !has_config_error(v))
    }

    fn passed(&self, v: &Vec<Diagnostic>) -> Result<bool, hozo_runtime::Error> {
        Ok(!v.iter().any(is_error))
    }
}

pub(crate) fn is_error(d: &Diagnostic) -> bool {
    d.severity == Severity::Error
}

/// `CFG_REQ` または `MAN_REQ` の error 診断が含まれるか。
fn has_config_error(v: &[Diagnostic]) -> bool {
    v.iter()
        .any(|d| is_error(d) && (d.code.starts_with("CFG_REQ") || d.code.starts_with("MAN_REQ")))
}
