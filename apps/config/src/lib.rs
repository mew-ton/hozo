//! 設定。設計は `spec/config.hozo`。

use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_runtime::Error;

#[rustfmt::skip]
pub mod generated;

use generated::Loaded;

/// 葉の実装。
pub struct Config;

/// 名前空間 `hozo.config` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Config))
}

impl generated::Leaves for Config {
    fn load(&self, file: &Option<SourceFile>) -> Result<Loaded, Error> {
        let Some(file) = file else {
            return Ok(loaded(default_sources(), None));
        };
        Ok(match sources(&file.content) {
            Ok(sources) => loaded(sources.unwrap_or_else(default_sources), None),
            Err(message) => loaded(default_sources(), Some(rejected(&file.path, message))),
        })
    }
}

fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

fn loaded(sources: Vec<String>, diagnostic: Option<Diagnostic>) -> Loaded {
    Loaded {
        sources,
        diagnostics: diagnostic.into_iter().collect(),
    }
}

fn rejected(path: &str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: "CFG_REQ3".to_string(),
        message,
        file: Some(path.to_string()),
        range: None,
    }
}

/// `[hozo].sources` の値。書いてなければ `None`。断る中身なら、診断のメッセージ。
fn sources(content: &str) -> Result<Option<Vec<String>>, String> {
    let table: toml::Table = content
        .parse()
        .map_err(|e: toml::de::Error| format!("TOML として読めない: {}", e.message()))?;
    let Some(hozo) = table.get("hozo") else {
        return Ok(None);
    };
    let Some(hozo) = hozo.as_table() else {
        return Err(format!(
            "hozo はテーブルでなければならない（{}）",
            hozo.type_str()
        ));
    };
    let Some(value) = hozo.get("sources") else {
        return Ok(None);
    };
    let wrong = || {
        format!(
            "hozo.sources は文字列の配列でなければならない（{}）",
            value.type_str()
        )
    };
    let items = value.as_array().ok_or_else(wrong)?;
    items
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect::<Option<Vec<String>>>()
        .map(Some)
        .ok_or_else(wrong)
}
