//! 要求（`hozo.language_server.Requirement`）ごとのテスト。

use hozo_analyzer::generated::{Declared, Reference, Symbol, SymbolKind, Token};
use hozo_common::generated::{
    Diagnostic as Found, Position as At, Range as Span, Severity, SourceFile,
};
use hozo_ir::generated::{
    Decl, DirectEffect, EffectRef, EffectState, NamedEffect, Operation, Program, Signature,
    SignatureRelation,
};
use hozo_language_server::generated::rust_design::{run_requirements, Requirements};
use hozo_language_server::generated::{
    ClientCapabilities, Diagnostic, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, GeneralClientCapabilities, Incoming, InitializeParams, OpenDocument,
    Outbox, Position, PositionEncoding, PublishDiagnosticsParams, Range,
    TextDocumentContentChangeEvent, TextDocumentIdentifier, TextDocumentItem,
    TextDocumentPositionParams, Unsupported, VocabularyParams, WorkspaceFolder,
};
use hozo_language_server::ops;
use hozo_runtime::testing::Suite;

struct Cases;

fn received(body: &str) -> Incoming {
    let got = ops().received(&body.to_string());
    got.unwrap_or_else(|err| panic!("want no error, got {err}"))
}

fn unsupported(id: Option<&str>) -> Incoming {
    Incoming::Unsupported(Unsupported {
        id: id.map(ToString::to_string),
    })
}

fn params(root: Option<&str>, folders: &[&str], encodings: Option<&[&str]>) -> InitializeParams {
    InitializeParams {
        root_uri: root.map(ToString::to_string),
        workspace_folders: Some(
            folders
                .iter()
                .map(|uri| WorkspaceFolder {
                    uri: uri.to_string(),
                })
                .collect(),
        ),
        capabilities: Some(ClientCapabilities {
            general: Some(GeneralClientCapabilities {
                position_encodings: encodings
                    .map(|all| all.iter().map(ToString::to_string).collect()),
            }),
        }),
    }
}

fn document(path: &str, content: &str) -> OpenDocument {
    OpenDocument {
        path: path.to_string(),
        content: content.to_string(),
    }
}

fn open(uri: &str, text: &str) -> DidOpenTextDocumentParams {
    DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.to_string(),
            text: text.to_string(),
        },
    }
}

fn change(uri: &str, texts: &[&str]) -> DidChangeTextDocumentParams {
    DidChangeTextDocumentParams {
        text_document: TextDocumentIdentifier {
            uri: uri.to_string(),
        },
        content_changes: texts
            .iter()
            .map(|text| TextDocumentContentChangeEvent {
                text: text.to_string(),
            })
            .collect(),
    }
}

fn close(uri: &str) -> DidCloseTextDocumentParams {
    DidCloseTextDocumentParams {
        text_document: TextDocumentIdentifier {
            uri: uri.to_string(),
        },
    }
}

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

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// op `hover` の答えの、`contents.value` と、`range` の始まりと終わり（行、文字）。
type Hovered = (String, (i64, i64), (i64, i64));

/// `a.hozo` 一つの仕様を解析したもの。
struct Spec {
    files: Vec<SourceFile>,
    references: Vec<Reference>,
    program: Program,
}

impl Spec {
    fn new(content: &str) -> Spec {
        let files = vec![source("a.hozo", content)];
        let analyzer = hozo_analyzer::ops();
        let references = analyzer
            .references(&files, &Vec::new())
            .expect("references");
        let analysis = analyzer.analyze(&files, &Vec::new(), &Vec::new());
        Spec {
            references,
            program: analysis.expect("an analysis").program,
            files,
        }
    }

    /// op `f` の `signature` を、`signature` にする。
    fn sign(&mut self, signature: Signature) {
        for decl in &mut self.program.namespaces[0].decls {
            if let Decl::Op(op) = decl {
                if op.name == "f" {
                    op.signature = signature.clone();
                }
            }
        }
    }

