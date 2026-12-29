//! Windows のドライブのある URI とパスのケース。

use hozo_common::generated::{Diagnostic as Found, Severity};
use hozo_language_server::generated::{DidOpenTextDocumentParams, PositionEncoding};
use hozo_language_server::ops;
use hozo_runtime::testing::Suite;

use crate::messages::{open, params};

/// `rootOf` が、ドライブのある URI を、ドライブで始まるパスにする。
pub fn roots(t: &mut Suite) {
    let root = |uri: &str| ops().root_of(&params(Some(uri), &[], None)).unwrap();
    t.case(
        "ドライブは、先頭の / を除き、英字を大文字にする",
        || {
            assert_eq!(root("file:///c%3A/w/a").as_deref(), Some("C:/w/a"));
            assert_eq!(root("file:///D:/w").as_deref(), Some("D:/w"));
            assert_eq!(root("file:///c:").as_deref(), Some("C:"));
        },
    );
    t.case(
        "英字一つと : の後ろが / でなければ、ドライブでない",
        || {
            assert_eq!(root("file:///ab:/w").as_deref(), Some("/ab:/w"));
            assert_eq!(root("file:///c:w").as_deref(), Some("/c:w"));
        },
    );
}

/// ドライブのあるルートの下の文書は、ルートからの相対パスになる。
pub fn opened(t: &mut Suite) {
    t.case(
        "opened: ドライブのあるルートの下は、相対パス",
        || {
            let opened = |uri: &str| -> DidOpenTextDocumentParams { open(uri, "x") };
            let root = "C:/w".to_string();
            let got = ops()
                .opened(&vec![], &root, &opened("file:///c%3A/w/sub/a.hozo"))
                .unwrap();
            assert_eq!(got[0].path, "sub/a.hozo");
        },
    );
}

/// `uriOf` が、ドライブで始まるパスと、ドライブのあるルートの下のパスを、URI にする。
pub fn uris(t: &mut Suite) {
    t.case(
        "ドライブで始まるパスは、前に / を足した URI",
        || {
            let found = |file: &str| Found {
                severity: Severity::Error,
                code: "X".to_string(),
                message: String::new(),
                file: Some(file.to_string()),
                range: None,
            };
            let all = vec![found("a.hozo"), found("D:/x/b.hozo")];
            let got = ops()
                .published(
                    &"C:/w".to_string(),
                    &PositionEncoding::Utf8,
                    &all,
                    &vec![],
                    &vec![],
                )
                .unwrap();
            let uris: Vec<&str> = got.current.iter().map(|p| p.uri.as_str()).collect();
            assert_eq!(uris, vec!["file:///C%3A/w/a.hozo", "file:///D%3A/x/b.hozo"]);
        },
    );
}
