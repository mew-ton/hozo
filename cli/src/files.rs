//! 作業ディレクトリから相対パスで指す通常ファイルの読み書き（状態 `hozo.cli.files`）。

mod paths;
mod state;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use glob::{MatchOptions, Pattern};
use hozo_common::generated::SourceFile;
use hozo_config::generated::{Imported, VocabularyFile};
use hozo_coverage::generated::{Placed, Source};
use hozo_runtime::Error;

use crate::emitting::{beneath, RECORD};
use crate::generated::{FilesState, Located, Record, Stale};

use paths::*;
use state::*;

/// 作業ディレクトリから相対パスで指す通常ファイル（問い合わせごとに読み直す）。
pub(crate) struct Files {
    root: PathBuf,
    /// ディスクの中身より優先する中身（絶対パスの要素の並びごと）。
    overlay: Rc<HashMap<Vec<OsString>, String>>,
}

/// OS のパスの綴りを、`/` 区切りにする。Windows では、`\` を `/` に替え、頭の `\\?\` を除く。
pub(crate) fn slashed(path: &Path) -> String {
    let text = path.to_string_lossy();
    if !cfg!(windows) {
        return text.into_owned();
    }
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    plain.replace('\\', "/")
}

/// `*`・`?`・`[...]` は `/` を越えず、`.` 始まりの名前にも一致させる。
pub(crate) const OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// `./`・余分な `/`・`a/..` を畳む（先頭の `..` は残す）。`/` 始まりや空になる glob は `None`。
pub(crate) fn folded(pattern: &str) -> Option<String> {
    if pattern.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in pattern.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}
