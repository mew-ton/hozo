//! プラグインの終わり方と標準出力を読む。

use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::plugin::{
    CoverageResponse, EmitResponse, LineRange, ReadResponse, Refusal, RefusalCode,
};
use hozo_runtime::{Error, Json};
use serde_json::Value;

use crate::generated::{Ended, MalformedOutput, Order, Plugin};

pub(crate) fn breakage(ended: &Ended) -> String {
    match (&ended.failure, ended.code) {
        (Some(reason), _) => reason.clone(),
        (None, Some(code)) => format!("終了コード {code} で終わった"),
        (None, None) => "終了コードを返さずに止まった".to_string(),
    }
}

pub(crate) fn refusal(plugin: &Plugin, ended: &Ended) -> Result<Diagnostic, Error> {
    let Refusal { error } = parsed(plugin, ended)?;
    let (code, what) = match error.code {
        RefusalCode::Protocol => ("MAN_REQ1", "プロトコルの版が合わない"),
        RefusalCode::Unsupported => ("MAN_REQ4", "頼まれたことを実装していない"),
    };
    Ok(Diagnostic {
        severity: Severity::Error,
        code: code.to_string(),
        message: format!(
            "プラグイン {} が、{what}と言って断った: {}",
            plugin.name, error.message
        ),
        file: Some(plugin.manifest.clone()),
        range: None,
    })
}

fn parsed<T: Json>(plugin: &Plugin, ended: &Ended) -> Result<T, Error> {
    let stdout = ended.stdout.as_ref();
    let stdout = stdout.ok_or_else(|| malformed(plugin, "UTF-8 でない".to_string()))?;
    hozo_runtime::json::from_str(stdout).map_err(|err| malformed(plugin, err.to_string()))
}

pub(crate) fn consulted(plugin: &Plugin, ended: &Ended) -> Result<ReadResponse, Error> {
    let response = parsed(plugin, ended)?;
    present(plugin, ended, &[&["errors"], &["warnings"]])?;
    Ok(response)
}

pub(crate) fn emitted(order: &Order, ended: &Ended) -> Result<EmitResponse, Error> {
    let response: EmitResponse = parsed(&order.plugin, ended)?;
    let arrays: &[&[&str]] = &[
        &["outputs"],
        &["outputs", "results"],
        &["outputs", "results", "files"],
        &["outputs", "results", "warnings"],
    ];
    present(&order.plugin, ended, arrays)?;
    let asked = &order.request.outputs;
    if response.outputs.len() != asked.len() {
        let reason = lengths("outputs", response.outputs.len(), asked.len());
        return Err(malformed(&order.plugin, reason));
    }
    for (at, (output, asked)) in response.outputs.iter().zip(asked).enumerate() {
        if output.results.len() != asked.transpilers.len() {
            let what = format!("outputs[{at}].results");
            let reason = lengths(&what, output.results.len(), asked.transpilers.len());
            return Err(malformed(&order.plugin, reason));
        }
    }
    Ok(response)
}

pub(crate) fn covered(plugin: &Plugin, ended: &Ended) -> Result<CoverageResponse, Error> {
    let response: CoverageResponse = parsed(plugin, ended)?;
    present(plugin, ended, &[&["files"], &["files", "lines"]])?;
    let limit = i64::from(i32::MAX);
    for (at, file) in response.files.iter().enumerate() {
        let sound =
            |lines: &LineRange| 1 <= lines.start && lines.start <= lines.end && lines.end <= limit;
        if let Some(line) = file.lines.iter().position(|lines| !sound(lines)) {
            let reason = format!(
                "files[{at}].lines[{line}] が、1 以上の整数の start と end（始まり ≦ 終わり）でない"
            );
            return Err(malformed(plugin, reason));
        }
    }
    Ok(response)
}

/// 配列 `arrays`（配列をたどるキーの並び）が、`null` でないことを確かめる。
///
/// ランタイムは `null` の配列を空と読むので、読んだ値では、`null` と `[]` を見分けられない。
fn present(plugin: &Plugin, ended: &Ended, arrays: &[&[&str]]) -> Result<(), Error> {
    let raw: Value = parsed(plugin, ended)?;
    match arrays.iter().find(|keys| nulled(&raw, keys)) {
        Some(keys) => Err(malformed(plugin, format!("{} が null", keys.join("[].")))),
        None => Ok(()),
    }
}

fn nulled(object: &Value, keys: &[&str]) -> bool {
    let Some((key, rest)) = keys.split_first() else {
        return false;
    };
    match &object[*key] {
        Value::Null => rest.is_empty(),
        Value::Array(items) => items.iter().any(|each| nulled(each, rest)),
        _ => false,
    }
}

fn lengths(what: &str, got: usize, want: usize) -> String {
    format!("{what} の長さが {got} で、要求の {want} と違う")
}

fn malformed(plugin: &Plugin, reason: String) -> Error {
    MalformedOutput {
        plugin: plugin.name.clone(),
        reason,
    }
    .into()
}