    fn hover_in(
        &self,
        encoding: PositionEncoding,
        uri: &str,
        line: i64,
        character: i64,
    ) -> Option<Hovered> {
        let params = TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: uri.to_string(),
            },
            position: Position { line, character },
        };
        let root = "/w".to_string();
        let got = ops().hover(
            &root,
            &encoding,
            &params,
            &self.references,
            &self.program,
            &self.files,
        );
        got.expect("no error").map(|found| {
            let Range { start, end } = found.range;
            (
                found.contents.value,
                (start.line, start.character),
                (end.line, end.character),
            )
        })
    }

    fn hover(&self, line: i64, character: i64) -> Option<Hovered> {
        self.hover_in(PositionEncoding::Utf8, "file:///w/a.hozo", line, character)
    }
}

fn published(
    encoding: PositionEncoding,
    found: &[Found],
    files: &[SourceFile],
    previous: &[PublishDiagnosticsParams],
) -> Outbox {
    let got = ops().published(
        &"/w".to_string(),
        &encoding,
        &found.to_vec(),
        &files.to_vec(),
        &previous.to_vec(),
    );
    got.unwrap_or_else(|err| panic!("want no error, got {err}"))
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

impl Requirements for Cases {
    fn languageserver_req1(&self, t: &mut Suite) {
        t.case(
            "JSON のオブジェクトでなければ、id のない Unsupported",
            || {
                for body in ["", "[1]", "7", "{"] {
                    assert_eq!(received(body), unsupported(None), "{body}");
                }
            },
        );
        t.case(
            "method が文字列でなければ、id があっても、id のない Unsupported",
            || {
                assert_eq!(received(r#"{"id":1,"result":null}"#), unsupported(None));
                assert_eq!(received(r#"{"id":1,"method":3}"#), unsupported(None));
            },
        );
        t.case(
            "表にない method は、Unsupported。id は、JSON の字句",
            || {
                let got = received(r#"{"id":7,"method":"textDocument/hover","params":{}}"#);
                assert_eq!(got, unsupported(Some("7")));
                let got = received(r#"{"id":"a","method":"x"}"#);
                assert_eq!(got, unsupported(Some("\"a\"")));
                let got = received(r#"{"id":null,"method":"x"}"#);
                assert_eq!(got, unsupported(None));
                assert_eq!(
                    received(r#"{"method":"$/cancelRequest"}"#),
                    unsupported(None)
                );
            },
        );
        t.case("initialize は、id と、params。model にない項目は、読まない", || {
            let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":3,"rootUri":"file:///w","capabilities":{"general":{"positionEncodings":["utf-8"]},"window":{}}}}"#;
            let Incoming::Initialize(got) = received(body) else {
                panic!("want Initialize");
            };
            assert_eq!(got.id, "1");
            assert_eq!(got.params.root_uri.as_deref(), Some("file:///w"));
            assert_eq!(got.params.workspace_folders, None);
            assert_eq!(ops().encoding(&got.params).unwrap(), PositionEncoding::Utf8);
        });
        t.case(
            "id のない initialize、shutdown、documentSymbol、definition、hozo/vocabulary は、Unsupported",
            || {
                let body = r#"{"method":"initialize","params":{}}"#;
                assert_eq!(received(body), unsupported(None));
                assert_eq!(received(r#"{"method":"shutdown"}"#), unsupported(None));
                let body = r#"{"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
                assert_eq!(received(body), unsupported(None));
            },
        );
        t.case("hover は、id と、params", || {
            let params = r#"{"textDocument":{"uri":"file:///w/a.hozo"},"position":{"line":3,"character":4}}"#;
            let body = format!(r#"{{"id":6,"method":"textDocument/hover","params":{params}}}"#);
            let Incoming::Hover(got) = received(&body) else {
                panic!("want Hover");
            };
            assert_eq!(got.id, "6");
            assert_eq!(got.params.text_document.uri, "file:///w/a.hozo");
            assert_eq!((got.params.position.line, got.params.position.character), (3, 4));
            let body = format!(r#"{{"method":"textDocument/hover","params":{params}}}"#);
            assert_eq!(received(&body), unsupported(None));
            let body = r#"{"id":6,"method":"textDocument/hover","params":{"position":{"line":3,"character":4}}}"#;
            assert_eq!(received(body), unsupported(Some("6")));
        });
        t.case("definition は、id と、params", || {
            let params = r#"{"textDocument":{"uri":"file:///w/a.hozo"},"position":{"line":3,"character":4}}"#;
            let body = format!(r#"{{"id":6,"method":"textDocument/definition","params":{params}}}"#);
            let Incoming::Definition(got) = received(&body) else {
                panic!("want Definition");
            };
            assert_eq!(got.id, "6");
            assert_eq!(got.params.text_document.uri, "file:///w/a.hozo");
            assert_eq!((got.params.position.line, got.params.position.character), (3, 4));
            let body = format!(r#"{{"method":"textDocument/definition","params":{params}}}"#);
            assert_eq!(received(&body), unsupported(None));
            let body = r#"{"id":6,"method":"textDocument/definition","params":{"position":{"line":3,"character":4}}}"#;
            assert_eq!(received(body), unsupported(Some("6")));
        });
        t.case("hozo/vocabulary は、id と、params", || {
            let body = r#"{"id":8,"method":"hozo/vocabulary","params":{"uri":"hozo:plugin/v/spec/v.hozo"}}"#;
            let Incoming::Vocabulary(got) = received(body) else {
                panic!("want Vocabulary");
            };
            assert_eq!((got.id.as_str(), got.params.uri.as_str()), ("8", "hozo:plugin/v/spec/v.hozo"));
            let body = r#"{"method":"hozo/vocabulary","params":{"uri":"hozo:plugin/v/spec/v.hozo"}}"#;
            assert_eq!(received(body), unsupported(None));
            assert_eq!(received(r#"{"id":8,"method":"hozo/vocabulary","params":{}}"#), unsupported(Some("8")));
        });
        t.case("documentSymbol は、id と、params", || {
            let body = r#"{"id":5,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
            let Incoming::Symbols(got) = received(body) else {
                panic!("want Symbols");
            };
            assert_eq!(got.id, "5");
            assert_eq!(got.params.text_document.uri, "file:///w/a.hozo");
            let body = r#"{"id":5,"method":"textDocument/documentSymbol","params":{}}"#;
            assert_eq!(received(body), unsupported(Some("5")));
        });
        t.case("params が形に読めなければ、Unsupported。id は、あれば、それ", || {
            let body = r#"{"id":2,"method":"initialize","params":{"rootUri":5}}"#;
            assert_eq!(received(body), unsupported(Some("2")));
            let body = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
            assert_eq!(received(body), unsupported(None));
            assert_eq!(received(r#"{"method":"textDocument/didClose"}"#), unsupported(None));
        });
        t.case("params を読まない method", || {
            let kind =
                |method: &str| received(&format!(r#"{{"id":4,"method":"{method}","params":7}}"#));
            assert!(matches!(kind("initialized"), Incoming::Initialized(_)));
            assert!(matches!(kind("exit"), Incoming::Exit(_)));
            assert!(matches!(kind("textDocument/didSave"), Incoming::Saved(_)));
            assert!(matches!(
                kind("workspace/didChangeWatchedFiles"),
                Incoming::Watched(_)
            ));
            let Incoming::Shutdown(got) = kind("shutdown") else {
                panic!("want Shutdown");
            };
            assert_eq!(got.id, "4");
        });
        t.case("文書の通知", || {
            let body = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///w/a.hozo","languageId":"hozo","version":1,"text":"x"}}}"#;
            let Incoming::Opened(got) = received(body) else {
                panic!("want Opened");
            };
            assert_eq!(got.params, open("file:///w/a.hozo", "x"));
            let body = r#"{"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///w/a.hozo","version":2},"contentChanges":[{"text":"y"}]}}"#;
            let Incoming::Changed(got) = received(body) else {
                panic!("want Changed");
            };
            assert_eq!(got.params, change("file:///w/a.hozo", &["y"]));
            let body = r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///w/a.hozo"}}}"#;
            let Incoming::Closed(got) = received(body) else {
                panic!("want Closed");
            };
            assert_eq!(got.params, close("file:///w/a.hozo"));
        });
    }

    fn languageserver_req2(&self, t: &mut Suite) {
        let encoding = |all: Option<&[&str]>| ops().encoding(&params(None, &[], all)).unwrap();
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
            assert_eq!(ops().encoding(&bare).unwrap(), PositionEncoding::Utf16);
        });
    }

    fn languageserver_req3(&self, t: &mut Suite) {
        let root = |root: Option<&str>, folders: &[&str]| {
            ops().root_of(&params(root, folders, None)).unwrap()
        };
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
    }

    fn languageserver_req4(&self, t: &mut Suite) {
        t.case("選んだ数え方と、文書の同期の形", || {
            let got = ops().capabilities(&PositionEncoding::Utf8).unwrap();
            let json = hozo_runtime::json::to_string(&got).unwrap();
            assert_eq!(
                json,
                r#"{"capabilities":{"positionEncoding":"utf-8","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"documentSymbolProvider":true,"definitionProvider":true,"hoverProvider":true}}"#
            );
            let got = ops().capabilities(&PositionEncoding::Utf16).unwrap();
            assert_eq!(got.capabilities.position_encoding, PositionEncoding::Utf16);
        });
    }

    fn languageserver_req5(&self, t: &mut Suite) {
        let root = "/w".to_string();
        let before = || vec![document("a.hozo", "1"), document("b.hozo", "2")];
        t.case(
            "opened: なければ、後ろに足す。パスは、ルートからの相対",
            || {
                let got = ops().opened(&before(), &root, &open("file:///w/sub/c%20d.hozo", "3"));
                let mut want = before();
                want.push(document("sub/c d.hozo", "3"));
                assert_eq!(got.unwrap(), want);
            },
        );
        t.case(
            "opened: 同じ path の文書は、中身を替える。並びは、変えない",
            || {
                let got = ops().opened(&before(), &root, &open("file:///w/a.hozo", "9"));
                assert_eq!(
                    got.unwrap(),
                    vec![document("a.hozo", "9"), document("b.hozo", "2")]
                );
            },
        );
        t.case(
            "ルートの外のファイルは、絶対パス。hozo: の URI は、そのまま",
            || {
                let got = ops().opened(&vec![], &root, &open("file:///work/a.hozo", "1"));
                assert_eq!(got.unwrap(), vec![document("/work/a.hozo", "1")]);
                let got = ops().opened(
                    &vec![],
                    &root,
                    &open("hozo:plugin/http/spec/http.hozo", "1"),
                );
                assert_eq!(
                    got.unwrap(),
                    vec![document("hozo:plugin/http/spec/http.hozo", "1")]
                );
            },
        );
        t.case(
            "パスにならない URI の通知は、並びを変えない",
            || {
                let got = ops().opened(&before(), &root, &open("untitled:Untitled-1", "x"));
                assert_eq!(got.unwrap(), before());
                let got = ops().changed(&before(), &root, &change("git:/w/a.hozo", &["x"]));
                assert_eq!(got.unwrap(), before());
                let got = ops().closed(&before(), &root, &close("untitled:a.hozo"));
                assert_eq!(got.unwrap(), before());
            },
        );
        t.case(
            "changed: 最後の要素の text。開いていなければ、足す",
            || {
                let got = ops().changed(&before(), &root, &change("file:///w/b.hozo", &["x", "y"]));
                assert_eq!(
                    got.unwrap(),
                    vec![document("a.hozo", "1"), document("b.hozo", "y")]
                );
                let got = ops().changed(&vec![], &root, &change("file:///w/b.hozo", &["y"]));
                assert_eq!(got.unwrap(), vec![document("b.hozo", "y")]);
            },
        );
        t.case(
            "changed: contentChanges が空なら、変えない",
            || {
                let got = ops().changed(&before(), &root, &change("file:///w/b.hozo", &[]));
                assert_eq!(got.unwrap(), before());
            },
        );
        t.case(
            "closed: 同じ path の文書を除く。なければ、変えない",
            || {
                let got = ops().closed(&before(), &root, &close("file:///w/a.hozo"));
                assert_eq!(got.unwrap(), vec![document("b.hozo", "2")]);
                let got = ops().closed(&before(), &root, &close("file:///w/c.hozo"));
                assert_eq!(got.unwrap(), before());
            },
        );
    }

    fn languageserver_req6(&self, t: &mut Suite) {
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
    }

    fn languageserver_req7(&self, t: &mut Suite) {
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
    }

    fn languageserver_req8(&self, t: &mut Suite) {
        let root = "/w".to_string();
        let open = vec![document("a.hozo", "1"), document("/x/b.hozo", "2")];
        let at = |uri: &str| ops().open_at(&open, &root, &uri.to_string()).unwrap();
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
                let got = ops().symbols(&PositionEncoding::Utf8, &String::new(), &outline);
                assert_eq!(got.unwrap()[0].kind, want, "{kind:?}");
            }
        });
        t.case("symbols: 同じ形の木。位置は、content の行で数える", || {
            let outline = vec![
                symbol("a", SymbolKind::Model, vec![symbol("f", SymbolKind::Field, Vec::new())]),
                symbol("b", SymbolKind::Op, Vec::new()),
            ];
            let content = "x\n😀😀😀😀😀😀😀😀\n".to_string();
            let got = ops().symbols(&PositionEncoding::Utf16, &content, &outline).unwrap();
            let json = hozo_runtime::json::to_string(&got).unwrap();
            let range = r#""range":{"start":{"line":1,"character":0},"end":{"line":1,"character":16}},"selectionRange":{"start":{"line":1,"character":4},"end":{"line":1,"character":6}}"#;
            assert_eq!(
                json,
                format!(
                    r#"[{{"name":"a","kind":23,{range},"children":[{{"name":"f","kind":8,{range},"children":[]}}]}},{{"name":"b","kind":12,{range},"children":[]}}]"#
                )
            );
        });
    }

    fn languageserver_req9(&self, t: &mut Suite) {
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
            let got = ops().definition(&"/w".to_string(), &encoding, &params, &references, &files);
            got.unwrap().map(|found| {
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
                let got = ops().definition(&"/w".to_string(), &Utf8, &params, &references, &files);
                let range = got.unwrap().unwrap().range;
                assert_eq!((range.start.line, range.start.character), (0, 14));
            },
        );
    }

    fn languageserver_req10(&self, t: &mut Suite) {
        let files = vec![
            source("hozo:plugin/v/spec/a.hozo", "a"),
            source("hozo:plugin/v/spec/b.hozo", "b"),
        ];
        let ask = |uri: &str| {
            let params = VocabularyParams {
                uri: uri.to_string(),
            };
            let got = ops().vocabulary(&params, &files).unwrap();
            got.map(|found| found.content)
        };
        t.case("path が、uri と同じファイルの、中身", || {
            assert_eq!(ask("hozo:plugin/v/spec/b.hozo").as_deref(), Some("b"));
        });
        t.case("なければ、ない", || {
            assert_eq!(ask("hozo:plugin/v/spec/c.hozo"), None);
        });
    }

    fn languageserver_req12(&self, t: &mut Suite) {
        t.case("見出しは、宣言の語と名前。説明は、`description.body`", || {
            let spec = Spec::new("/**\n * M の説明。\n *\n * 二つ目の段落。\n */\nmodel M { id: string; }\nstate rows: list<M>;\n");
            assert_eq!(
                spec.hover(6, 18),
                Some((
                    "```hozo\nmodel M\n```\n\nM の説明。\n\n二つ目の段落。\n".to_string(),
                    (6, 17),
                    (6, 18)
                ))
            );
        });
        t.case("宣言ごとの語。説明のない宣言は、コードブロックだけ", || {
            let spec = Spec::new("namespace a {\n  model M { id: string; }\n  scalar S extends string;\n  ambient scalar T;\n  union U { A: \"a\"; }\n  state rows: list<M>;\n  exception E;\n  classify K of M { One; Two; }\n  effect fn add(m: M): effects rows.post;\n  read fn all(): M[] reads rows;\n  ambient now: string;\n  decorator d for model;\n  decorator fn w(next: fn) { next(); }\n  @d\n  model N { s: S; t: T; u: U; }\n  @w\n  fn f(m: M) {\n    add(m);\n    val xs = all();\n    val l = [rows, now];\n    match (m by K) { One => add(m); else => throw E; };\n  }\n}\n");
            let heading = |line: i64, character: i64| {
                let (value, ..) = spec.hover(line, character).expect("a hover");
                value
            };
            let block = |head: &str| format!("```hozo\n{head}\n```\n");
            assert_eq!(heading(14, 15), block("scalar a.S"));
            assert_eq!(heading(14, 21), block("ambient scalar a.T"));
            assert_eq!(heading(14, 27), block("union a.U"));
            assert_eq!(heading(13, 3), block("decorator a.d"));
            assert_eq!(heading(15, 3), block("decorator fn a.w"));
            assert_eq!(heading(16, 10), block("model a.M"));
            assert_eq!(heading(17, 4), block("effect fn a.add"));
            assert_eq!(heading(18, 13), block("read fn a.all"));
            assert_eq!(heading(19, 13), block("state a.rows"));
            assert_eq!(heading(19, 19), block("ambient a.now"));
            assert_eq!(heading(20, 16), block("classify a.K"));
            assert_eq!(heading(20, 50), block("exception a.E"));
        });
        t.case("op は、`signature` の一覧が続く", || {
            let mut spec = Spec::new("/** f の説明 */\nfn f(): void;\nfn g() { f(); }\n");
            let hover = |spec: &Spec| spec.hover(2, 9).expect("a hover").0;
            let direct = |state: &str, operation: Operation| {
                EffectRef::Direct(DirectEffect {
                    state: state.to_string(),
                    operation,
                })
            };
            let named = |effect: &str| {
                EffectRef::Named(NamedEffect {
                    effect: effect.to_string(),
                })
            };
            spec.sign(Signature {
                exceptions: Vec::new(),
                effects: Vec::new(),
                relations: Vec::new(),
                success_effects: Vec::new(),
                reads: Vec::new(),
                pure: true,
            });
            assert_eq!(
                hover(&spec),
                "```hozo\nfn f\n```\n\nf の説明\n\nthrows: なし\n\neffects: なし\n\n純粋\n"
            );
            let relation = |exception: &str, effect: EffectRef, state: EffectState| {
                SignatureRelation {
                    exception: exception.to_string(),
                    effect,
                    state,
                }
            };
            spec.sign(Signature {
                exceptions: vec!["a.E".to_string(), "F".to_string(), "G".to_string(), "H".to_string()],
                effects: vec![named("a.add"), direct("rows", Operation::Post), direct("cur", Operation::Put), direct("cur", Operation::Delete)],
                relations: vec![
                    relation("a.E", named("a.add"), EffectState::Prevented),
                    relation("F", named("a.add"), EffectState::Unknown),
                    relation("a.E", direct("rows", Operation::Post), EffectState::Kept),
                    relation("a.E", direct("cur", Operation::Put), EffectState::Prevented),
                    relation("G", named("a.add"), EffectState::Kept),
                    relation("G", direct("cur", Operation::Delete), EffectState::Kept),
                    relation("H", named("a.add"), EffectState::Prevented),
                ],
                success_effects: Vec::new(),
                reads: vec!["rows".to_string(), "a.cur".to_string()],
                pure: false,
            });
            assert_eq!(
                hover(&spec),
                "```hozo\nfn f\n```\n\nf の説明\n\nthrows:\n- `a.E` — prevents a.add | cur.put, keeps rows.post\n- `F`\n- `G` — keeps a.add | cur.delete\n- `H` — prevents a.add\n\neffects:\n- `a.add`\n- `rows.post`\n- `cur.put`\n- `cur.delete`\n\nreads:\n- `rows`\n- `a.cur`\n"
            );
        });
        t.case(
            "`range` は、名前の範囲を、選んだ数え方で数えたもの。名前の終わりも、名前のうち",
            || {
                let spec = Spec::new("model M { }\n/* あ😀 */ model N { m: M; }\n");
                let at = |encoding: PositionEncoding, character: i64| {
                    spec.hover_in(encoding, "file:///w/a.hozo", 1, character)
                        .map(|(_, start, end)| (start, end))
                };
                assert_eq!(at(PositionEncoding::Utf16, 23), Some(((1, 23), (1, 24))));
                assert_eq!(at(PositionEncoding::Utf16, 24), Some(((1, 23), (1, 24))));
                assert_eq!(at(PositionEncoding::Utf8, 27), Some(((1, 27), (1, 28))));
                assert_eq!(at(PositionEncoding::Utf16, 22), None);
                assert_eq!(at(PositionEncoding::Utf16, 25), None);
            },
        );
        t.case(
            "名前がないか、ファイルがないか、見えている名前か、宣言が IR になければ、ない",
            || {
                let mut spec = Spec::new("model M { }\nmodel N { m: M; }\n");
                assert_eq!(spec.hover(0, 6), None);
                assert_eq!(
                    spec.hover_in(PositionEncoding::Utf8, "file:///w/b.hozo", 1, 13),
                    None
                );
                assert!(spec.hover(1, 13).is_some());
                spec.references[0].local = true;
                assert_eq!(spec.hover(1, 13), None);
                spec.references[0].local = false;
                spec.program.namespaces[0].name = "a".to_string();
                assert_eq!(spec.hover(1, 13), None);
                spec.program.namespaces[0].name = String::new();
                spec.program.namespaces[0].decls.remove(0);
                assert_eq!(spec.hover(1, 13), None);
            },
        );
        t.case(
            "`description.body` が空の宣言は、説明を持たない",
            || {
                let spec =
                    Spec::new("/**\n * @param m 引数\n */\nmodel M { }\nmodel N { m: M; }\n");
                let (value, ..) = spec.hover(4, 13).expect("a hover");
                assert_eq!(value, "```hozo\nmodel M\n```\n");
            },
        );
        t.case("同じ名前の宣言は、最初のもの", || {
            let spec = Spec::new("/** 一つ目 */\nfn h(one: int): void;\n/** 二つ目 */\nfn h(two: int, three: int): void;\nfn g() { h(1); }\n");
            let (value, ..) = spec.hover(4, 9).expect("a hover");
            assert!(value.starts_with("```hozo\nfn h\n```\n\n一つ目\n"), "{value}");
        });
    }

    fn languageserver_req11(&self, t: &mut Suite) {
        t.case("warning LSP_REQ2。メッセージの後ろに、reason。ファイルと位置は、持たない", || {
            let got = ops().interrupted(&"p: 止まった".to_string()).unwrap();
            let want = Found {
                severity: Severity::Warning,
                code: "LSP_REQ2".to_string(),
                message: "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: p: 止まった".to_string(),
                file: None,
                range: None,
            };
            assert_eq!(got, want);
        });
    }
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
