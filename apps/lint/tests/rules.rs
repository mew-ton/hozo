//! 規則ごとのテストの例（`apps/lint/tests/rules/<エラーコード>/`）を、IR にして、リンターに当てる。
//!
//! - 通すエラーコードの一覧は、`passing!`。一覧のコードごとに、テストが一つで、その中のケースが、例一つ
//!   （ケースの名前は `<エラーコード>/<例の名前>`）。一覧のコードの診断は、ほかの規則の例でも、注釈と同じであることを、
//!   `passing_codes_match_in_every_rule` が確かめる。
//! - 例の集め方、例の設定、語彙のファイルの選び方、注釈の読み方は、IR 生成のクレートのテストのモジュール `examples`。
//! - 例のファイルと、語彙のファイルを、一度の op `hozo.analyzer.analyze` に渡し、返った IR を、書いてある段の葉
//!   （`STAGES`）に、段の順に渡す。返った誤りを、設定なしで、葉 `reported` に渡す。
//! - 返った診断を、例の注釈と、「ファイル、行、重さ、エラーコード」の組の集合で比べる。一覧にないコードの組は、どちらからも
//!   外す。
//! - 通すエラーコードの注釈のうち、まだ返らないものの一覧は、`PENDING`。一覧の注釈は、比べる前に、注釈の側から外す。
//!   一覧の組が、どれも、例の注釈にあることは、`pending_annotations_exist` が確かめる。

use std::collections::BTreeSet;

use hozo_common::generated::SourceFile;
use hozo_ir::generated::Program;
use hozo_lint::generated::{Impl, Leaves, Limits, LintError};
use hozo_lint::Lint;
use hozo_runtime::testing::Suite;
use hozo_runtime::Error;

#[path = "../../analyzer/tests/examples/mod.rs"]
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
    name_req1 => "NAME_REQ1",
    ns_req6 => "NS_REQ6",
    ns_req4 => "NS_REQ4",
    dec_req13 => "DEC_REQ13",
    dec_req28 => "DEC_REQ28",
    dec_req30 => "DEC_REQ30",
    cls_req1 => "CLS_REQ1",
    cls_req2 => "CLS_REQ2",
    cls_req9 => "CLS_REQ9",
    dec_req6 => "DEC_REQ6",
    dec_req17 => "DEC_REQ17",
    dec_req18 => "DEC_REQ18",
    dec_req22 => "DEC_REQ22",
    rel_req1 => "REL_REQ1",
    rel_req4 => "REL_REQ4",
    state_req3 => "STATE_REQ3",
    state_req1 => "STATE_REQ1",
    state_req8 => "STATE_REQ8",
    bind_req6 => "BIND_REQ6",
    state_req2 => "STATE_REQ2",
    reads_req1 => "READS_REQ1",
    eff_req2 => "EFF_REQ2",
    reads_req2 => "READS_REQ2",
    rel_req2 => "REL_REQ2",
    dec_req4 => "DEC_REQ4",
    dec_req5 => "DEC_REQ5",
    dec_req14 => "DEC_REQ14",
    dec_req29 => "DEC_REQ29",
    dec_req20 => "DEC_REQ20",
    dec_req21 => "DEC_REQ21",
    dec_req23 => "DEC_REQ23",
    wire_req3 => "WIRE_REQ3",
    wire_req4 => "WIRE_REQ4",
    wire_req6 => "WIRE_REQ6",
    wire_req7 => "WIRE_REQ7",
    wire_req8 => "WIRE_REQ8",
    wire_req9 => "WIRE_REQ9",
    wire_req10 => "WIRE_REQ10",
    wire_req11 => "WIRE_REQ11",
    wire_req12 => "WIRE_REQ12",
    wire_req13 => "WIRE_REQ13",
    wire_req14 => "WIRE_REQ14",
    wire_req17 => "WIRE_REQ17",
    wire_req18 => "WIRE_REQ18",
    wire_req20 => "WIRE_REQ20",
    wire_req21 => "WIRE_REQ21",
    ns_req5 => "NS_REQ5",
    state_req6 => "STATE_REQ6",
    match_req9 => "MATCH_REQ9",
    disj_req1 => "DISJ_REQ1",
    disj_req2 => "DISJ_REQ2",
    disj_req3 => "DISJ_REQ3",
}

/// 段の葉一つ: IR と、配線の本体の上限から、その段の誤りを返す。
type Stage = fn(&Impl, &Program, &Limits) -> Result<Vec<LintError>, Error>;

/// 書いてある段の葉。段の順。
const STAGES: &[Stage] = &[
    |ops, program, _| Lint.declared(ops, program),
    |ops, program, _| Lint.classified(ops, program),
    |ops, program, _| Lint.decorated(ops, program),
    |ops, program, _| Lint.stated(ops, program),
    |ops, program, _| Lint.signed(ops, program),
    |ops, program, limits| Lint.wired(ops, program, limits),
    |ops, program, _| Lint.branched(ops, program),
];

/// 例の設定の、鍵 `key` の整数。書いていなければ、`default`。
fn limit(example: &Example, key: &str, default: i64) -> i64 {
    let lines = example.config.iter().flat_map(|config| config.lines());
    let mut values = lines.filter_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == key).then(|| value.trim().parse::<i64>().ok())?
    });
    values.next().unwrap_or(default)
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

/// 例一つを確かめる: 返った診断の組の集合が、注釈の組の集合と同じ。
fn check_example(code: &str, example: &Example) {
    let name = &example.name;
    let want: BTreeSet<Found> = example
        .files
        .iter()
        .flat_map(|(file, content)| annotations(file, content))
        .filter(|found| PASSING.contains(&found.3.as_str()))
        .filter(|(_, line, _, found)| {
            let listed = |(example, at, pending): &(&str, i64, &str)| {
                *example == format!("{code}/{name}") && Some(*at) == *line && pending == found
            };
            !PENDING.iter().any(listed)
        })
        .collect();
    let files: Vec<SourceFile> = example
        .files
        .iter()
        .map(|(file, content)| SourceFile {
            path: file.clone(),
            content: content.clone(),
        })
        .collect();
    let vocabulary = vocabulary_of(code, example);
    let analysis = hozo_analyzer::ops()
        .analyze(&files, &vocabulary, &Vec::new())
        .unwrap_or_else(|err| panic!("{code}/{name}: analyze: want no error, got {err}"));
    let ops = hozo_lint::ops();
    let limits = Limits {
        max_bindings: limit(example, "max_bindings", 5),
        max_nesting: limit(example, "max_nesting", 3),
    };
    let mut errors = Vec::new();
    for stage in STAGES {
        let found = stage(&ops, &analysis.program, &limits);
        errors
            .extend(found.unwrap_or_else(|err| panic!("{code}/{name}: want no error, got {err}")));
    }
    let diagnostics = Lint
        .reported(&errors, &Vec::new())
        .unwrap_or_else(|err| panic!("{code}/{name}: reported: want no error, got {err}"));
    let got: BTreeSet<Found> = diagnostics
        .iter()
        .map(found)
        .filter(|found| PASSING.contains(&found.3.as_str()))
        .collect();
    let missing: Vec<&Found> = want.difference(&got).collect();
    let extra: Vec<&Found> = got.difference(&want).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "{code}/{name}: missing {missing:?}, extra {extra:?}"
    );
}
