//! リポジトリのプロジェクトのテスト: `hozo.toml` を持つプロジェクトを作業ディレクトリにして、実行ファイル `hozoc` の
//! `build --no-emit` を走らせ、error の診断がないことを確かめる。
//!
//! - リポジトリの `plugins/` は、環境変数 `HOZO_PLUGIN_PATH` で渡す。
//! - 終了コードは、0。標準エラーは、空。標準出力の最後の行は、`0 errors, ` で始まる。

use std::path::{Path, PathBuf};
use std::process::Command;

const PROJECTS: &[&str] = &[
    ".",
    "apps/analyzer",
    "apps/common",
    "apps/config",
    "apps/lint",
    "brand",
    "cli",
    "main",
    "plugins/browser",
    "plugins/cli",
    "plugins/db",
    "plugins/design",
    "plugins/fs",
    "plugins/go",
    "plugins/go-cli",
    "plugins/go-design",
    "plugins/go-http",
    "plugins/go-sqlite",
    "plugins/go-valid",
    "plugins/http",
    "plugins/l10n",
    "plugins/language",
    "plugins/rust",
    "plugins/rust-cli",
    "plugins/rust-design",
    "plugins/rust-valid",
    "plugins/ui",
    "plugins/valid",
    "tests/samples/order-app",
    "tests/samples/shop-server",
    "web/ide",
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn projects_have_no_errors() {
    let plugins = repository().join("plugins").canonicalize().unwrap();
    let mut failures = Vec::new();
    for name in PROJECTS {
        let output = Command::new(env!("CARGO_BIN_EXE_hozoc"))
            .args(["build", "--no-emit"])
            .current_dir(repository().join(name))
            .env("HOZO_PLUGIN_PATH", &plugins)
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        let summary = stdout.lines().last().unwrap_or_default();
        if output.status.code() != Some(0)
            || !summary.starts_with("0 errors, ")
            || !stderr.is_empty()
        {
            failures.push(format!(
                "{name}: {}\n--- stdout\n{stdout}--- stderr\n{stderr}",
                output.status
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `PROJECTS` が、リポジトリの `hozo.toml` のうち、テストの入力（`testdata`、`tests/rules`、コーパス）でないものと、同じであること。
#[test]
fn projects_are_all_listed() {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let skipped = [
            "target",
            "node_modules",
            "testdata",
            "corpus",
            "rules",
            ".git",
        ];
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() && !skipped.contains(&name.to_str().unwrap_or_default()) {
                walk(&path, found);
            } else if name == "hozo.toml" {
                found.push(dir.to_path_buf());
            }
        }
    }
    let root = repository().canonicalize().unwrap();
    let mut found = Vec::new();
    walk(&root, &mut found);
    let mut found: Vec<String> = found
        .iter()
        .map(
            |dir| match dir.strip_prefix(&root).unwrap().to_str().unwrap() {
                "" => ".".to_string(),
                relative => relative.to_string(),
            },
        )
        .collect();
    found.sort();
    let mut listed: Vec<String> = PROJECTS.iter().map(ToString::to_string).collect();
    listed.sort();
    assert_eq!(found, listed);
}
