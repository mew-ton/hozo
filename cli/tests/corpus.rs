//! コーパスのテスト: コーパス（`cli/tests/corpus/<名前>/`）を作業ディレクトリにして、実行ファイル `hozoc` を走らせる。
//!
//! - `build --no-emit` の標準出力が、期待出力（`testdata/expected/check.txt`）と、同じ。
//! - `build` が書いたファイルの木が、期待出力（`testdata/expected/emit/`）と、同じ。期待出力のないコーパスは、何も書かない。
//!   書くので、コーパスの写しの中で走らせる。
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
        let root = repository().join("cli/tests/corpus").join(name);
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

/// `dir` の下の、普通のファイルの、`dir` からのパスと、中身。パスの辞書順。
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, prefix: &str, found: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let entry = entry.unwrap();
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&entry.path(), &format!("{name}/"), found);
            } else if kind.is_file() {
                found.push((name, fs::read(entry.path()).unwrap()));
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, "", &mut found);
    found.sort();
    found
}

#[test]
fn corpora_match_expected_emit() {
    let plugins = repository().join("plugins").canonicalize().unwrap();
    let mut failures = Vec::new();
    for name in CORPORA {
        let root = repository().join("cli/tests/corpus").join(name);
        let copy = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("corpus")
            .join(name);
        let _ = fs::remove_dir_all(&copy);
        let sources = tree(&root).into_iter();
        for (path, content) in sources.filter(|(path, _)| !path.starts_with("testdata/")) {
            fs::create_dir_all(copy.join(&path).parent().unwrap()).unwrap();
            fs::write(copy.join(&path), content).unwrap();
        }
        let before = tree(&copy);
        let output = Command::new(env!("CARGO_BIN_EXE_hozoc"))
            .arg("build")
            .current_dir(&copy)
            .env("HOZO_PLUGIN_PATH", &plugins)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        let mut want = tree(&root.join("testdata/expected/emit"));
        want.extend(before);
        want.sort();
        let got = tree(&copy);
        // 写しの Go のパッケージを、リポジトリの Go のテストに拾わせない。
        fs::remove_dir_all(&copy).unwrap();
        if output.status.code() != Some(0) || !stderr.is_empty() {
            failures.push(format!("{name}: {}\n--- stderr\n{stderr}", output.status));
        }
        let paths = |files: &[(String, Vec<u8>)]| -> Vec<String> {
            files.iter().map(|(path, _)| path.clone()).collect()
        };
        if paths(&got) != paths(&want) {
            failures.push(format!(
                "{name}: files {:?}, want {:?}",
                paths(&got),
                paths(&want)
            ));
        }
        for ((path, content), (_, wanted)) in got.iter().zip(&want) {
            if content != wanted {
                failures.push(format!("{name}: {path} differs from the expected output"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_corpus_is_listed() {
    let mut found: Vec<String> = fs::read_dir(repository().join("cli/tests/corpus"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    assert_eq!(found, CORPORA);
}
