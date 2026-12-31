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
    "apps/coverage",
    "apps/lint",
    "apps/plugin-host",
    "apps/transpile",
    "brand",
    "cli",
    "plugins/browser",
    "plugins/cli",
    "plugins/db",
    "plugins/design",
    "plugins/fs",
    "plugins/go",
    "plugins/go-cli",
    "plugins/go-design",
    "plugins/go-http-server",
    "plugins/go-sqlite",
    "plugins/go-valid",
    "plugins/http",
    "plugins/l10n",
    "plugins/language",
    "plugins/lean",
    "plugins/playwright",
    "plugins/playwright-cli-driver",
    "plugins/playwright-http-driver",
    "plugins/playwright-web-driver",
    "plugins/rust",
    "plugins/rust-cli",
    "plugins/rust-design",
    "plugins/rust-valid",
    "plugins/ts",
    "plugins/ts-sqlite",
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

/// `PROJECTS` が、リポジトリの `hozo.toml` のあるディレクトリのうち、テストの入力（`testdata` の下、規則の例、コーパス）と、
/// `.` で始まるディレクトリの下でないものと、同じであること。
#[test]
fn every_project_is_listed() {
    /// テストの入力を置く、リポジトリのルートからのディレクトリ。
    const INPUTS: &[&str] = &["apps/lint/tests/rules", "cli/tests/corpus"];
    fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_str().unwrap_or_default();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            let skipped = ["target", "node_modules", "testdata"].contains(&name)
                || name.starts_with('.')
                || INPUTS.contains(&relative.as_str());
            if entry.file_type().unwrap().is_dir() {
                if !skipped {
                    walk(root, &path, found);
                }
            } else if name == "hozo.toml" {
                let project = dir.strip_prefix(root).unwrap().to_str().unwrap();
                let project = project.replace('\\', "/");
                found.push(if project.is_empty() {
                    ".".to_string()
                } else {
                    project
                });
            }
        }
    }
    let root = repository().canonicalize().unwrap();
    let mut found = Vec::new();
    walk(&root, &root, &mut found);
    found.sort();
    let mut listed: Vec<String> = PROJECTS.iter().map(ToString::to_string).collect();
    listed.sort();
    assert_eq!(found, listed);
}
