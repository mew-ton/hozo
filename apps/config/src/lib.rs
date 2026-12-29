//! 設定（`hozo.toml`・プラグインマニフェスト）の読み込み。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_runtime::Error;

use cases::*;

#[rustfmt::skip]
pub mod generated;
mod cases;
mod homes;
mod leaves;
mod manifest;
mod outputs;
mod projects;
mod units;

use generated::{
    Abroad, Blocked, Declared, Home, Homeless, Imported, Launchable, Loaded, Manifest, Other,
    Overlap, Reach, Resolved, Ring, Scoped, Unit, VocabularyFile,
};
use hozo_ir::generated::{NamespaceConfigs, TranspilerOptions};
use hozo_lint::generated::{Level, Limits, Setting};

pub struct Config;

/// `/` か `\\` で始まるか、英字一つと `:` で始まる綴り（Windows のドライブ）。OS によらない（CONFIG_REQ2）。
pub fn is_absolute(written: &str) -> bool {
    match written.as_bytes() {
        [b'/' | b'\\', ..] => true,
        [letter, b':', ..] => letter.is_ascii_alphabetic(),
        _ => false,
    }
}

/// 絶対パスを書いた鍵 `place` の診断の文（CFG_REQ3）。
pub(crate) fn absolute_message(place: &str, written: &str) -> String {
    format!("{place} の {written:?} が、絶対パス（プロジェクトのルートからの相対パスで書く）")
}

pub fn ops() -> generated::Impl {
    let config = Rc::new(Config);
    generated::Impl::new(
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config,
    )
}

pub(crate) fn strings(value: &toml::Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}
