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
            return Ok(defaults(vec![]));
        };
        Ok(match sources(&file.content) {
            Ok(Some(sources)) => Loaded {
                sources,
                diagnostics: vec![],
            },
            Ok(None) => defaults(vec![]),
            Err(message) => defaults(vec![Diagnostic {
                severity: Severity::Error,
                code: "CFG_REQ3".to_string(),
                message,
                file: Some(file.path.clone()),
                range: None,
            }]),
        })
    }
}

/// 既定の値の設定（`main/docs/config.md`「形」の鍵 `sources`）と、診断。
fn defaults(diagnostics: Vec<Diagnostic>) -> Loaded {
    Loaded {
        sources: vec!["**/*.hozo".to_string()],
        diagnostics,
    }
}

/// 中身 `content` の `[hozo].sources`。テーブル `hozo` か、鍵 `sources` がなければ `None`。断る中身なら、診断のメッセージ。
fn sources(content: &str) -> Result<Option<Vec<String>>, String> {
    let root: toml::Table = content
        .parse()
        .map_err(|e: toml::de::Error| format!("TOML として読めない: {}", e.message()))?;
    let Some(hozo) = root.get("hozo") else {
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
    let Some(items) = value.as_array() else {
        return Err(format!(
            "hozo.sources は文字列の配列でなければならない（{}）",
            value.type_str()
        ));
    };
    let mut sources = Vec::with_capacity(items.len());
    for item in items {
        let Some(glob) = item.as_str() else {
            return Err(format!(
                "hozo.sources は文字列の配列でなければならない（要素が {}）",
                item.type_str()
            ));
        };
        sources.push(glob.to_string());
    }
    Ok(Some(sources))
}
