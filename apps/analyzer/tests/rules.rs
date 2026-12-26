//! 規則ごとのテストの例（`apps/lint/tests/rules/<エラーコード>/`）を、IR 生成のクレートに当てる。
//!
//! - 通すエラーコードの一覧は、`passing!`。一覧のコードごとに、テストが一つで、その中のケースが、例一つ
//!   （ケースの名前は `<エラーコード>/<例の名前>`）。
//! - 例の集め方、例の設定、語彙のファイルの選び方、注釈の読み方は、モジュール `examples`。
//! - ファイルの例は、そのファイル一つを、ディレクトリの例は、直下の `.hozo` のすべてを、名前の順に、一度の op
//!   `hozo.analyzer.parse` に渡す。渡すパスは、ファイルの名前（`a.hozo`）。語彙のファイルは、二つ目の引数に渡す
//!   （渡すパスは、`VocabularyFile.path`）。
//! - 返った診断を、例の注釈と、「ファイル、行、重さ、エラーコード」の組の集合で比べる。一覧にないコードの組は、どちらからも
//!   外す。
//! - 一覧のコードの診断が、ほかの規則の例でも、注釈と同じことは、`passing_codes_match_in_every_rule` が確かめる。
//! - 通すエラーコードの注釈のうち、まだ返らないものの一覧は、`PENDING`。一覧の注釈は、比べる前に、注釈の側から外す。
//!   一覧の組が、どれも、例の注釈にあることは、`pending_annotations_exist` が確かめる。
//! - 通る例（`ok_*`）は、一覧に依らず、規則のディレクトリのすべてのものを、`ok_examples_have_no_diagnostics` が、診断を一つも
//!   返さないことで確かめる（決定 REPO_ADR181）。
//! - `passing_codes_match_in_every_rule` と `ok_examples_have_no_diagnostics` は、`reads_elsewhere` が真の例を外す。

use std::collections::BTreeSet;

use hozo_common::generated::SourceFile;
use hozo_runtime::testing::Suite;

mod examples;

use examples::{
    annotations, examples, found, names_in, rules_dir, vocabulary_of, Example, Found, PLUGINS,
};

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
    res_req12 => "RES_REQ12",
    res_req1 => "RES_REQ1",
    res_req4 => "RES_REQ4",
    res_req5 => "RES_REQ5",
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
    cls_req10 => "CLS_REQ10",
    cls_req11 => "CLS_REQ11",
    cls_req12 => "CLS_REQ12",
    union_req1 => "UNION_REQ1",
    union_req2 => "UNION_REQ2",
    type_req1 => "TYPE_REQ1",
    type_req3 => "TYPE_REQ3",
    type_req4 => "TYPE_REQ4",
    type_req5 => "TYPE_REQ5",
    type_req6 => "TYPE_REQ6",
    type_req19 => "TYPE_REQ19",
    match_req4 => "MATCH_REQ4",
    match_req6 => "MATCH_REQ6",
    match_req7 => "MATCH_REQ7",
    match_req2 => "MATCH_REQ2",
    match_req8 => "MATCH_REQ8",
    type_req7 => "TYPE_REQ7",
    type_req8 => "TYPE_REQ8",
    res_req3 => "RES_REQ3",
    res_req9 => "RES_REQ9",
    res_req10 => "RES_REQ10",
    type_req20 => "TYPE_REQ20",
    type_req24 => "TYPE_REQ24",
    type_req25 => "TYPE_REQ25",
    type_req16 => "TYPE_REQ16",
    type_req22 => "TYPE_REQ22",
    type_req23 => "TYPE_REQ23",
    bind_req4 => "BIND_REQ4",
    wire_req16 => "WIRE_REQ16",
    dec_req1 => "DEC_REQ1",
    dec_req11 => "DEC_REQ11",
    dec_req12 => "DEC_REQ12",
    dec_req7 => "DEC_REQ7",
    doc_req1 => "DOC_REQ1",
    doc_req2 => "DOC_REQ2",
    dec_req25 => "DEC_REQ25",
    dec_req15 => "DEC_REQ15",
    dec_req16 => "DEC_REQ16",
    dec_req19 => "DEC_REQ19",
    dec_req24 => "DEC_REQ24",
    dec_req26 => "DEC_REQ26",
    dec_req27 => "DEC_REQ27",
    state_req7 => "STATE_REQ7",
    bind_req1 => "BIND_REQ1",
    bind_req2 => "BIND_REQ2",
    bind_req5 => "BIND_REQ5",
    wire_req19 => "WIRE_REQ19",
    wire_req2 => "WIRE_REQ2",
    state_req5 => "STATE_REQ5",
    rel_req3 => "REL_REQ3",
    throws_req1 => "THROWS_REQ1",
}

/// 通すエラーコードの注釈のうち、まだ返らないもの: 例（`<エラーコード>/<例の名前>`）、行、エラーコード。
const PENDING: &[(&str, i64, &str)] = &[];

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

/// どの規則の例でも、通すエラーコードの診断は、注釈と同じ。例の設定が `ELSEWHERE` の鍵を書く例は、外す。
#[test]
fn passing_codes_match_in_every_rule() {
    let mut suite = Suite::new();
    for code in names_in(&rules_dir()) {
        if code == PLUGINS || !rules_dir().join(&code).is_dir() {
            continue;
        }
        for example in examples(&code) {
            if reads_elsewhere(&example) {
                continue;
            }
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

/// 外す例の鍵: 表 `[hozo]` の、別の場所の定義を読む鍵。テストは、その定義を `parse` に渡さない（#251）。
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

/// 外す例の見分け方: 表 `[hozo]` の鍵 `projects` と `imports`（引用符の鍵、点でつないだ鍵、見出しの空白とコメントを含む）を書く
/// 例だけを外し、値の中の綴り、ほかの鍵、ほかの表の同じ名前の鍵では、外さない。外す例は、規則のディレクトリのすべてで、`CFG_REQ22`、`CFG_REQ23`、`CFG_REQ24` の例の 9 個だけ。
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
            if reads_elsewhere(&example) {
                skipped.push(format!("{code}/{}", example.name));
            }
        }
    }
    assert_eq!(
        skipped,
        vec![
            "CFG_REQ22/ng_1",
            "CFG_REQ22/ng_2",
            "CFG_REQ22/ng_3",
            "CFG_REQ22/ok_1",
            "CFG_REQ23/ng_1",
            "CFG_REQ23/ng_2",
            "CFG_REQ23/ok_1",
            "CFG_REQ24/ng_1",
            "CFG_REQ24/ok_1",
            "CFG_REQ3/ng_11.hozo"
        ]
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
