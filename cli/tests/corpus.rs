//! コーパスのテスト: コーパス（`main/tests/corpus/<名前>/`）を作業ディレクトリにして、`build --no-emit` を、`hozoc::run` で
//! 走らせ、表示が、期待出力（`testdata/expected/check.txt`）と、同じであることを確かめる。IR 生成と、リンターは、本物を渡す。
//!
//! - リポジトリの `plugins/` は、環境変数 `HOZO_PLUGIN_PATH` で渡す。
//! - 終了コードは、0。

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// コーパスの名前。
const CORPORA: &[&str] = &["calls", "design", "model", "state", "units", "view"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn corpora_match_expected_check() {
    let plugins = repository().join("plugins").canonicalize().unwrap();
    let plugins = plugins.to_str().unwrap().to_string();
    let mut failures = Vec::new();
    for name in CORPORA {
        let root = repository().join("main/tests/corpus").join(name);
        let want = fs::read_to_string(root.join("testdata/expected/check.txt")).unwrap();
        let args = ["build".to_string(), "--no-emit".to_string()];
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let exit = hozoc::run(
            &root,
            Rc::new(hozo_analyzer::ops()),
            Rc::new(hozo_lint::ops()),
            &args,
            &|variable| (variable == "HOZO_PLUGIN_PATH").then(|| plugins.clone()),
            &mut stdout,
            &mut stderr,
        );
        let stdout = String::from_utf8(stdout).unwrap();
        let stderr = String::from_utf8(stderr).unwrap();
        if exit != 0 || stdout != want || !stderr.is_empty() {
            failures.push(format!(
                "{name}: exit {exit}\n--- stdout\n{stdout}--- stderr\n{stderr}--- want\n{want}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_corpus_is_listed() {
    let mut found: Vec<String> = fs::read_dir(repository().join("main/tests/corpus"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    assert_eq!(found, CORPORA);
}
