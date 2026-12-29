//! 公開する関数ごとのテスト。

use hozo_analyzer::generated::{Declared, Reference, Symbol, SymbolKind, Token};
use hozo_common::generated::{
    Diagnostic as Found, Position as At, Range as Span, Severity, SourceFile,
};
use hozo_ir::generated::Program;
use hozo_language_server as server;
use hozo_language_server::types::{
    Diagnostic, Incoming, InitializeParams, Outbox, Position, PositionEncoding,
    PublishDiagnosticsParams, Range, TextDocumentIdentifier, TextDocumentPositionParams,
    VocabularyParams,
};
use hozo_runtime::testing::Suite;

mod drives;
mod hover;
mod members;
mod messages;
use messages::*;

fn found(code: &str, file: Option<&str>, range: Option<((i64, i64), (i64, i64))>) -> Found {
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
fn empty() -> Program {
    Program {
        version: String::new(),
        namespaces: Vec::new(),
        binds: Vec::new(),
        projects: Vec::new(),
        vocabulary_owners: Vec::new(),
    }
}

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// op `hover` の答えの、`contents.value` と、`range` の始まりと終わり（行、文字）。
fn published(
    encoding: PositionEncoding,
    found: &[Found],
    files: &[SourceFile],
    previous: &[PublishDiagnosticsParams],
) -> Outbox {
    server::published("/w", &encoding, found, files, previous)
}

fn span(start: (i64, i64), end: (i64, i64)) -> Range {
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

fn uris(all: &[PublishDiagnosticsParams]) -> Vec<(&str, usize)> {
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

#[test]
fn capabilities() {
    let mut t = Suite::new();
    t.case("選んだ数え方と、文書の同期の形", || {
            let got = server::capabilities(&PositionEncoding::Utf8);
            let json = serde_json::to_string(&got).unwrap();
            assert_eq!(
                json,
                r#"{"capabilities":{"positionEncoding":"utf-8","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"documentSymbolProvider":true,"definitionProvider":true,"hoverProvider":true}}"#
            );
            let got = server::capabilities(&PositionEncoding::Utf16);
            assert_eq!(got.capabilities.position_encoding, PositionEncoding::Utf16);
        });
    t.finish();
}

#[test]
fn documents() {
    let mut t = Suite::new();
    drives::opened(&mut t);
    let root = "/w".to_string();
    let before = || vec![document("a.hozo", "1"), document("b.hozo", "2")];
    t.case(
        "opened: なければ、後ろに足す。パスは、ルートからの相対",
        || {
            let got = server::opened(&before(), &root, &open("file:///w/sub/c%20d.hozo", "3"));
            let mut want = before();
            want.push(document("sub/c d.hozo", "3"));
            assert_eq!(got, want);
        },
    );
    t.case(
        "opened: 同じ path の文書は、中身を替える。並びは、変えない",
        || {
            let got = server::opened(&before(), &root, &open("file:///w/a.hozo", "9"));
            assert_eq!(got, vec![document("a.hozo", "9"), document("b.hozo", "2")]);
        },
    );
    t.case(
        "ルートの外のファイルは、絶対パス。hozo: の URI は、そのまま",
        || {
            let got = server::opened(&[], &root, &open("file:///work/a.hozo", "1"));
            assert_eq!(got, vec![document("/work/a.hozo", "1")]);
            let got = server::opened(&[], &root, &open("hozo:plugin/http/spec/http.hozo", "1"));
            assert_eq!(got, vec![document("hozo:plugin/http/spec/http.hozo", "1")]);
        },
    );
    t.case(
        "パスにならない URI の通知は、並びを変えない",
        || {
            let got = server::opened(&before(), &root, &open("untitled:Untitled-1", "x"));
            assert_eq!(got, before());
            let got = server::changed(&before(), &root, &change("git:/w/a.hozo", &["x"]));
            assert_eq!(got, before());
            let got = server::closed(&before(), &root, &close("untitled:a.hozo"));
            assert_eq!(got, before());
        },
    );
    t.case(
        "changed: 最後の要素の text。開いていなければ、足す",
        || {
            let got = server::changed(&before(), &root, &change("file:///w/b.hozo", &["x", "y"]));
            assert_eq!(got, vec![document("a.hozo", "1"), document("b.hozo", "y")]);
            let got = server::changed(&[], &root, &change("file:///w/b.hozo", &["y"]));
            assert_eq!(got, vec![document("b.hozo", "y")]);
        },
    );
    t.case(
        "changed: contentChanges が空なら、変えない",
        || {
            let got = server::changed(&before(), &root, &change("file:///w/b.hozo", &[]));
            assert_eq!(got, before());
        },
    );
    t.case(
        "closed: 同じ path の文書を除く。なければ、変えない",
        || {
            let got = server::closed(&before(), &root, &close("file:///w/a.hozo"));
            assert_eq!(got, vec![document("b.hozo", "2")]);
            let got = server::closed(&before(), &root, &close("file:///w/c.hozo"));
            assert_eq!(got, before());
        },
    );
    t.finish();
}

#[test]
fn published_current() {
    let mut t = Suite::new();
    drives::uris(&mut t);
    use PositionEncoding::{Utf16, Utf8};
    t.case(
        "ファイルごとに一つ。並びは、最初に現れた順で、中は、診断の順",
        || {
            let all = [
                found("A", Some("b.hozo"), None),
                found("B", Some("a.hozo"), None),
                found("C", Some("b.hozo"), None),
            ];
            let got = published(Utf8, &all, &[], &[]).current;
            assert_eq!(
                uris(&got),
                vec![("file:///w/b.hozo", 2), ("file:///w/a.hozo", 1)]
            );
            let codes: Vec<&str> = got[0].diagnostics.iter().map(|d| d.code.as_str()).collect();
            assert_eq!(codes, vec!["A", "C"]);
        },
    );
    t.case(
        "診断の項目の写し。range がなければ、0 行 0 文字",
        || {
            let mut warning = found("DOC_REQ1", Some("a.hozo"), None);
            warning.severity = Severity::Warning;
            let all = [found("RES_REQ1", Some("a.hozo"), None), warning];
            let got = published(Utf8, &all, &[], &[]).current;
            assert_eq!(
                got[0].diagnostics[0],
                Diagnostic {
                    range: span((0, 0), (0, 0)),
                    severity: 1,
                    code: "RES_REQ1".to_string(),
                    source: "hozoc".to_string(),
                    message: "RES_REQ1 のメッセージ".to_string(),
                }
            );
            assert_eq!(got[0].diagnostics[1].severity, 2);
        },
    );
    t.case(
        "file がなければ、hozo.toml。URI のパスは、パーセントの符号にする",
        || {
            let all = [
                found("IO_REQ1", None, None),
                found("A", Some("sub/c d.hozo"), None),
                found("B", Some("仕様.hozo"), None),
                found("C", Some("/out/x.hozo"), None),
                found("D", Some("hozo:plugin/http/spec/http.hozo"), None),
            ];
            let got = published(Utf8, &all, &[], &[]).current;
            let want = vec![
                ("file:///w/hozo.toml", 1),
                ("file:///w/sub/c%20d.hozo", 1),
                ("file:///w/%E4%BB%95%E6%A7%98.hozo", 1),
                ("file:///out/x.hozo", 1),
                ("hozo:plugin/http/spec/http.hozo", 1),
            ];
            assert_eq!(uris(&got), want);
        },
    );
    t.case(
        "位置: 行と列から 1 を引く。列より前を、数え方で数える",
        || {
            // 2 行目は、「あ」（UTF-8 で 3 バイト、UTF-16 で 1）、「😀」（4 バイト、2）、「x」
            let files = [source("a.hozo", "ab\r\nあ😀x\n")];
            let all = [found("A", Some("a.hozo"), Some(((1, 2), (2, 4))))];
            let got = published(Utf8, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 1), (1, 8)));
            let got = published(Utf16, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 1), (1, 4)));
        },
    );
    t.case(
        "行の終わりの \\r は、行に入れない。列が、行より後ろなら、行の長さまで",
        || {
            let files = [source("a.hozo", "ab\r\nc")];
            let all = [found("A", Some("a.hozo"), Some(((1, 3), (1, 9))))];
            let got = published(Utf8, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 2), (0, 2)));
        },
    );
    t.case(
        "ファイルか、行がなければ、列から 1 を引く",
        || {
            let files = [source("a.hozo", "あ")];
            let all = [
                found("A", Some("b.hozo"), Some(((1, 2), (1, 3)))),
                found("B", Some("a.hozo"), Some(((5, 2), (5, 3)))),
            ];
            let got = published(Utf8, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 1), (0, 2)));
            assert_eq!(got[1].diagnostics[0].range, span((4, 1), (4, 2)));
        },
    );
    t.finish();
}

