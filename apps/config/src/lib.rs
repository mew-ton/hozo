//! 設定。設計は `spec/config.hozo`。

use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};

#[rustfmt::skip]
pub mod generated;

use generated::Loaded;

/// 葉の実装。
pub struct Config;

impl generated::Leaves for Config {
    /// 設定のファイルを読む（`spec/config.hozo` の `Requirement.CONFIG_REQ1`〜`CONFIG_REQ4`）。
    fn load(&self, file: &Option<SourceFile>) -> Result<Loaded, hozo_runtime::Error> {
        let Some(file) = file else {
            return Ok(loaded(default_sources(), vec![]));
        };
        Ok(match sources(&file.content) {
            Ok(sources) => loaded(sources.unwrap_or_else(default_sources), vec![]),
            Err(message) => loaded(default_sources(), vec![rejected(&file.path, message)]),
        })
    }
}

impl generated::NamedCases for Config {}

/// 名前空間 `hozo.config` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Config), Rc::new(Config))
}

/// `sources` の既定の値（`main/docs/config.md`「形」の鍵 `sources`）。
fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

fn loaded(sources: Vec<String>, diagnostics: Vec<Diagnostic>) -> Loaded {
    Loaded {
        file: None,
        sources,
        plugin_dirs: vec![],
        vocabularies: vec![],
        transpilers: vec![],
        diagnostics,
    }
}

/// 断る中身の診断: 重さは error、コードは `CFG_REQ3`、ファイルは、受け取ったファイルのパスで、位置を持たない
/// （`spec/config.hozo` の頭のコメント）。
fn rejected(path: &str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: "CFG_REQ3".to_string(),
        message,
        file: Some(path.to_string()),
        range: None,
    }
}

/// `hozo.toml` の中身から、`[hozo].sources` を読む。テーブル `hozo` か、鍵 `sources` がなければ `None`
/// （`Requirement.CONFIG_REQ2`）。断る中身（`Requirement.CONFIG_REQ3`、`CONFIG_REQ4`）なら、診断のメッセージ。
fn sources(content: &str) -> Result<Option<Vec<String>>, String> {
    let root: toml::Table = content
        .parse()
        .map_err(|e: toml::de::Error| format!("TOML として読めない: {}", e.message()))?;
    let Some(hozo) = root.get("hozo") else {
        return Ok(None);
    };
    let toml::Value::Table(hozo) = hozo else {
        return Err("`hozo` が、テーブルでない".to_string());
    };
    let Some(sources) = hozo.get("sources") else {
        return Ok(None);
    };
    let strings = sources.as_array().and_then(|items| {
        items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect::<Option<Vec<String>>>()
    });
    strings
        .map(Some)
        .ok_or_else(|| "`hozo.sources` が、文字列の配列でない".to_string())
}
