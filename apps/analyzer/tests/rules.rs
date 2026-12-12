//! 規則ごとのテストの例（`main/tests/rules/<エラーコード>/`）を、IR 生成のクレートに当てる（決定 REPO_ADR176、REPO_ADR179）。
//!
//! - 通すエラーコードの一覧は、`passing!`。一覧のコードごとに、テストが一つで、その中のケースが、例一つ
//!   （ケースの名前は `<エラーコード>/<例の名前>`）。
//! - 例は、ファイル一つ（`ng_1.hozo`）か、ディレクトリ一つ（`ng_1/`）。規則のディレクトリの `plugins/` は、例ではない。
//! - ファイルの例は、そのファイル一つを、ディレクトリの例は、直下の `.hozo` のすべてを、名前の順に、一度の op
//!   `hozo.analyzer.parse` に渡す。渡すパスは、ファイルの名前（`a.hozo`）。
//! - 返った診断を、例の注釈と、「ファイル、行、重さ、エラーコード」の組の集合で比べる。一覧にないコードの組は、どちらからも
//!   外す。
//! - 例の注釈の書き方の持ち主は、`docs/testing.md`「規則ごとのテスト」。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_runtime::testing::Suite;

/// 通すエラーコードの一覧と、コードごとのテスト。`<テストの名前> => "<エラーコード>"` を並べる。
macro_rules! passing {
    ($($test:ident => $code:literal),* $(,)?) => {
        /// 通すエラーコードの一覧。
        const PASSING: &[&str] = &[$($code),*];

        $(
            #[test]
            fn $test() {
                run_examples($code);
            }
        )*
    };
}

passing! {
    syn_req1 => "SYN_REQ1",
    syn_req2 => "SYN_REQ2",
    syn_req3 => "SYN_REQ3",
    lit_req1 => "LIT_REQ1",
    res_req6 => "RES_REQ6",
    res_req7 => "RES_REQ7",
}

/// 比べる組: ファイル、行、重さ、エラーコード。ファイルか位置を持たない診断は、その所が `None`。
type Found = (Option<String>, Option<i64>, &'static str, String);

/// 規則ごとのテストの例の置き場。
fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../main/tests/rules")
}

/// 例一つ: 名前と、渡すファイル（名前と中身。名前の順）。
struct Example {
    name: String,
    files: Vec<(String, String)>,
}

/// ディレクトリ `dir` の直下の、名前（名前の順）。
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// ディレクトリ `dir` の直下の `.hozo` のファイル（名前と中身。名前の順）。
fn hozo_files(dir: &Path) -> Vec<(String, String)> {
    names_in(dir)
        .into_iter()
        .filter(|name| name.ends_with(".hozo") && dir.join(name).is_file())
        .map(|name| {
            let content = fs::read_to_string(dir.join(&name)).unwrap();
            (name, content)
        })
        .collect()
}

/// エラーコード `code` のディレクトリの例: 直下の `.hozo` のファイルと、`plugins` のほかのディレクトリ。
fn examples(code: &str) -> Vec<Example> {
    let dir = rules_dir().join(code);
    let mut examples = Vec::new();
    for name in names_in(&dir) {
        let path = dir.join(&name);
        if path.is_dir() && name != "plugins" {
            let files = hozo_files(&path);
            assert!(!files.is_empty(), "{}: no .hozo files", path.display());
            examples.push(Example { name, files });
        } else if path.is_file() && name.ends_with(".hozo") {
            let content = fs::read_to_string(&path).unwrap();
            examples.push(Example {
                name: name.clone(),
                files: vec![(name, content)],
            });
        }
    }
    assert!(!examples.is_empty(), "{}: no examples", dir.display());
    examples
}

/// エラーコード `code` の例を、一つずつ、ケースにして走らせる。
fn run_examples(code: &str) {
    let mut suite = Suite::new();
    for example in examples(code) {
        suite.case(&format!("{code}/{}", example.name), || {
            check_example(code, &example);
        });
    }
    suite.finish();
}

/// 例一つを確かめる: 返った診断の組の集合が、注釈の組の集合と同じ。
fn check_example(code: &str, example: &Example) {
    let name = &example.name;
    let want: BTreeSet<Found> = example
        .files
        .iter()
        .flat_map(|(file, content)| annotations(file, content))
        .filter(|found| PASSING.contains(&found.3.as_str()))
        .collect();
    let files: Vec<SourceFile> = example
        .files
        .iter()
        .map(|(file, content)| SourceFile {
            path: file.clone(),
            content: content.clone(),
        })
        .collect();
    let got: BTreeSet<Found> = match hozo_analyzer::ops().parse(&files) {
        Ok(diagnostics) => diagnostics
            .iter()
            .map(found)
            .filter(|found| PASSING.contains(&found.3.as_str()))
            .collect(),
        Err(err) => panic!("{code}/{name}: want no error, got {err}"),
    };
    let missing: Vec<&Found> = want.difference(&got).collect();
    let unexpected: Vec<&Found> = got.difference(&want).collect();
    assert!(
        missing.is_empty() && unexpected.is_empty(),
        "{code}/{name}\n  missing (annotated, not returned): {missing:?}\n  unexpected (returned, not annotated): {unexpected:?}"
    );
}

/// 診断一つの、比べる組。
fn found(diagnostic: &Diagnostic) -> Found {
    (
        diagnostic.file.clone(),
        diagnostic.range.as_ref().map(|range| range.start.line),
        severity_name(&diagnostic.severity),
        diagnostic.code.clone(),
    )
}