#[test]
fn published_send() {
    let mut t = Suite::new();
    use PositionEncoding::Utf8;
    let a = || found("A", Some("a.hozo"), None);
    let b = || found("B", Some("b.hozo"), None);
    t.case(
        "前に送っていなければ、current を、すべて送る",
        || {
            let got = published(Utf8, &[a(), b()], &[], &[]);
            assert_eq!(got.send, got.current);
            assert_eq!(got.send.len(), 2);
        },
    );
    t.case(
        "診断がなく、前にも送っていなければ、何も送らない",
        || {
            let got = published(Utf8, &[], &[], &[]);
            assert_eq!((got.send.len(), got.current.len()), (0, 0));
        },
    );
    t.case(
        "同じ内容は、送らない。変わったものは、送る",
        || {
            let before = published(Utf8, &[a(), b()], &[], &[]).current;
            let changed = found("C", Some("b.hozo"), None);
            let got = published(Utf8, &[a(), changed], &[], &before);
            assert_eq!(uris(&got.send), vec![("file:///w/b.hozo", 1)]);
            assert_eq!(got.send[0].diagnostics[0].code, "C");
            assert_eq!(got.current.len(), 2);
        },
    );
    t.case(
        "診断がなくなったファイルには、空を送る。current の後ろに、previous の順",
        || {
            let before = published(Utf8, &[a(), b()], &[], &[]).current;
            let c = found("C", Some("c.hozo"), None);
            let got = published(Utf8, &[c], &[], &before);
            let want = vec![
                ("file:///w/c.hozo", 1),
                ("file:///w/a.hozo", 0),
                ("file:///w/b.hozo", 0),
            ];
            assert_eq!(uris(&got.send), want);
            assert_eq!(uris(&got.current), vec![("file:///w/c.hozo", 1)]);
        },
    );
    t.case("空を送った後は、もう送らない", || {
        let before = published(Utf8, &[a()], &[], &[]).current;
        let cleared = published(Utf8, &[], &[], &before);
        assert_eq!(uris(&cleared.send), vec![("file:///w/a.hozo", 0)]);
        let got = published(Utf8, &[], &[], &cleared.current);
        assert_eq!(got.send.len(), 0);
    });
    t.finish();
}

