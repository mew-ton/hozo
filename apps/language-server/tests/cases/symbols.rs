use super::*;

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
