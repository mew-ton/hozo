//! 規則ごとのテストの例（`apps/lint/tests/rules/<エラーコード>/`）を、IR 生成のクレートに当てる。
//!
//! - 通すエラーコードの一覧は、`passing!`。一覧のコードごとに、テストが一つで、その中のケースが、例一つ
//!   （ケースの名前は `<エラーコード>/<例の名前>`）。
//! - 例は、ファイル一つ（`ng_1.hozo`）か、ディレクトリ一つ（`ng_1/`）。規則のディレクトリの `plugins/` は、例ではない。
//! - ファイルの例は、そのファイル一つを、ディレクトリの例は、直下の `.hozo` のすべてを、名前の順に、一度の op
//!   `hozo.analyzer.parse` に渡す。渡すパスは、ファイルの名前（`a.hozo`）。
//! - 語彙のファイルは、設定のツールが選ぶ: 例の設定を op `hozo.config.load` に、設定の `plugin_dirs` の下のマニフェストを
//!   op `hozo.config.vocabulary` に渡し、選ばれたファイルのうち、読めたものを、選ばれた順に、`parse` の二つ目の引数に渡す
//!   （渡すパスは、`VocabularyFile.path`）。
//! - 例の設定は、ディレクトリの例の中の `hozo.toml`、例の隣の `<名前>.toml`、規則のディレクトリの `hozo.toml`、
//!   `apps/lint/tests/rules/hozo.toml` のうち、この順で、最初にあるもの。
//! - 例のプロジェクトの `plugins/` は、三つの置き場を重ねたもの（`plugin_roots`）。
//! - 返った診断を、例の注釈と、「ファイル、行、重さ、エラーコード」の組の集合で比べる。一覧にないコードの組は、どちらからも
//!   外す。
//! - 通すエラーコードの注釈のうち、まだ返らないものの一覧は、`PENDING`。一覧の注釈は、比べる前に、注釈の側から外す。
//!   一覧の組が、どれも、例の注釈にあることは、`pending_annotations_exist` が確かめる。
//! - 通る例（`ok_*`）は、一覧に依らず、規則のディレクトリのすべてのものを、`ok_examples_have_no_diagnostics` が、診断を一つも
//!   返さないことで確かめる（決定 REPO_ADR181）。例の設定が表 `[hozo]` に鍵 `projects` か `imports` を書く例は、外す。
//! - 例の注釈の書き方の持ち主は、`CONTRIBUTING.md`「規則ごとのテスト」。

use std::collections::{BTreeMap, BTreeSet};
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
    ns_req3 => "NS_REQ3",
    res_req8 => "RES_REQ8",
    res_req11 => "RES_REQ11",
    res_req2 => "RES_REQ2",
    type_req9 => "TYPE_REQ9",
    type_req10 => "TYPE_REQ10",
    type_req11 => "TYPE_REQ11",
    type_req12 => "TYPE_REQ12",
    type_req13 => "TYPE_REQ13",
    type_req14 => "TYPE_REQ14",
    type_req15 => "TYPE_REQ15",
    type_req18 => "TYPE_REQ18",
    type_req17 => "TYPE_REQ17",
    state_req4 => "STATE_REQ4",
    type_req21 => "TYPE_REQ21",
    cls_req3 => "CLS_REQ3",
    cls_req4 => "CLS_REQ4",
    cls_req5 => "CLS_REQ5",
    cls_req6 => "CLS_REQ6",
    cls_req7 => "CLS_REQ7",
    cls_req8 => "CLS_REQ8",
    cls_req11 => "CLS_REQ11",
    union_req1 => "UNION_REQ1",
    union_req2 => "UNION_REQ2",
    type_req1 => "TYPE_REQ1",
    type_req3 => "TYPE_REQ3",
    type_req4 => "TYPE_REQ4",
    type_req5 => "TYPE_REQ5",
    type_req6 => "TYPE_REQ6",
    type_req19 => "TYPE_REQ19",
    match_req4 => "MATCH_REQ4",
    type_req7 => "TYPE_REQ7",
    type_req8 => "TYPE_REQ8",
    res_req3 => "RES_REQ3",
    type_req20 => "TYPE_REQ20",
    type_req24 => "TYPE_REQ24",
    type_req16 => "TYPE_REQ16",
    type_req22 => "TYPE_REQ22",
    type_req23 => "TYPE_REQ23",
}

