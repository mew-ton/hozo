use super::*;

pub(crate) fn found(
    code: &str,
    file: Option<&str>,
    range: Option<((i64, i64), (i64, i64))>,
) -> Found {
    Found {
        severity: Severity::Error,
        code: code.to_string(),
        message: format!("{code} のメッセージ"),
        file: file.map(ToString::to_string),
        range: range.map(|(start, end)| Span {
            start: At {
                line: start.0,
                col: start.1,
            },
            end: At {
                line: end.0,
                col: end.1,
            },
        }),
    }
}

/// 宣言のない IR。
pub(crate) fn empty() -> Program {
    Program {
        version: String::new(),
        namespaces: Vec::new(),
        binds: Vec::new(),
        projects: Vec::new(),
        vocabulary_owners: Vec::new(),
    }
}

pub(crate) fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// op `hover` の答えの、`contents.value` と、`range` の始まりと終わり（行、文字）。
pub(crate) fn published(
    encoding: PositionEncoding,
    found: &[Found],
    files: &[SourceFile],
    previous: &[PublishDiagnosticsParams],
) -> Outbox {
    server::published("/w", &encoding, found, files, previous)
}

pub(crate) fn span(start: (i64, i64), end: (i64, i64)) -> Range {
    Range {
        start: Position {
            line: start.0,
            character: start.1,
        },
        end: Position {
            line: end.0,
            character: end.1,
        },
    }
}

pub(crate) fn uris(all: &[PublishDiagnosticsParams]) -> Vec<(&str, usize)> {
    all.iter()
        .map(|each| (each.uri.as_str(), each.diagnostics.len()))
        .collect()
}