#[test]
fn symbols() {
    let mut t = Suite::new();
    let root = "/w".to_string();
    let open = vec![document("a.hozo", "1"), document("/x/b.hozo", "2")];
    let at = |uri: &str| server::open_at(&open, &root, uri);
    t.case("openAt: URI のパスと、同じ path の文書", || {
        assert_eq!(at("file:///w/a.hozo"), Some(document("a.hozo", "1")));
        assert_eq!(at("file:///x/b.hozo"), Some(document("/x/b.hozo", "2")));
    });
    t.case(
        "openAt: 開いていない文書と、パスにならない URI は、ない",
        || {
            assert_eq!(at("file:///w/c.hozo"), None);
            assert_eq!(at("untitled:a.hozo"), None);
        },
    );
    let span = |line: i64, from: i64, to: i64| Span {
        start: At { line, col: from },
        end: At { line, col: to },
    };
    let symbol = |name: &str, kind: SymbolKind, children: Vec<Symbol>| Symbol {
        name: name.to_string(),
        kind,
        range: span(2, 1, 9),
        selection: span(2, 3, 4),
        children,
    };
    t.case("symbols: 種類ごとの、LSP の数", || {
        use SymbolKind::*;
        let kinds = [
            (Namespace, 3),
            (Exception, 5),
            (Bind, 7),
            (Field, 8),
            (Union, 10),
            (Classify, 10),
            (Decorator, 11),
            (Op, 12),
            (State, 13),
            (Read, 20),
            (Arm, 22),
            (Case, 22),
            (Model, 23),
            (Effect, 24),
            (Scalar, 26),
        ];
        for (kind, want) in kinds {
            let outline = vec![symbol("n", kind.clone(), Vec::new())];
            let got = server::symbols(&PositionEncoding::Utf8, "", &outline);
            assert_eq!(got[0].kind, want, "{kind:?}");
        }
    });
    t.case("symbols: 同じ形の木。位置は、content の行で数える", || {
            let outline = vec![
                symbol("a", SymbolKind::Model, vec![symbol("f", SymbolKind::Field, Vec::new())]),
                symbol("b", SymbolKind::Op, Vec::new()),
            ];
            let content = "x\n😀😀😀😀😀😀😀😀\n".to_string();
            let got = server::symbols(&PositionEncoding::Utf16, &content, &outline);
            let json = serde_json::to_string(&got).unwrap();
            let range = r#""range":{"start":{"line":1,"character":0},"end":{"line":1,"character":16}},"selectionRange":{"start":{"line":1,"character":4},"end":{"line":1,"character":6}}"#;
            assert_eq!(
                json,
                format!(
                    r#"[{{"name":"a","kind":23,{range},"children":[{{"name":"f","kind":8,{range},"children":[]}}]}},{{"name":"b","kind":12,{range},"children":[]}}]"#
                )
            );
        });
    t.finish();
}

