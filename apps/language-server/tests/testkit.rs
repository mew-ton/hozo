//! 葉の、単体テスト。

use hozo_analyzer::generated::{Declared, Reference, Symbol, SymbolKind, Token};
use hozo_common::generated::{
    Diagnostic as Found, Position as At, Range as Span, Severity, SourceFile,
};
use hozo_language_server::generated::testkit::*;
use hozo_language_server::generated::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DocumentSymbol, HoverResult, Incoming, InitializeParams, Location, OpenDocument, Position,
    PositionEncoding, PublishDiagnosticsParams, TextDocumentContentChangeEvent,
    TextDocumentIdentifier, TextDocumentItem, TextDocumentPositionParams, VocabularyParams,
    VocabularyResult,
};
use hozo_language_server::LanguageServer;
use hozo_runtime::Error;

type Got<T> = Result<T, Error>;

struct Cases;

type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

fn then<T: 'static>(check: impl Fn(&T) + 'static) -> Then<T> {
    Some(Box::new(move |got: &Got<T>| check(got.as_ref().unwrap())))
}

fn rooted(uri: &str) -> InitializeParams {
    InitializeParams {
        root_uri: Some(uri.to_string()),
        workspace_folders: None,
        capabilities: None,
    }
}

fn document(path: &str, content: &str) -> OpenDocument {
    OpenDocument {
        path: path.to_string(),
        content: content.to_string(),
    }
}

fn identifier() -> TextDocumentIdentifier {
    TextDocumentIdentifier {
        uri: "file:///w/a.hozo".to_string(),
    }
}

fn notice(uri: &str) -> PublishDiagnosticsParams {
    PublishDiagnosticsParams {
        uri: uri.to_string(),
        diagnostics: vec![],
    }
}

impl ReceivedCases for Cases {
    fn ok(&self) -> ReceivedCase {
        ReceivedCase {
            body: r#"{"method":"exit"}"#.to_string(),
            then: then(|got: &Incoming| assert!(matches!(got, Incoming::Exit(_)))),
        }
    }
}

impl EncodingCases for Cases {
    fn ok(&self) -> EncodingCase {
        EncodingCase {
            params: rooted("file:///w"),
            then: then(|got: &PositionEncoding| assert_eq!(*got, PositionEncoding::Utf16)),
        }
    }
}

impl FilePathCases for Cases {
    fn ok(&self) -> FilePathCase {
        FilePathCase {
            uri: "file://host/a%2Fb/c%zz".to_string(),
            then: then(|got: &Option<String>| assert_eq!(got.as_deref(), Some("/a/b/c%zz"))),
        }
    }
}

impl RootOfCases for Cases {
    fn ok(&self) -> RootOfCase {
        RootOfCase {
            params: rooted("file:///w"),
            then: then(|got: &Option<String>| assert_eq!(got.as_deref(), Some("/w"))),
        }
    }
}

impl PathOfCases for Cases {
    fn ok(&self) -> PathOfCase {
        PathOfCase {
            root: "/w/".to_string(),
            uri: "file:///w/a/b.hozo".to_string(),
            then: then(|got: &Option<String>| assert_eq!(got.as_deref(), Some("a/b.hozo"))),
        }
    }
}

impl ReplacedCases for Cases {
    fn ok(&self) -> ReplacedCase {
        ReplacedCase {
            documents: vec![document("a.hozo", "1")],
            document: document("a.hozo", "2"),
            then: then(|got: &Vec<OpenDocument>| assert_eq!(*got, vec![document("a.hozo", "2")])),
        }
    }
}

impl OpenedCases for Cases {
    fn ok(&self) -> OpenedCase {
        OpenedCase {
            documents: vec![],
            root: "/w".to_string(),
            params: DidOpenTextDocumentParams {
                text_document: TextDocumentItem {
                    uri: "file:///w/a.hozo".to_string(),
                    text: "1".to_string(),
                },
            },
            then: then(|got: &Vec<OpenDocument>| assert_eq!(*got, vec![document("a.hozo", "1")])),
        }
    }
}

impl ChangedCases for Cases {
    fn ok(&self) -> ChangedCase {
        ChangedCase {
            documents: vec![document("a.hozo", "1")],
            root: "/w".to_string(),
            params: DidChangeTextDocumentParams {
                text_document: identifier(),
                content_changes: vec![TextDocumentContentChangeEvent {
                    text: "2".to_string(),
                }],
            },
            then: then(|got: &Vec<OpenDocument>| assert_eq!(*got, vec![document("a.hozo", "2")])),
        }
    }
}

