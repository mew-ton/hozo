//! `hozoc lsp` と、やり取りするメッセージの本文を、作り、読む。

/// 本文 `body` のメッセージ。
pub fn framed(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// 通知 `method`（`params` は、JSON の字句）の本文。
pub fn notice(method: &str, params: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#)
}

/// 文書を開く通知の本文。
pub fn did_open(uri: &str, text: &str) -> String {
    let text = serde_json::to_string(text).unwrap();
    notice(
        "textDocument/didOpen",
        &format!(r#"{{"textDocument":{{"uri":"{uri}","text":{text}}}}}"#),
    )
}

/// 文書を変える通知の本文。
pub fn did_change(uri: &str, text: &str) -> String {
    let text = serde_json::to_string(text).unwrap();
    let params =
        format!(r#"{{"textDocument":{{"uri":"{uri}"}},"contentChanges":[{{"text":{text}}}]}}"#);
    notice("textDocument/didChange", &params)
}

/// 文書を閉じる通知の本文。
pub fn did_close(uri: &str) -> String {
    notice(
        "textDocument/didClose",
        &format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#),
    )
}

/// 通知 `textDocument/publishDiagnostics` 一つの、URI と、診断（コード、始まりの行、始まりの文字）。
pub type Published = (String, Vec<(String, i64, i64)>);

/// 通知 `textDocument/publishDiagnostics` の本文。診断は、`(コード, 始まりの行, 始まりの文字)`。
pub fn publish(uri: &str, diagnostics: &[(&str, i64, i64)]) -> Published {
    let diagnostics = diagnostics
        .iter()
        .map(|(code, line, character)| (code.to_string(), *line, *character));
    (uri.to_string(), diagnostics.collect())
}

/// 書かれた本文のうち、通知 `textDocument/publishDiagnostics` を、`publish` の形にしたもの。
pub fn published(bodies: &[String]) -> Vec<Published> {
    let mut all = Vec::new();
    for body in bodies {
        let message: serde_json::Value = serde_json::from_str(body).unwrap();
        if message["method"] != "textDocument/publishDiagnostics" {
            continue;
        }
        assert_eq!(message["jsonrpc"], "2.0");
        let diagnostics = message["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|each| {
                let start = &each["range"]["start"];
                let code = each["code"].as_str().unwrap().to_string();
                (
                    code,
                    start["line"].as_i64().unwrap(),
                    start["character"].as_i64().unwrap(),
                )
            });
        all.push((
            message["params"]["uri"].as_str().unwrap().to_string(),
            diagnostics.collect(),
        ));
    }
    all
}

pub const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;