fn severity_name(severity: &Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

/// 例の注釈が言う、期待する組。`name` は、例のファイルの名前。
///
/// 注釈は、コメントの頭（`//`）に続く `ERROR: A, B` か `WARN: A`。指す行は、注釈のある行。`ERROR(-2): A` は、注釈のある行から
/// 数えた行、`ERROR(<ファイル>:<行>): A` は、別のファイルの行を指す。
fn annotations(name: &str, content: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let here = i64::try_from(index).unwrap() + 1;
        for (at, _) in line.match_indices("//") {
            if let Some(annotation) = annotation(line[at + 2..].trim_start()) {
                let (file, line_number) = match annotation.target {
                    Target::Here => (name.to_string(), here),
                    Target::Relative(offset) => (name.to_string(), here + offset),
                    Target::Other(file, line_number) => (file, line_number),
                };
                for code in annotation.codes {
                    found.push((
                        Some(file.clone()),
                        Some(line_number),
                        annotation.severity,
                        code,
                    ));
                }
            }
        }
    }
    found
}

/// 注釈一つ。
struct Annotation {
    severity: &'static str,
    target: Target,
    codes: Vec<String>,
}

/// 注釈が指す行。
enum Target {
    /// 注釈のある行
    Here,
    /// 注釈のある行から数えた行
    Relative(i64),
    /// 別のファイルの行
    Other(String, i64),
}

/// コメントの頭の後ろ `text` を、注釈として読む。注釈でなければ `None`。
fn annotation(text: &str) -> Option<Annotation> {
    let (severity, rest) = match text.strip_prefix("ERROR") {
        Some(rest) => ("error", rest),
        None => ("warning", text.strip_prefix("WARN")?),
    };
    let (target, rest) = match rest.strip_prefix('(') {
        Some(inner) => {
            let (target, rest) = inner.split_once(')')?;
            (parse_target(target)?, rest)
        }
        None => (Target::Here, rest),
    };
    let rest = rest.strip_prefix(':')?;
    let mut codes = Vec::new();
    for part in rest.split(',') {
        let part = part.trim_start();
        let end = part
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-'))
            .unwrap_or(part.len());
        if end == 0 {
            break;
        }
        codes.push(part[..end].to_string());
        if !part[end..].trim_start().is_empty() {
            break;
        }
    }
    if codes.is_empty() {
        return None;
    }
    Some(Annotation {
        severity,
        target,
        codes,
    })
}

/// 注釈の丸括弧の中: `-2`、`+1`（注釈のある行から数えた行）か、`<ファイル>:<行>`。
fn parse_target(text: &str) -> Option<Target> {
    if text.starts_with(['+', '-']) {
        return text.parse().ok().map(Target::Relative);
    }
    let (file, line) = text.rsplit_once(':')?;
    Some(Target::Other(file.to_string(), line.parse().ok()?))
}

/// 注釈の読み方: 行の末尾の注釈、コードの並び、数えた行、別のファイルの行。注釈でないコメントは、読まない。
#[test]
fn annotations_are_read() {
    let content = [
        "// SYN_REQ3（文法で閉じる）: 説明の行は、注釈ではない",
        "model A { x: ; }   // ERROR: SYN_REQ3",
        "fn f();            // ERROR: REL_REQ3, WIRE_REQ3",
        "fn g();            // WARN: EFF_REQ2",
        "/** 説明 */",
        "model B { } // ERROR(-1): SYN_REQ3",
        "model C { } // ERROR(hozo:plugin/v/v.hozo:2): NS_REQ3",
    ]
    .join("\n");
    let file = || Some("ng_1.hozo".to_string());
    assert_eq!(
        annotations("ng_1.hozo", &content),
        vec![
            (file(), Some(2), "error", "SYN_REQ3".to_string()),
            (file(), Some(3), "error", "REL_REQ3".to_string()),
            (file(), Some(3), "error", "WIRE_REQ3".to_string()),
            (file(), Some(4), "warning", "EFF_REQ2".to_string()),
            (file(), Some(5), "error", "SYN_REQ3".to_string()),
            (
                Some("hozo:plugin/v/v.hozo".to_string()),
                Some(2),
                "error",
                "NS_REQ3".to_string()
            ),
        ]
    );
}

/// 例の集め方: ファイルの例は、ファイル一つ。ディレクトリの例は、直下の `.hozo` のすべてを、名前の順。注釈は、書いてある
/// ファイルの名前で読む。
#[test]
fn examples_are_collected() {
    let found: Vec<(String, Vec<String>)> = examples("RES_REQ6")
        .into_iter()
        .map(|example| {
            let files = example.files.into_iter().map(|(file, _)| file).collect();
            (example.name, files)
        })
        .collect();
    let pair = || vec!["a.hozo".to_string(), "b.hozo".to_string()];
    assert_eq!(
        found,
        vec![("ng_1".to_string(), pair()), ("ok_1".to_string(), pair())]
    );

    let single: Vec<String> = examples("RES_REQ7")
        .into_iter()
        .map(|example| example.name)
        .collect();
    assert_eq!(single, vec!["ng_1.hozo", "ng_2.hozo", "ok_1.hozo"]);

    let ng = &examples("RES_REQ6")[0];
    let want: Vec<Found> = ng
        .files
        .iter()
        .flat_map(|(file, content)| annotations(file, content))
        .collect();
    let at = |file: &str, line: i64| {
        (
            Some(file.to_string()),
            Some(line),
            "error",
            "RES_REQ6".to_string(),
        )
    };
    assert_eq!(
        want,
        vec![
            at("a.hozo", 6),
            at("a.hozo", 11),
            at("a.hozo", 14),
            at("b.hozo", 2)
        ]
    );
}
