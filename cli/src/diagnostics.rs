//! 診断の並べ方と、診断の並びが決める終わり方（`spec/cli.hozo` の `inOrder`、`Verdict`）。

use hozo_common::generated::{Diagnostic, Severity};

use crate::generated;

/// 葉の実装。
pub(crate) struct InOrder;

impl generated::Leaves for InOrder {
    /// 設定の診断、語彙を選ぶときの診断、仕様の診断を、この順に並べてから、`main/spec/diagnostics.hozo`「順序」の鍵で、安定に並べる:
    /// 鍵がすべて同じ診断は、並べる前の順のまま。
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

/// 並べる鍵（`main/spec/diagnostics.hozo`「順序」）: ファイルの順、位置（ないものが先、次に、始まりの行と列）、コード、メッセージ。
/// 重さと、範囲の終わりは、入らない。文字列の順は、バイトごとの順。
fn key(d: &Diagnostic) -> (FileOrder<'_>, Option<(i64, i64)>, &str, &str) {
    let start = d.range.as_ref().map(|r| (r.start.line, r.start.col));
    (file_order(d.file.as_deref()), start, &d.code, &d.message)
}

/// ファイルの順（`plugins/language/spec/ir-spec.hozo`「原則」）: ファイルのない診断、ユーザーのファイル、語彙のファイル（`hozo:` で始まる）。
/// その中は、パスの辞書順。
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

/// 分類 `hozo.cli.Verdict` の述語（`spec/cli.hozo` の `Requirement.CLI_REQ12` の表）。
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

/// error の診断のうち、コードが `CFG_REQ` か `MAN_REQ` で始まるものがある。
fn has_config_error(v: &[Diagnostic]) -> bool {
    v.iter()
        .any(|d| is_error(d) && (d.code.starts_with("CFG_REQ") || d.code.starts_with("MAN_REQ")))
}