/// 通すエラーコードの注釈のうち、まだ返らないもの: 例（`<エラーコード>/<例の名前>`）、行、エラーコード。
const PENDING: &[(&str, i64, &str)] = &[
    // 宣言の先を辿る名前、`on` の、classify にないケース、呼び出しの名前（#734）
    ("RES_REQ3/ng_1.hozo", 12, "RES_REQ3"),
    ("RES_REQ3/ng_1.hozo", 14, "RES_REQ3"),
    ("RES_REQ4/ng_1.hozo", 14, "RES_REQ3"),
    ("RES_REQ4/ng_4.hozo", 20, "RES_REQ3"),
    ("RES_REQ4/ng_4.hozo", 21, "RES_REQ3"),
    // デコレータの適用の引数（#737）
    ("DEC_REQ12/ng_2.hozo", 5, "TYPE_REQ4"),
    ("TYPE_REQ1/ng_1.hozo", 16, "TYPE_REQ1"),
    ("TYPE_REQ19/ng_1.hozo", 27, "TYPE_REQ19"),
    ("TYPE_REQ4/ng_2.hozo", 5, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_2.hozo", 8, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_2.hozo", 10, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_3.hozo", 18, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_3.hozo", 20, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_3.hozo", 22, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_3.hozo", 24, "TYPE_REQ4"),
    ("TYPE_REQ4/ng_3.hozo", 28, "TYPE_REQ4"),
];

/// 比べる組: ファイル、行、重さ、エラーコード。ファイルか位置を持たない診断は、その所が `None`。
type Found = (Option<String>, Option<i64>, &'static str, String);

/// 規則ごとのテストの例の置き場。
fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../lint/tests/rules")
}

/// リポジトリのルート。
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// 設定のファイルの名前。
const CONFIG: &str = "hozo.toml";

/// 例のプロジェクトで、プラグインの fixture を置くディレクトリ。プロジェクトのルートからの相対パス。
const PLUGINS: &str = "plugins";

/// 語彙を配るだけのプラグイン: リポジトリの `plugins/<名前>/` を、例のプロジェクトの `plugins/<名前>/` として読む。
const VOCABULARY_PLUGINS: &[&str] = &["browser", "db", "design", "fs", "http", "valid"];

/// 例一つ: 名前と、渡すファイル（名前と中身。名前の順）と、設定の中身。
struct Example {
    name: String,
    files: Vec<(String, String)>,
    config: Option<String>,
}

/// 例の設定の中身: `candidates` のうち、最初にあるファイル。
fn config_of(candidates: &[PathBuf]) -> Option<String> {
    candidates
        .iter()
        .find_map(|path| fs::read_to_string(path).ok())
}

/// エラーコード `code` の例のプロジェクトの `plugins/<名前>/` になるディレクトリ（名前と場所。名前の順）。
///
/// 重ねる順は、既定の fixture（`apps/lint/tests/rules/plugins/`）、語彙を配るだけのプラグイン（`VOCABULARY_PLUGINS`）、
/// 規則のディレクトリの `plugins/`。同じ名前は、後のものが勝つ。
fn plugin_roots(code: &str) -> Vec<(String, PathBuf)> {
    let mut roots = BTreeMap::new();
    roots.extend(directories_in(&rules_dir().join(PLUGINS)));
    for name in VOCABULARY_PLUGINS {
        roots.insert(name.to_string(), repository().join("plugins").join(name));
    }
    roots.extend(directories_in(&rules_dir().join(code).join(PLUGINS)));
    roots.into_iter().collect()
}

/// ディレクトリ `dir` の直下の、ディレクトリ（名前と場所）。`dir` がなければ、空。
fn directories_in(dir: &Path) -> Vec<(String, PathBuf)> {
    if !dir.is_dir() {
        return Vec::new();
    }
    names_in(dir)
        .into_iter()
        .map(|name| (name.clone(), dir.join(name)))
        .filter(|(_, path)| path.is_dir())
        .collect()
}

