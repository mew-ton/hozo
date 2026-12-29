//! 手で書く Rust のファイルの行数の上限。Go のファイルは golangci-lint（revive の file-length-limit）が見る。

use std::fs;
use std::path::Path;

const MAX_LINES: usize = 500;

/// リポジトリの手で書く `.rs` が、`MAX_LINES` 行を超えないこと。生成したファイル（先頭が `// Code generated`）と、
/// テストの入力と期待出力（testdata、サンプル、コーパス）は、数えない。
#[test]
fn rust_files_stay_within_max_lines() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut over = Vec::new();
    walk(&root, &root, &mut over);
    assert!(
        over.is_empty(),
        "{MAX_LINES} 行を超えたファイル。分ける:\n{}",
        over.join("\n")
    );
}

fn walk(root: &Path, dir: &Path, over: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let name = path.file_name().unwrap().to_string_lossy();
        if entry.file_type().unwrap().is_dir() {
            let skipped = name.starts_with('.')
                || ["target", "node_modules", "testdata"].contains(&name.as_ref())
                || ["tests/samples", "cli/tests/corpus"].contains(&rel.as_str());
            if !skipped {
                walk(root, &path, over);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            let lines = text.matches('\n').count();
            if !text.starts_with("// Code generated") && lines > MAX_LINES {
                over.push(format!("{rel}: {lines} 行"));
            }
        }
    }
}
