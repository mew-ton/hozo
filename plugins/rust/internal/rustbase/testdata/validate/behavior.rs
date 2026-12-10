//! 入力 validate の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 確かめる口（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ4 の「確かめる口」）が、単位の、埋める相乗りのメソッドを、transpilers の順に呼ぶこと。
//! 埋める相乗りの中身は、piggyback/ の、人が書くファイル（rust-check: title が空なら check、rust-audit: code が空なら audit）。

use hozo_runtime::{Validate, Violation};
use rusttest_crate::{none, one, two};

fn violations(r: Result<(), hozo_runtime::ValidationError>) -> Vec<(String, String)> {
    match r {
        Ok(()) => Vec::new(),
        Err(e) => e.violations.into_iter().map(|Violation { path, constraint }| (path, constraint)).collect(),
    }
}

fn pair(path: &str, constraint: &str) -> (String, String) {
    (path.to_owned(), constraint.to_owned())
}

#[test]
fn no_filler_checks_nothing() {
    let note = none::Note { title: String::new(), code: none::Code(String::new()) };
    assert_eq!(violations(note.validate()), Vec::new());
    assert_eq!(violations(none::Code(String::new()).validate()), Vec::new());
    assert_eq!(violations(none::Mark::Note(note).validate()), Vec::new());
}

#[test]
fn one_filler_is_the_whole_check() {
    let note = one::Note { title: String::new(), code: one::Code(String::new()) };
    assert_eq!(violations(note.validate()), vec![pair("title", "check")]);
    assert_eq!(violations(one::Code(String::new()).validate()), vec![pair("", "check")]);
    assert_eq!(violations(one::Mark::Text(String::new()).validate()), Vec::new());
    let fine = one::Note { title: "t".to_owned(), code: one::Code(String::new()) };
    assert_eq!(violations(fine.validate()), Vec::new());
}

#[test]
fn two_fillers_join_in_transpilers_order() {
    let note = two::Note { title: String::new(), code: two::Code(String::new()) };
    assert_eq!(violations(note.validate()), vec![pair("title", "check"), pair("code", "audit")]);
    let only_audit = two::Note { title: "t".to_owned(), code: two::Code(String::new()) };
    assert_eq!(violations(only_audit.validate()), vec![pair("code", "audit")]);
    assert_eq!(violations(two::Code(String::new()).validate()), vec![pair("", "check")]);
}