impl ClosedCases for Cases {
    fn ok(&self) -> ClosedCase {
        ClosedCase {
            documents: vec![document("a.hozo", "1")],
            root: "/w".to_string(),
            params: DidCloseTextDocumentParams {
                text_document: identifier(),
            },
            then: then(|got: &Vec<OpenDocument>| assert_eq!(*got, vec![])),
        }
    }
}

impl OpenAtCases for Cases {
    fn ok(&self) -> OpenAtCase {
        OpenAtCase {
            documents: vec![document("a.hozo", "1")],
            root: "/w".to_string(),
            uri: "file:///w/a.hozo".to_string(),
            then: then(|got: &Option<OpenDocument>| {
                assert_eq!(got, &Some(document("a.hozo", "1")))
            }),
        }
    }
}

impl SymbolsCases for Cases {
    fn ok(&self) -> SymbolsCase {
        let at = |col: i64| At { line: 1, col };
        SymbolsCase {
            encoding: PositionEncoding::Utf8,
            content: "fn f();".to_string(),
            outline: vec![Symbol {
                name: "f".to_string(),
                kind: SymbolKind::Op,
                range: Span {
                    start: at(1),
                    end: at(8),
                },
                selection: Span {
                    start: at(4),
                    end: at(5),
                },
                children: Vec::new(),
            }],
            then: then(|got: &Vec<DocumentSymbol>| {
                assert_eq!((got[0].kind, got[0].range.end.character), (12, 7));
            }),
        }
    }
}

impl PlacedCases for Cases {
    fn ok(&self) -> PlacedCase {
        PlacedCase {
            encoding: PositionEncoding::Utf16,
            content: "x\n😀y".to_string(),
            position: Position {
                line: 1,
                character: 2,
            },
            then: then(|got: &At| assert_eq!((got.line, got.col), (2, 2))),
        }
    }
}

impl DefinitionCases for Cases {
    fn ok(&self) -> DefinitionCase {
        let token = |from: i64| Token {
            text: "M".to_string(),
            range: Span {
                start: At { line: 1, col: from },
                end: At {
                    line: 1,
                    col: from + 1,
                },
            },
        };
        DefinitionCase {
            root: "/w".to_string(),
            encoding: PositionEncoding::Utf8,
            params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: "file:///w/a.hozo".to_string(),
                },
                position: Position {
                    line: 0,
                    character: 3,
                },
            },
            references: vec![Reference {
                file: "a.hozo".to_string(),
                name: token(4),
                target: Declared {
                    file: "b.hozo".to_string(),
                    namespace: String::new(),
                    name: token(7),
                },
                local: false,
            }],
            files: vec![SourceFile {
                path: "a.hozo".to_string(),
                content: "x: M;".to_string(),
            }],
            then: then(|got: &Option<Location>| {
                let found = got.as_ref().expect("want a location");
                assert_eq!(
                    (found.uri.as_str(), found.range.start.character),
                    ("file:///w/b.hozo", 6)
                );
            }),
        }
    }
}

impl HoverCases for Cases {
    /// 解析のツールの答えを、そのまま渡す: 型の名前のホバーは、その model の見出し。
    fn ok(&self) -> HoverCase {
        let files = vec![SourceFile {
            path: "a.hozo".to_string(),
            content: "model M { }\nmodel N { m: M; }\n".to_string(),
        }];
        let analyzer = hozo_analyzer::ops();
        let analysis = analyzer.analyze(&files, &Vec::new(), &Vec::new());
        HoverCase {
            root: "/w".to_string(),
            encoding: PositionEncoding::Utf8,
            params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: "file:///w/a.hozo".to_string(),
                },
                position: Position {
                    line: 1,
                    character: 13,
                },
            },
            references: analyzer
                .references(&files, &Vec::new())
                .expect("references"),
            program: analysis.expect("an analysis").program,
            files,
            then: then(|got: &Option<HoverResult>| {
                let found = got.as_ref().expect("want a hover");
                assert_eq!(found.contents.value, "```hozo\nmodel M\n```\n");
            }),
        }
    }
}