#[test]
fn definition() {
    let mut t = Suite::new();
    use PositionEncoding::{Utf16, Utf8};
    let token = |text: &str, line: i64, from: i64| Token {
        text: text.to_string(),
        range: Span {
            start: At { line, col: from },
            end: At {
                line,
                col: from + i64::try_from(text.chars().count()).unwrap(),
            },
        },
    };
    let reference = |name: Token, file: &str, target: Token| Reference {
        file: "a.hozo".to_string(),
        name,
        target: Declared {
            file: file.to_string(),
            namespace: String::new(),
            name: target,
        },
        local: false,
    };
    // a.hozo の 2 行目: `😀 x: M | あ.N;`。M は 6 列目、あ.N は 10〜12 列目。
    let files = vec![
        source("a.hozo", "\n😀 x: M | あ.N;\n"),
        source("b.hozo", "/* 😀 */ model M {}\n// 6 列目より長い行\n"),
        source("hozo:plugin/v/spec/v.hozo", "namespace あ { model N {} }\n"),
    ];
    let references = vec![
        reference(token("M", 2, 6), "b.hozo", token("M", 1, 15)),
        reference(
            token("あ.N", 2, 10),
            "hozo:plugin/v/spec/v.hozo",
            token("N", 1, 21),
        ),
    ];
    let ask = |encoding: PositionEncoding, uri: &str, line: i64, character: i64| {
        let params = TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: uri.to_string(),
            },
            position: Position { line, character },
        };
        let got = server::definition("/w", &encoding, &params, &references, &empty(), &files);
        got.map(|found| {
            let Range { start, end } = found.range;
            (
                found.uri,
                (start.line, start.character),
                (end.line, end.character),
            )
        })
    };
    let m = Some(("file:///w/b.hozo".to_string(), (0, 17), (0, 18)));
    t.case(
        "名前の、始まりから終わりまで（終わりも含む）にあれば、指す宣言の、名前の位置",
        || {
            // Utf8: 😀 は 4 バイト。M は、文字 8 から 9。
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 1, 8), m);
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 1, 9), m);
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 1, 7), None);
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 1, 10), None);
        },
    );
    t.case(
        "位置は、選んだ数え方で数える。結果の位置も",
        || {
            // Utf16: 😀 は 2 単位。M は、文字 6 から 7。指す先の M は、文字 15。
            let m16 = Some(("file:///w/b.hozo".to_string(), (0, 15), (0, 16)));
            assert_eq!(ask(Utf16, "file:///w/a.hozo", 1, 6), m16);
            assert_eq!(ask(Utf16, "file:///w/a.hozo", 1, 5), None);
        },
    );
    t.case(
        "コードポイントの途中の文字は、そのコードポイントの前",
        || {
            // Utf8: あ は、文字 12 から 15。13 は、あ の途中で、あ.N の始まりと同じ。11 は、手前の空白。
            let n = Some(("hozo:plugin/v/spec/v.hozo".to_string(), (0, 22), (0, 23)));
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 1, 13), n);
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 1, 11), None);
        },
    );
    t.case(
        "ほかの行、ほかのファイル、files にないファイル、パスにならない URI は、ない",
        || {
            assert_eq!(ask(Utf8, "file:///w/a.hozo", 5, 5), None);
            assert_eq!(ask(Utf8, "file:///w/b.hozo", 1, 5), None);
            assert_eq!(ask(Utf8, "file:///w/c.hozo", 1, 8), None);
            assert_eq!(ask(Utf8, "untitled:a.hozo", 1, 8), None);
        },
    );
    t.case(
        "行がなければ、列は、character に 1 を足したもの",
        || {
            let files = vec![source("a.hozo", "")];
            let references = vec![reference(token("M", 2, 7), "b.hozo", token("M", 1, 15))];
            let params = TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: "file:///w/a.hozo".to_string(),
                },
                position: Position {
                    line: 1,
                    character: 6,
                },
            };
            let got = server::definition("/w", &Utf8, &params, &references, &empty(), &files);
            let range = got.unwrap().range;
            assert_eq!((range.start.line, range.start.character), (0, 14));
        },
    );
    t.finish();
}

