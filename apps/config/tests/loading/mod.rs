//! 設定のファイルを読み、その結果を確かめる補助。

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_config::generated::Loaded;
use hozo_ir::generated::{Options, TranspilerOptions};
use hozo_lint::generated::{Level, Limits, Setting};

/// 受け取ったファイルのパス。診断のファイルが、決まった名前（`hozo.toml`）でなく、受け取ったパスであることが分かる値にする。
pub(crate) const PATH: &str = "conf/project.toml";

/// 既定の `sources`（`plugins/language/spec/config.hozo`「形」の鍵 `sources`）。
pub(crate) fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

/// 既定の上限（`Requirement.CONFIG_REQ11`）。
pub(crate) fn default_limits() -> Limits {
    limits(5, 3)
}

pub(crate) fn limits(max_bindings: i64, max_nesting: i64) -> Limits {
    Limits {
        max_bindings,
        max_nesting,
    }
}

pub(crate) fn setting(key: &str, level: Level) -> Setting {
    Setting {
        key: key.to_string(),
        level,
    }
}

/// `hozo.toml` の中身 `content` の、上限が `want` で、診断がないことを確かめる。
pub(crate) fn assert_limits(content: &str, want: Limits) {
    let got = load(content);
    assert_eq!(got.limits, want, "content: {content:?}");
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// `hozo.toml` の中身 `content` の、規則の重さの設定が `want` で、診断がないことを確かめる。
pub(crate) fn assert_settings(content: &str, want: &[Setting]) {
    let got = load(content);
    assert_eq!(got.settings, want, "content: {content:?}");
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// オプション: 名前ごとに、値。
pub(crate) fn valued(each: &[(&str, serde_json::Value)]) -> TranspilerOptions {
    let table = |value: &serde_json::Value| {
        Options(value.as_object().unwrap().clone().into_iter().collect())
    };
    let each = each.iter();
    TranspilerOptions(
        each.map(|(name, value)| (name.to_string(), table(value)))
            .collect(),
    )
}

/// オプション: 名前ごとに、空のテーブル。
pub(crate) fn tables(names: &[&str]) -> TranspilerOptions {
    let each = names.iter();
    TranspilerOptions(
        each.map(|name| (name.to_string(), Options(Default::default())))
            .collect(),
    )
}

pub(crate) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

/// 設定のファイルの中身 `content` を、パス `PATH` のファイルとして読む。
pub(crate) fn load(content: &str) -> Loaded {
    load_file(Some(SourceFile {
        path: PATH.to_string(),
        content: content.to_string(),
    }))
}

pub(crate) fn load_file(file: Option<SourceFile>) -> Loaded {
    match hozo_config::ops().load(&file) {
        Ok(loaded) => loaded,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 診断のない結果で、`sources` が `want` であることを確かめる。
pub(crate) fn assert_accepted(content: &str, want: &[&str]) {
    let got = load(content);
    assert_eq!(got.sources, strings(want), "content: {content:?}");
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// 診断 `d` が、重さ error、コード `code`、ファイル `file` で、位置を持たず、メッセージが空でないことを確かめる。
pub(crate) fn assert_diagnostic(d: &Diagnostic, code: &str, file: &str) {
    assert!(!d.message.is_empty(), "the message is empty: {d:?}");
    assert_eq!(
        *d,
        Diagnostic {
            severity: Severity::Error,
            code: code.to_string(),
            message: d.message.clone(),
            file: Some(file.to_string()),
            range: None,
        }
    );
}

/// 診断 `got` が、`want`（コードとファイル）と、数も含めて同じであることを確かめる。並びは、比べない。
pub(crate) fn assert_diagnostics(got: &[Diagnostic], want: &[(&str, &str)]) {
    assert_eq!(got.len(), want.len(), "diagnostics: {got:#?}");
    let mut got: Vec<&Diagnostic> = got.iter().collect();
    got.sort_by(|a, b| (&a.code, &a.file).cmp(&(&b.code, &b.file)));
    let mut want = want.to_vec();
    want.sort_unstable();
    for (d, (code, file)) in got.iter().zip(want) {
        assert_diagnostic(d, code, file);
    }
}

/// `hozo.toml` の中身 `content` の、`pluginDirs`、`vocabularies` が、`want` で、診断がないことを確かめる。
pub(crate) fn assert_keys(content: &str, want: (&[&str], &[&str])) {
    let got = load(content);
    let keys = (got.plugin_dirs, got.vocabularies);
    assert_eq!(
        keys,
        (strings(want.0), strings(want.1)),
        "content: {content:?}"
    );
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}