impl VocabularyCases for Cases {
    fn ok(&self) -> VocabularyCase {
        let path = "hozo:plugin/v/spec/v.hozo".to_string();
        VocabularyCase {
            params: VocabularyParams { uri: path.clone() },
            files: vec![SourceFile {
                path,
                content: "x".to_string(),
            }],
            then: then(|got: &Option<VocabularyResult>| {
                assert_eq!(got.as_ref().map(|found| found.content.as_str()), Some("x"));
            }),
        }
    }
}

impl InterruptedCases for Cases {
    fn ok(&self) -> InterruptedCase {
        InterruptedCase {
            reason: "x".to_string(),
            then: then(|got: &Found| assert_eq!(got.code, "LSP_REQ2")),
        }
    }
}

impl UnconfiguredCases for Cases {
    fn ok(&self) -> UnconfiguredCase {
        UnconfiguredCase {
            files: vec![SourceFile {
                path: "a.hozo".to_string(),
                content: String::new(),
            }],
            then: then(|got: &Vec<Found>| assert_eq!(got[0].code, "LSP_REQ1")),
        }
    }
}

impl UriOfCases for Cases {
    fn ok(&self) -> UriOfCase {
        UriOfCase {
            root: "/w/".to_string(),
            path: "a b.hozo".to_string(),
            then: then(|got: &String| assert_eq!(got, "file:///w/a%20b.hozo")),
        }
    }
}

impl CountedCases for Cases {
    fn ok(&self) -> CountedCase {
        CountedCase {
            encoding: PositionEncoding::Utf16,
            content: Some("x\n😀y".to_string()),
            at: At { line: 2, col: 2 },
            then: then(|got: &Position| assert_eq!((got.line, got.character), (1, 2))),
        }
    }
}

impl GroupedCases for Cases {
    fn ok(&self) -> GroupedCase {
        GroupedCase {
            root: "/w".to_string(),
            encoding: PositionEncoding::Utf8,
            found: vec![Found {
                severity: Severity::Warning,
                code: "DOC_REQ1".to_string(),
                message: "説明がない".to_string(),
                file: Some("a.hozo".to_string()),
                range: None,
            }],
            files: vec![SourceFile {
                path: "a.hozo".to_string(),
                content: String::new(),
            }],
            then: then(|got: &Vec<PublishDiagnosticsParams>| {
                assert_eq!(got[0].uri, "file:///w/a.hozo");
                assert_eq!(got[0].diagnostics[0].severity, 2);
            }),
        }
    }
}

impl ChangedSinceCases for Cases {
    fn ok(&self) -> ChangedSinceCase {
        ChangedSinceCase {
            current: vec![],
            previous: vec![notice("file:///w/a.hozo")],
            then: then(|got: &Vec<PublishDiagnosticsParams>| {
                assert_eq!(*got, vec![notice("file:///w/a.hozo")]);
            }),
        }
    }
}

impl LeafCases for Cases {
    fn received(&self) -> &dyn ReceivedCases {
        self
    }
    fn encoding(&self) -> &dyn EncodingCases {
        self
    }
    fn file_path(&self) -> &dyn FilePathCases {
        self
    }
    fn root_of(&self) -> &dyn RootOfCases {
        self
    }
    fn path_of(&self) -> &dyn PathOfCases {
        self
    }
    fn replaced(&self) -> &dyn ReplacedCases {
        self
    }
    fn opened(&self) -> &dyn OpenedCases {
        self
    }
    fn changed(&self) -> &dyn ChangedCases {
        self
    }
    fn closed(&self) -> &dyn ClosedCases {
        self
    }
    fn open_at(&self) -> &dyn OpenAtCases {
        self
    }
    fn symbols(&self) -> &dyn SymbolsCases {
        self
    }
    fn placed(&self) -> &dyn PlacedCases {
        self
    }
    fn definition(&self) -> &dyn DefinitionCases {
        self
    }
    fn hover(&self) -> &dyn HoverCases {
        self
    }
    fn vocabulary(&self) -> &dyn VocabularyCases {
        self
    }
    fn interrupted(&self) -> &dyn InterruptedCases {
        self
    }
    fn unconfigured(&self) -> &dyn UnconfiguredCases {
        self
    }
    fn uri_of(&self) -> &dyn UriOfCases {
        self
    }
    fn counted(&self) -> &dyn CountedCases {
        self
    }
    fn grouped(&self) -> &dyn GroupedCases {
        self
    }
    fn changed_since(&self) -> &dyn ChangedSinceCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&LanguageServer, &Cases);
}