#[test]
fn received() {
    let mut t = Suite::new();
    t.case(
        "JSON のオブジェクトでなければ、id のない Unsupported",
        || {
            for body in ["", "[1]", "7", "{"] {
                assert_eq!(server::received(body), unsupported(None), "{body}");
            }
        },
    );
    t.case(
        "method が文字列でなければ、id があっても、id のない Unsupported",
        || {
            assert_eq!(
                server::received(r#"{"id":1,"result":null}"#),
                unsupported(None)
            );
            assert_eq!(
                server::received(r#"{"id":1,"method":3}"#),
                unsupported(None)
            );
        },
    );
    t.case(
        "表にない method は、Unsupported。id は、JSON の字句",
        || {
            let got = server::received(r#"{"id":7,"method":"textDocument/hover","params":{}}"#);
            assert_eq!(got, unsupported(Some("7")));
            let got = server::received(r#"{"id":"a","method":"x"}"#);
            assert_eq!(got, unsupported(Some("\"a\"")));
            let got = server::received(r#"{"id":null,"method":"x"}"#);
            assert_eq!(got, unsupported(None));
            assert_eq!(
                server::received(r#"{"method":"$/cancelRequest"}"#),
                unsupported(None)
            );
        },
    );
    t.case("initialize は、id と、params。model にない項目は、読まない", || {
            let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":3,"rootUri":"file:///w","capabilities":{"general":{"positionEncodings":["utf-8"]},"window":{}}}}"#;
            let Incoming::Initialize { id, params } = server::received(body) else {
                panic!("want Initialize");
            };
            assert_eq!(id, "1");
            assert_eq!(params.root_uri.as_deref(), Some("file:///w"));
            assert_eq!(params.workspace_folders, None);
            assert_eq!(server::encoding(&params), PositionEncoding::Utf8);
        });
    t.case(
            "id のない initialize、shutdown、documentSymbol、definition、hozo/vocabulary は、Unsupported",
            || {
                let body = r#"{"method":"initialize","params":{}}"#;
                assert_eq!(server::received(body), unsupported(None));
                assert_eq!(server::received(r#"{"method":"shutdown"}"#), unsupported(None));
                let body = r#"{"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
                assert_eq!(server::received(body), unsupported(None));
            },
        );
    t.case("hover は、id と、params", || {
            let params = r#"{"textDocument":{"uri":"file:///w/a.hozo"},"position":{"line":3,"character":4}}"#;
            let body = format!(r#"{{"id":6,"method":"textDocument/hover","params":{params}}}"#);
            let Incoming::Hover { id, params: got } = server::received(&body) else {
                panic!("want Hover");
            };
            assert_eq!(id, "6");
            assert_eq!(got.text_document.uri, "file:///w/a.hozo");
            assert_eq!((got.position.line, got.position.character), (3, 4));
            let body = format!(r#"{{"method":"textDocument/hover","params":{params}}}"#);
            assert_eq!(server::received(&body), unsupported(None));
            let body = r#"{"id":6,"method":"textDocument/hover","params":{"position":{"line":3,"character":4}}}"#;
            assert_eq!(server::received(body), unsupported(Some("6")));
        });
    t.case("definition は、id と、params", || {
            let params = r#"{"textDocument":{"uri":"file:///w/a.hozo"},"position":{"line":3,"character":4}}"#;
            let body = format!(r#"{{"id":6,"method":"textDocument/definition","params":{params}}}"#);
            let Incoming::Definition { id, params: got } = server::received(&body) else {
                panic!("want Definition");
            };
            assert_eq!(id, "6");
            assert_eq!(got.text_document.uri, "file:///w/a.hozo");
            assert_eq!((got.position.line, got.position.character), (3, 4));
            let body = format!(r#"{{"method":"textDocument/definition","params":{params}}}"#);
            assert_eq!(server::received(&body), unsupported(None));
            let body = r#"{"id":6,"method":"textDocument/definition","params":{"position":{"line":3,"character":4}}}"#;
            assert_eq!(server::received(body), unsupported(Some("6")));
        });
    t.case("hozo/vocabulary は、id と、params", || {
        let body =
            r#"{"id":8,"method":"hozo/vocabulary","params":{"uri":"hozo:plugin/v/spec/v.hozo"}}"#;
        let Incoming::Vocabulary { id, params } = server::received(body) else {
            panic!("want Vocabulary");
        };
        assert_eq!(
            (id.as_str(), params.uri.as_str()),
            ("8", "hozo:plugin/v/spec/v.hozo")
        );
        let body = r#"{"method":"hozo/vocabulary","params":{"uri":"hozo:plugin/v/spec/v.hozo"}}"#;
        assert_eq!(server::received(body), unsupported(None));
        assert_eq!(
            server::received(r#"{"id":8,"method":"hozo/vocabulary","params":{}}"#),
            unsupported(Some("8"))
        );
    });
    t.case("documentSymbol は、id と、params", || {
            let body = r#"{"id":5,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
            let Incoming::Symbols { id, params } = server::received(body) else {
                panic!("want Symbols");
            };
            assert_eq!(id, "5");
            assert_eq!(params.text_document.uri, "file:///w/a.hozo");
            let body = r#"{"id":5,"method":"textDocument/documentSymbol","params":{}}"#;
            assert_eq!(server::received(body), unsupported(Some("5")));
        });
    t.case("params が形に読めなければ、Unsupported。id は、あれば、それ", || {
            let body = r#"{"id":2,"method":"initialize","params":{"rootUri":5}}"#;
            assert_eq!(server::received(body), unsupported(Some("2")));
            let body = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
            assert_eq!(server::received(body), unsupported(None));
            assert_eq!(server::received(r#"{"method":"textDocument/didClose"}"#), unsupported(None));
        });
    t.case("params を読まない method", || {
        let kind = |method: &str| {
            server::received(&format!(r#"{{"id":4,"method":"{method}","params":7}}"#))
        };
        assert!(matches!(kind("initialized"), Incoming::Initialized));
        assert!(matches!(kind("exit"), Incoming::Exit));
        assert!(matches!(kind("textDocument/didSave"), Incoming::Saved));
        assert!(matches!(
            kind("workspace/didChangeWatchedFiles"),
            Incoming::Watched
        ));
        let Incoming::Shutdown { id } = kind("shutdown") else {
            panic!("want Shutdown");
        };
        assert_eq!(id, "4");
    });
    t.case("文書の通知", || {
            let body = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///w/a.hozo","languageId":"hozo","version":1,"text":"x"}}}"#;
            let Incoming::Opened { params } = server::received(body) else {
                panic!("want Opened");
            };
            assert_eq!(params, open("file:///w/a.hozo", "x"));
            let body = r#"{"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///w/a.hozo","version":2},"contentChanges":[{"text":"y"}]}}"#;
            let Incoming::Changed { params } = server::received(body) else {
                panic!("want Changed");
            };
            assert_eq!(params, change("file:///w/a.hozo", &["y"]));
            let body = r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
            let Incoming::Closed { params } = server::received(body) else {
                panic!("want Closed");
            };
            assert_eq!(params, close("file:///w/a.hozo"));
        });
    t.finish();
}

#[test]
fn encoding() {
    let mut t = Suite::new();
    let encoding = |all: Option<&[&str]>| server::encoding(&params(None, &[], all));
    t.case("utf-8 があれば、Utf8", || {
        assert_eq!(encoding(Some(&["utf-16", "utf-8"])), PositionEncoding::Utf8);
    });
    t.case("utf-8 がなければ、Utf16", || {
        assert_eq!(
            encoding(Some(&["utf-16", "utf-32"])),
            PositionEncoding::Utf16
        );
        assert_eq!(encoding(Some(&[])), PositionEncoding::Utf16);
        assert_eq!(encoding(None), PositionEncoding::Utf16);
        let bare = InitializeParams {
            root_uri: None,
            workspace_folders: None,
            capabilities: None,
        };
        assert_eq!(server::encoding(&bare), PositionEncoding::Utf16);
    });
    t.finish();
}

#[test]
fn root_of() {
    let mut t = Suite::new();
    let root = |root: Option<&str>, folders: &[&str]| server::root_of(&params(root, folders, None));
    t.case(
        "rootUri のパス。パーセントの符号を戻す",
        || {
            let got = root(
                Some("file:///home/me/my%20spec/%E4%BB%95%E6%A7%98"),
                &["file:///x"],
            );
            assert_eq!(got.as_deref(), Some("/home/me/my spec/仕様"));
        },
    );
    t.case(
        "rootUri がなければ、workspaceFolders の先頭",
        || {
            let got = root(None, &["file:///a", "file:///b"]);
            assert_eq!(got.as_deref(), Some("/a"));
        },
    );
    t.case("どちらもなければ、ない", || {
        assert_eq!(root(None, &[]), None);
    });
    t.case("スキームが file でない URI は、ない", || {
        assert_eq!(root(Some("untitled:x"), &[]), None);
        assert_eq!(root(Some("/w"), &[]), None);
    });
    drives::roots(&mut t);
    t.finish();
}
