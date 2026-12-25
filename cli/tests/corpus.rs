//! コーパスのテスト: コーパス（`main/tests/corpus/<名前>/`）を作業ディレクトリにして、実行ファイル `hozoc` の
//! `build --no-emit` を走らせ、標準出力が、期待出力（`testdata/expected/check.txt`）と、同じであることを確かめる。
//!
//! - リポジトリの `plugins/` は、環境変数 `HOZO_PLUGIN_PATH` で渡す。
//! - 終了コードは、0。標準エラーは、空。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CORPORA: &[&str] = &["calls", "design", "model", "state", "units", "view"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn corpora_match_expected_check() {
    let plugins = repository().join("plugins").canonicalize().unwrap();
    let mut failures = Vec::new();
    for name in CORPORA {
        let root = repository().join("main/tests/corpus").join(name);
        let want = fs::read_to_string(root.join("testdata/expected/check.txt")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_hozoc"))
            .args(["build", "--no-emit"])
            .current_dir(&root)
            .env("HOZO_PLUGIN_PATH", &plugins)
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        if output.status.code() != Some(0) || stdout != want || !stderr.is_empty() {
            failures.push(format!(
                "{name}: {}\n--- stdout\n{stdout}--- stderr\n{stderr}--- want\n{want}",
                output.status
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
