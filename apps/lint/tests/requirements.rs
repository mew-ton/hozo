//! リンターの、要求ごとのテスト（`spec/lint.hozo` の `hozo.lint.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。
//!
//! - 規則ごとの例（`tests/rules/`）が確かめる場合は、`tests/rules.rs` が持つ。ここが持つのは、例にない場合。
//! - IR は、仕様の文字列を、op `hozo.analyzer.analyze` に渡して作る。IR 生成が返す診断のコードも、ケースごとに書く。
//! - 誤りは、書いてある段の葉（`Lint::declared`）を、じかに呼んで得る。期待は、コードと、位置の始まり（仕様の文字列の中の、
//!   一度だけ現れる綴りの頭）。メッセージの文面は、仕様が決めていないので、比べない。

mod cases;
mod common;

use common::{
    assert_errors, diagnostic_of, emitting, error_of, head, program_across, program_with, target,
    OTHER, PATH, VOCABULARY,
};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{Decl, Program};
use hozo_lint::generated::rust_design::{run_requirements, Requirements};
use hozo_lint::generated::{Emitting, Leaves, Level, Limits, LintError, Setting, Target};
use hozo_lint::Lint;
use hozo_runtime::testing::Suite;

struct Cases;

/// 段 `declared` の誤り。
fn declared(program: &Program) -> Vec<LintError> {
    Lint.declared(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("declared: want no error, got {err}"))
}

/// 段 `targeted` の誤り。
fn targeted(program: &Program, all: &Emitting) -> Vec<LintError> {
    Lint.targeted(&hozo_lint::ops(), program, all)
        .unwrap_or_else(|err| panic!("targeted: want no error, got {err}"))
}

/// 単位 `all.targets[at]` の、対象の宣言に付けたデコレータの、付けた先。
fn holders(program: &Program, all: &Emitting, at: usize) -> Vec<String> {
    let found = Lint
        .attachments(program, &all.targets[at], all)
        .unwrap_or_else(|err| panic!("attachments: want no error, got {err}"));
    found.into_iter().map(|each| each.holder).collect()
}

/// 段 `classified` の誤り。
fn classified(program: &Program) -> Vec<LintError> {
    Lint.classified(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("classified: want no error, got {err}"))
}

/// 段 `decorated` の誤り。
fn decorated(program: &Program) -> Vec<LintError> {
    Lint.decorated(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("decorated: want no error, got {err}"))
}

/// 段 `stated` の誤り。
fn stated(program: &Program) -> Vec<LintError> {
    Lint.stated(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("stated: want no error, got {err}"))
}

/// 段 `signed` の誤り。
fn signed(program: &Program) -> Vec<LintError> {
    Lint.signed(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("signed: want no error, got {err}"))
}

/// 仕様 `content`（IR 生成の診断は、ない）の、段 `declared` の誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
fn assert_declared(content: &str, wants: &[(&str, &str)]) {
    assert_declared_with(content, None, &[], wants);
}

fn assert_declared_with(
    content: &str,
    vocabulary: Option<&str>,
    codes: &[&str],
    wants: &[(&str, &str)],
) {
    assert_stage(
        declared,
        program_with(content, vocabulary, codes),
        content,
        wants,
    );
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `classified` の誤りが、`wants` であることを確かめる。
fn assert_classified(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(
        classified,
        program_with(content, None, codes),
        content,
        wants,
    );
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `decorated` の誤りが、`wants` であることを確かめる。
fn assert_decorated(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(
        decorated,
        program_with(content, None, codes),
        content,
        wants,
    );
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `stated` の誤りが、`wants` であることを確かめる。
fn assert_stated(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(stated, program_with(content, None, codes), content, wants);
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `signed` の誤りが、`wants` であることを確かめる。
fn assert_signed(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(signed, program_with(content, None, codes), content, wants);
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `wired` の誤りが、`wants` であることを確かめる。上限 `limits` は、
/// `val` の数と、入れ子の点数。
fn assert_wired(content: &str, limits: (i64, i64), codes: &[&str], wants: &[(&str, &str)]) {
    let limits = Limits {
        max_bindings: limits.0,
        max_nesting: limits.1,
    };
    let program = program_with(content, None, codes);
    let errors = Lint
        .wired(&hozo_lint::ops(), &program, &limits)
        .unwrap_or_else(|err| panic!("wired: want no error, got {err}"));
    assert_errors(errors, content, wants);
}

/// 仕様 `content` の、段 `branched` の誤りが、`wants` であることを確かめる。
fn assert_branched(content: &str, wants: &[(&str, &str)]) {
    let program = program_with(content, None, &[]);
    let errors = Lint
        .branched(&hozo_lint::ops(), &program)
        .unwrap_or_else(|err| panic!("branched: want no error, got {err}"));
    assert_errors(errors, content, wants);
}

/// 段 `stage` が、`content` の IR `program` から返す誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
fn assert_stage(
    stage: fn(&Program) -> Vec<LintError>,
    program: Program,
    content: &str,
    wants: &[(&str, &str)],
) {
    assert_errors(stage(&program), content, wants);
}

/// 仕様 `lint.hozo` の分類 `Rule` のケースと、`@configurable` の鍵と既定の重さ（ケースの順）。
fn rules() -> Vec<(String, Option<(String, String)>)> {
    let spec = include_str!("../spec/lint.hozo");
    let (_, rest) = spec
        .split_once("classify Rule of LintError {")
        .expect("the classify Rule");
    let (body, _) = rest.split_once("\n  }").expect("the end of the classify");
    let mut rules = Vec::new();
    let mut configurable = None;
    for line in body.lines().map(str::trim) {
        if let Some(args) = line.strip_prefix("@configurable(") {
            let args = args.strip_suffix(')').expect("a closing parenthesis");
            let mut parts = args.split(',').map(|part| part.trim().trim_matches('"'));
            let key = parts.next().expect("a key").to_string();
            let level = parts.next().expect("a level").to_string();
            configurable = Some((key, level));
        } else if let Some(name) = line.strip_suffix(';') {
            rules.push((name.to_string(), configurable.take()));
        }
    }
    rules
}

fn reported(errors: &[LintError], settings: &[(&str, Level)]) -> Vec<Diagnostic> {
    let settings: Vec<Setting> = settings
        .iter()
        .map(|(key, level)| Setting {
            key: key.to_string(),
            level: level.clone(),
        })
        .collect();
    Lint.reported(&errors.to_vec(), &settings)
        .unwrap_or_else(|err| panic!("reported: want no error, got {err}"))
}

fn severity(level: &str) -> Severity {
    match level {
        "warning" => Severity::Warning,
        "error" => Severity::Error,
        other => panic!("{other}: not a default level"),
    }
}