/// 例の、語彙のファイル: 設定のツールが選んだもののうち、読めたもの。選ばれた順。
fn vocabulary_of(code: &str, example: &Example) -> Vec<SourceFile> {
    let config = example.config.clone().map(|content| SourceFile {
        path: CONFIG.to_string(),
        content,
    });
    let label = format!("{code}/{}", example.name);
    let loaded = hozo_config::ops()
        .load(&config)
        .unwrap_or_else(|err| panic!("{label}: load: want no error, got {err}"));
    let roots = plugin_roots(code);
    let manifests: Vec<SourceFile> = if loaded.plugin_dirs.iter().any(|dir| dir == PLUGINS) {
        roots
            .iter()
            .filter_map(|(name, root)| {
                let content = fs::read_to_string(root.join("hozo-plugin.toml")).ok()?;
                Some(SourceFile {
                    path: format!("{PLUGINS}/{name}/hozo-plugin.toml"),
                    content,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let selected = hozo_config::ops()
        .vocabulary(&loaded, &manifests)
        .unwrap_or_else(|err| panic!("{label}: vocabulary: want no error, got {err}"));
    selected
        .files
        .iter()
        .filter_map(|file| {
            let rest = file.location.strip_prefix(&format!("{PLUGINS}/"))?;
            let (name, relative) = rest.split_once('/')?;
            let (_, root) = roots.iter().find(|(known, _)| known == name)?;
            let content = fs::read_to_string(root.join(relative)).ok()?;
            Some(SourceFile {
                path: file.path.clone(),
                content,
            })
        })
        .collect()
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
    let shared = [dir.join(CONFIG), rules_dir().join(CONFIG)];
    let mut examples = Vec::new();
    for name in names_in(&dir) {
        let path = dir.join(&name);
        if path.is_dir() && name != "plugins" {
            let files = hozo_files(&path);
            assert!(!files.is_empty(), "{}: no .hozo files", path.display());
            let config = config_of(&[path.join(CONFIG), shared[0].clone(), shared[1].clone()]);
            examples.push(Example {
                name,
                files,
                config,
            });
        } else if path.is_file() && name.ends_with(".hozo") {
            let content = fs::read_to_string(&path).unwrap();
            let own = dir.join(format!("{}.toml", name.trim_end_matches(".hozo")));
            let config = config_of(&[own, shared[0].clone(), shared[1].clone()]);
            examples.push(Example {
                name: name.clone(),
                files: vec![(name, content)],
                config,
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

/// どの規則の例でも、通すエラーコードの診断は、注釈と同じ。
#[test]
fn passing_codes_match_in_every_rule() {
    let mut suite = Suite::new();
    for code in names_in(&rules_dir()) {
        if code == PLUGINS || !rules_dir().join(&code).is_dir() {
            continue;
        }
        for example in examples(&code) {
            suite.case(&format!("{code}/{}", example.name), || {
                check_example(&code, &example);
            });
        }
    }
    suite.finish();
}

/// `PENDING` の組は、どれも、その例の注釈にある。
#[test]
fn pending_annotations_exist() {
    for (example, line, code) in PENDING {
        let (rule, name) = example.split_once('/').expect("a rule and an example");
        let found = examples(rule).into_iter().find(|each| each.name == name);
        let found = found.unwrap_or_else(|| panic!("{example}: no such example"));
        let annotated = found
            .files
            .iter()
            .flat_map(|(file, content)| annotations(file, content))
            .any(|(_, at, _, found)| at == Some(*line) && found == *code);
        assert!(annotated, "{example}:{line}: no annotation {code}");
    }
}

/// 通る例の、外す鍵: 表 `[hozo]` の、別の場所の定義を読む鍵。テストは、その定義を `parse` に渡さない（#251）。
const ELSEWHERE: &[&str] = &["projects", "imports"];

/// 例の設定が、表 `[hozo]` に、`ELSEWHERE` の鍵のどれかを書く。鍵は、表 `[hozo]` の中の鍵（`projects = …`）か、表の外の、
/// 点でつないだ鍵（`hozo.projects = …`）。鍵と表の名前は、引用符（`"projects"`、`'projects'`）で囲んでもよい。
fn reads_elsewhere(example: &Example) -> bool {
    let Some(config) = example.config.as_deref() else {
        return false;
    };
    let unquoted = |part: &str| part.trim().trim_matches(['"', '\'']).to_string();
    let dotted = |text: &str| text.split('.').map(unquoted).collect::<Vec<String>>();
    let mut table: Vec<String> = Vec::new();
    for line in config.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let name = header
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default();
            table = if line.starts_with("[[") {
                vec!["[[array]]".to_string()]
            } else {
                dotted(name)
            };
            continue;
        }
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let mut path = table.clone();
        path.extend(dotted(key));
        if path.len() == 2 && path[0] == "hozo" && ELSEWHERE.contains(&path[1].as_str()) {
            return true;
        }
    }
    false
}

/// 規則のディレクトリ（`plugins/` のほか）の、通る例（`ok_*`）のすべてで、`parse` が、診断を一つも返さない（決定 REPO_ADR181）。
/// 例の設定が `ELSEWHERE` の鍵を書く例は、外す。
#[test]
fn ok_examples_have_no_diagnostics() {
    let mut suite = Suite::new();
    for code in names_in(&rules_dir()) {
        if code == PLUGINS || !rules_dir().join(&code).is_dir() {
            continue;
        }
        for example in examples(&code) {
            if !example.name.starts_with("ok_") || reads_elsewhere(&example) {
                continue;
            }
            suite.case(&format!("{code}/{}", example.name), || {
                let files: Vec<SourceFile> = example
                    .files
                    .iter()
                    .map(|(file, content)| SourceFile {
                        path: file.clone(),
                        content: content.clone(),
                    })
                    .collect();
                let vocabulary = vocabulary_of(&code, &example);
                let got: Vec<Found> = match hozo_analyzer::ops().parse(&files, &vocabulary) {
                    Ok(diagnostics) => diagnostics.iter().map(found).collect(),
                    Err(err) => panic!("{code}/{}: want no error, got {err}", example.name),
                };
                assert!(
                    got.is_empty(),
                    "{code}/{}: want no diagnostics, got {got:?}",
                    example.name
                );
            });
        }
    }
    suite.finish();
}

/// 外す例の見分け方: 表 `[hozo]` の鍵 `projects` と `imports`（引用符の鍵、点でつないだ鍵、見出しの空白とコメントを含む）を書く
/// 例だけを外し、値の中の綴り、ほかの鍵、ほかの表の同じ名前の鍵では、外さない。外す例は、規則のディレクトリのすべてで、`CFG_REQ22/ok_1`、`CFG_REQ23/ok_1`、`CFG_REQ24/ok_1` だけ。
#[test]
fn elsewhere_examples_are_skipped() {
    let example = |config: Option<&str>| Example {
        name: "ok_1".to_string(),
        files: Vec::new(),
        config: config.map(str::to_string),
    };
    assert!(reads_elsewhere(&example(Some(
        "[hozo]\nprojects    = [\"other\"]\n"
    ))));
    assert!(reads_elsewhere(&example(Some(
        "[hozo]\n  imports=[\"shared/*.hozo\"]\n"
    ))));
    assert!(reads_elsewhere(&example(Some(
        "[hozo]\n\"projects\" = [\"other\"]\n"
    ))));
    assert!(reads_elsewhere(&example(Some(
        "[hozo]\n'imports' = [\"x\"]\n"
    ))));
    assert!(reads_elsewhere(&example(Some(
        "[ hozo ] # 設定\nprojects = [\"other\"]\n"
    ))));
    assert!(reads_elsewhere(&example(Some(
        "hozo.projects = [\"other\"]\n"
    ))));
    assert!(!reads_elsewhere(&example(Some(
        "[hozo]\nsources = [\"projects.hozo\"]\n"
    ))));
    assert!(!reads_elsewhere(&example(Some(
        "[hozo]\nprojects_dir = \"x\"\n"
    ))));
    assert!(!reads_elsewhere(&example(Some(
        "[hozo]\nsources = [\"a.hozo\"]\n\n[[emit]]\nimports = [\"x\"]\n"
    ))));
    assert!(!reads_elsewhere(&example(None)));

    let mut skipped = Vec::new();
    for code in names_in(&rules_dir()) {
        if code == PLUGINS || !rules_dir().join(&code).is_dir() {
            continue;
        }
        for example in examples(&code) {
            if example.name.starts_with("ok_") && reads_elsewhere(&example) {
                skipped.push(format!("{code}/{}", example.name));
            }
        }
    }
    assert_eq!(
        skipped,
        vec!["CFG_REQ22/ok_1", "CFG_REQ23/ok_1", "CFG_REQ24/ok_1"]
    );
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
    let pending: BTreeSet<Found> = want
        .iter()
        .filter(|(_, line, _, found)| {
            let listed = |(example, at, pending): &(&str, i64, &str)| {
                *example == format!("{code}/{name}") && Some(*at) == *line && pending == found
            };
            PENDING.iter().any(listed)
        })
        .cloned()
        .collect();
    let want: BTreeSet<Found> = want.difference(&pending).cloned().collect();
    let files: Vec<SourceFile> = example
        .files
        .iter()
        .map(|(file, content)| SourceFile {
            path: file.clone(),
            content: content.clone(),
        })
        .collect();
    let vocabulary = vocabulary_of(code, example);
    let got: BTreeSet<Found> = match hozo_analyzer::ops().parse(&files, &vocabulary) {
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
    let one = |name: &str| (name.to_string(), vec![name.to_string()]);
    assert_eq!(
        found,
        vec![
            ("ng_1".to_string(), pair()),
            one("ng_overloads.hozo"),
            ("ok_1".to_string(), pair()),
            one("ok_overloads.hozo")
        ]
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
