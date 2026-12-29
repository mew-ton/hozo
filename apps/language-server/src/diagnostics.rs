//! hozoc の診断を、クライアントに送る通知にする。

use hozo_common::generated::{
    Diagnostic as Found, Position as At, Range as Span, Severity, SourceFile,
};

use crate::positions::counted;
use crate::types::{
    Diagnostic, Outbox, Position, PositionEncoding, PublishDiagnosticsParams, Range,
};
use crate::uris::uri_of;

/// 診断 `found`（表示する順）を出し直す。`root` はワークスペースのディレクトリ、`files` は診断の指すファイルの中身
/// （位置を数えるのに使う）、`previous` は前の `Outbox.current`。
///
/// `current` は、診断のあるファイルごとに一つの `PublishDiagnosticsParams`。並びは、`found` でファイルが最初に現れた順、
/// その `diagnostics` は、そのファイルの診断を `found` の順に。
///
/// | hozoc の診断 | LSP の診断 |
/// |---|---|
/// | `file` | `uri` は、`uris::uri_of` で URI にしたもの。`file` がなければ、`hozo.toml` |
/// | `severity` | `Error` は 1、`Warning` は 2 |
/// | `code`、`message` | `code`、`message` |
/// | `range` | `range`（`positions::counted`。行は、`files` の、同じ `path` のファイルの中身）。なければ、始まりも終わりも、0 行 0 文字 |
/// | | `source` は、`hozoc` |
///
/// `send` は、クライアントに送る通知。並びは、`current` の順、その後ろに `previous` の順。
///
/// | ファイル（`uri`） | 送るもの |
/// |---|---|
/// | `current` にあり、`previous` に、同じ内容である | 送らない |
/// | `current` にあり、ほか | `current` のもの |
/// | `previous` にあり、`current` にない | `diagnostics` が空のもの |
pub fn published(
    root: &str,
    encoding: &PositionEncoding,
    found: &[Found],
    files: &[SourceFile],
    previous: &[PublishDiagnosticsParams],
) -> Outbox {
    let current = grouped(root, encoding, found, files);
    let fresh = current.iter().filter(|each| !previous.contains(each));
    let gone = previous
        .iter()
        .filter(|old| current.iter().all(|each| each.uri != old.uri));
    let cleared = gone.map(|old| PublishDiagnosticsParams {
        uri: old.uri.clone(),
        diagnostics: Vec::new(),
    });
    let send = fresh.cloned().chain(cleared).collect();
    Outbox { send, current }
}

fn grouped(
    root: &str,
    encoding: &PositionEncoding,
    found: &[Found],
    files: &[SourceFile],
) -> Vec<PublishDiagnosticsParams> {
    let mut all: Vec<PublishDiagnosticsParams> = Vec::new();
    for each in found {
        let path = each.file.as_deref().unwrap_or("hozo.toml");
        let content = files.iter().find(|file| file.path == path);
        let content = content.map(|file| file.content.as_str());
        let zero = Position {
            line: 0,
            character: 0,
        };
        let range = match &each.range {
            Some(range) => Range {
                start: counted(encoding, content, &range.start),
                end: counted(encoding, content, &range.end),
            },
            None => Range {
                start: zero.clone(),
                end: zero,
            },
        };
        let diagnostic = Diagnostic {
            range,
            severity: match each.severity {
                Severity::Error => 1,
                Severity::Warning => 2,
            },
            code: each.code.clone(),
            source: "hozoc".to_string(),
            message: each.message.clone(),
        };
        let uri = uri_of(root, path);
        match all.iter_mut().find(|params| params.uri == uri) {
            Some(params) => params.diagnostics.push(diagnostic),
            None => all.push(PublishDiagnosticsParams {
                uri,
                diagnostics: vec![diagnostic],
            }),
        }
    }
    all
}

/// プラグインに頼んだ検査が、最後まで走らなかったことの診断（`LSP_REQ2`）。`reason` は走らなかった訳。ファイルと位置は
/// 持たない（[`published`] が `hozo.toml` の先頭にする）。
pub fn interrupted(reason: &str) -> Found {
    Found {
        severity: Severity::Warning,
        code: "LSP_REQ2".to_string(),
        message: format!(
            "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: {reason}"
        ),
        file: None,
        range: None,
    }
}

/// `hozo.toml` が見つからないことの診断（`LSP_REQ1`）を、仕様のファイル `files` ごとに、並びの順に。位置は、始まりも
/// 終わりも、1 行 1 列。
pub fn unconfigured(files: &[SourceFile]) -> Vec<Found> {
    let start = At { line: 1, col: 1 };
    let warning = |file: &SourceFile| Found {
        severity: Severity::Warning,
        code: "LSP_REQ1".to_string(),
        message: "hozo.toml が見つからない。設定の検査は行っていない".to_string(),
        file: Some(file.path.clone()),
        range: Some(Span {
            start: start.clone(),
            end: start.clone(),
        }),
    };
    files.iter().map(warning).collect()
}