#[test]
fn vocabulary() {
    let mut t = Suite::new();
    let files = vec![
        source("hozo:plugin/v/spec/a.hozo", "a"),
        source("hozo:plugin/v/spec/b.hozo", "b"),
    ];
    let ask = |uri: &str| {
        let params = VocabularyParams {
            uri: uri.to_string(),
        };
        let got = server::vocabulary(&params, &files);
        got.map(|found| found.content)
    };
    t.case("path が、uri と同じファイルの、中身", || {
        assert_eq!(ask("hozo:plugin/v/spec/b.hozo").as_deref(), Some("b"));
    });
    t.case("なければ、ない", || {
        assert_eq!(ask("hozo:plugin/v/spec/c.hozo"), None);
    });
    t.finish();
}

#[test]
fn interrupted() {
    let mut t = Suite::new();
    t.case("warning LSP_REQ2。メッセージの後ろに、reason。ファイルと位置は、持たない", || {
            let got = server::interrupted("p: 止まった");
            let want = Found {
                severity: Severity::Warning,
                code: "LSP_REQ2".to_string(),
                message: "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: p: 止まった".to_string(),
                file: None,
                range: None,
            };
            assert_eq!(got, want);
        });
    t.finish();
}

#[test]
fn unconfigured() {
    let mut t = Suite::new();
    t.case(
        "ファイルごとに、warning LSP_REQ1。位置は 1 行 1 列",
        || {
            let file = |path: &str| SourceFile {
                path: path.to_string(),
                content: "namespace a {}\n".to_string(),
            };
            let got = server::unconfigured(&[file("b.hozo"), file("a/c.hozo")]);
            let warning = |path: &str| Found {
                severity: Severity::Warning,
                code: "LSP_REQ1".to_string(),
                message: "hozo.toml が見つからない。設定の検査は行っていない".to_string(),
                file: Some(path.to_string()),
                range: Some(Span {
                    start: At { line: 1, col: 1 },
                    end: At { line: 1, col: 1 },
                }),
            };
            assert_eq!(got, vec![warning("b.hozo"), warning("a/c.hozo")]);
        },
    );
    t.case("ファイルがなければ、診断もない", || {
        assert_eq!(server::unconfigured(&[]), vec![]);
    });
    t.finish();
}
