//! 規則のテストの例（`apps/lint/tests/rules/`）のうち、設定の `projects` か `imports` を書く例を、例のディレクトリを作業
//! ディレクトリにして、`hozoc build --no-emit` で確かめる。IR 生成と、リンターは、本物を渡す。
//!
//! 期待は、例のファイルの注釈（`# ERROR: <コード>`、`// ERROR: <コード>`、`// WARN: <コード>`）: 表示した診断の、重さと
//! コードの組が、注釈の組と、数も含めて同じ。終了コードは、error の注釈があれば 2（どの注釈も、設定の規則）、なければ 0。

use std::fs;
use std::path::Path;
use std::rc::Rc;

use hozo_common::generated::SourceFile;

/// 規則のテストの例の、ルート。
const RULES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../apps/lint/tests/rules");

/// 確かめる例（`<コード>/<例の名前>`）: 例のディレクトリの `hozo.toml` が、`projects` か `imports` を書く例の、すべて。
fn examples() -> Vec<String> {
    let dirs = |dir: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let mut found = Vec::new();
    for code in dirs(Path::new(RULES)) {
        for name in dirs(&Path::new(RULES).join(&code)) {
            let path = Path::new(RULES).join(&code).join(&name).join("hozo.toml");
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let file = SourceFile {
                path: "hozo.toml".to_string(),
                content,
            };
            let Ok(loaded) = hozo_config::ops().load(&Some(file)) else {
                continue;
            };
            if !loaded.projects.is_empty() || !loaded.imports.is_empty() {
                found.push(format!("{code}/{name}"));
            }
        }
    }
    found
}

/// 重さ（`error`、`warning`）と、コード。
type Found = (String, String);

/// 一行の注釈: `ERROR: A, B` は error を、`WARN: A` は warning を、コードごとに一つ。注釈でないコメントは、読まない。
fn annotated(line: &str) -> Vec<Found> {
    let comment = ["// ", "# "]
        .iter()
        .find_map(|mark| line.rfind(mark).map(|at| &line[at + mark.len()..]));
    let Some(comment) = comment else {
        return Vec::new();
    };
    let (severity, codes) = if let Some(codes) = comment.strip_prefix("ERROR: ") {
        ("error", codes)
    } else if let Some(codes) = comment.strip_prefix("WARN: ") {
        ("warning", codes)
    } else {
        return Vec::new();
    };
    codes
        .split(',')
        .map(|code| (severity.to_string(), code.trim().to_string()))
        .collect()
}

/// ディレクトリ `dir` の下の、すべてのファイルの注釈。
fn annotations(dir: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            found.extend(annotations(&path));
        } else {
            let content = fs::read_to_string(&path).unwrap();
            found.extend(content.lines().flat_map(annotated));
        }
    }
    found
}

/// 表示した一行の、重さとコード（`a.hozo:1:1: error[RES_REQ1]: …`）。件数の行は、ない。
fn shown(line: &str) -> Option<Found> {
    ["error", "warning"].iter().find_map(|severity| {
        let (_, rest) = line.split_once(&format!(": {severity}["))?;
        let (code, _) = rest.split_once("]: ")?;
        Some((severity.to_string(), code.to_string()))
    })
}

#[test]
fn annotations_are_read() {
    let found = |severity: &str, code: &str| (severity.to_string(), code.to_string());
    assert_eq!(
        annotated("# ERROR: CFG_REQ22"),
        vec![found("error", "CFG_REQ22")]
    );
    assert_eq!(
        annotated("fn f(); // ERROR: REL_REQ3, WIRE_REQ3"),
        vec![found("error", "REL_REQ3"), found("error", "WIRE_REQ3")]
    );
    assert_eq!(
        annotated("fn g(); // WARN: EFF_REQ2"),
        vec![found("warning", "EFF_REQ2")]
    );
    assert_eq!(
        annotated("# other/ に hozo.toml がない → CFG_REQ22"),
        vec![]
    );
    assert_eq!(annotated("projects = [\"other\"]"), vec![]);
    assert_eq!(
        shown("hozo.toml: error[CFG_REQ22]: 読めない"),
        Some(found("error", "CFG_REQ22"))
    );
    assert_eq!(
        shown("a.hozo:1:1: warning[EFF_REQ2]: 多い"),
        Some(found("warning", "EFF_REQ2"))
    );
    assert_eq!(shown("1 error, 0 warnings"), None);
}

#[test]
fn examples_reading_elsewhere() {
    let examples = examples();
    assert!(
        examples.contains(&"CFG_REQ22/ng_1".to_string())
            && examples.contains(&"CFG_REQ24/ok_1".to_string()),
        "{examples:?}"
    );
    for example in &examples {
        let dir = Path::new(RULES).join(example);
        let mut want = annotations(&dir);
        want.sort();
        let args = ["build".to_string(), "--no-emit".to_string()];
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let code = hozoc::run(
            &dir,
            Rc::new(hozo_analyzer::ops()),
            Rc::new(hozo_lint::ops()),
            &args,
            &mut stdout,
            &mut stderr,
        );
        let output = format!(
            "{}{}",
            String::from_utf8(stdout).unwrap(),
            String::from_utf8(stderr).unwrap()
        );
        let mut got: Vec<Found> = output.lines().filter_map(shown).collect();
        got.sort();
        assert_eq!(got, want, "{example}\n{output}");
        let failed = want.iter().any(|(severity, _)| severity == "error");
        assert_eq!(code, if failed { 2 } else { 0 }, "{example}\n{output}");
    }
}
