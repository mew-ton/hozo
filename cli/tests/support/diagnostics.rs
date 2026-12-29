use super::*;

pub(crate) fn span(start: (i64, i64), end: (i64, i64)) -> Option<Range> {
    Some(Range {
        start: Position {
            line: start.0,
            col: start.1,
        },
        end: Position {
            line: end.0,
            col: end.1,
        },
    })
}

pub(crate) fn diagnostic(
    severity: Severity,
    code: &str,
    message: &str,
    file: Option<&str>,
    range: Option<Range>,
) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message: message.to_string(),
        file: file.map(ToString::to_string),
        range,
    }
}

pub(crate) fn error(
    code: &str,
    message: &str,
    file: Option<&str>,
    range: Option<Range>,
) -> Diagnostic {
    diagnostic(Severity::Error, code, message, file, range)
}

pub(crate) fn warning(
    code: &str,
    message: &str,
    file: Option<&str>,
    range: Option<Range>,
) -> Diagnostic {
    diagnostic(Severity::Warning, code, message, file, range)
}

/// 終わり方だけを見るための診断: ファイル `a.hozo` の 1:1 の、コード `code` の診断。
pub(crate) fn coded(severity: Severity, code: &str) -> Diagnostic {
    diagnostic(severity, code, "m", Some("a.hozo"), at(1, 1))
}

/// TOML として読めない設定（`hozo.config.Requirement.CONFIG_REQ3`: 診断を一つ返し、設定は、既定の値）。
pub(crate) const BROKEN_TOML: &str = "[hozo\n";

/// 語彙のファイルを一つ配る、プラグインのマニフェスト（`hozo.config.Manifest`: 鍵 `vocabulary`）。
pub(crate) const SUPPLYING: &str = "vocabulary = [\"spec/v.hozo\"]\n";

/// 語彙のファイルを一つ配り、トランスパイラ `go` を提供する、プラグインのマニフェスト（鍵 `vocabulary` と `[[transpiler]]`）。
pub(crate) const GO: &str =
    "vocabulary = [\"spec/v.hozo\"]\n\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";

/// 設定: プラグインを `plugins` で探し、語彙 `names` を読む。
pub(crate) fn reading(names: &[&str]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    format!(
        "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [{}]\n",
        names.join(", ")
    )
}

/// 設定の診断の行の、メッセージの前まで: ファイルは、作業ディレクトリの `hozo.toml` で、位置を持たない（`spec/config.hozo` の頭のコメント）。
pub(crate) const CONFIG_LINE: &str = "hozo.toml: error[CFG_REQ3]: ";

pub(crate) struct Cli;
