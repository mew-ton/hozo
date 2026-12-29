//! `Requirement.CLI_REQ24` のケース。

use super::*;

pub(super) fn cli_req24(t: &mut Suite) {
    t.case("Initialize: 能力を答える。数え方は、クライアントが utf-8 を挙げれば、utf-8", || {
            let p = Project::configured();
            let got = p.serve(&[p.initialize()]);
            assert_eq!(got, vec![r#"{"jsonrpc":"2.0","id":1,"result":{"capabilities":{"positionEncoding":"utf-8","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"documentSymbolProvider":true,"definitionProvider":true,"hoverProvider":true}}}"#]);
        });
    t.case("Shutdown は、null を答える。id を持つ Unsupported は、誤りを答え、持たなければ、何もしない", || {
            let got = Project::configured().serve(&[
                r#"{"jsonrpc":"2.0","id":"a","method":"textDocument/hover","params":{}}"#.to_string(),
                notice("$/cancelRequest", r#"{"id":1}"#),
                "[]".to_string(),
                r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
            ]);
            let want = vec![
                r#"{"jsonrpc":"2.0","id":"a","error":{"code":-32601,"message":"method not found"}}"#,
                r#"{"jsonrpc":"2.0","id":2,"result":null}"#,
            ];
            assert_eq!(got, want);
        });
    t.case("Symbols: 開いている文書の、宣言の木を答える。開いていなければ、空の並び", || {
            let p = Project::configured();
            let symbols = |id: i64, uri: &str| {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/documentSymbol","params":{{"textDocument":{{"uri":"{uri}"}}}}}}"#
                )
            };
            let got = p.serve(&[
                p.initialize(),
                symbols(2, &p.uri("spec/a.hozo")),
                did_open(&p.uri("spec/a.hozo"), "/** あ */ fn f();\n"),
                symbols(3, &p.uri("spec/a.hozo")),
            ]);
            let answers: Vec<&String> = got.iter().filter(|body| !body.contains("method")).collect();
            assert_eq!(answers[1], r#"{"jsonrpc":"2.0","id":2,"result":[]}"#);
            assert_eq!(
                answers[2],
                r#"{"jsonrpc":"2.0","id":3,"result":[{"name":"f","kind":12,"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":18}},"selectionRange":{"start":{"line":0,"character":14},"end":{"line":0,"character":15}},"children":[]}]}"#
            );
        });
    t.case("Definition: 名前が指す宣言の位置を答える。開いている文書の中身で、求める。なければ、null", || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n");
            p.file("spec/a.hozo", "namespace a {\n  model M { id: string; }\n}\n");
            p.file("spec/b.hozo", "namespace a {\n}\n");
            let definition = |id: i64, line: i64, character: i64| {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/definition","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":{line},"character":{character}}}}}}}"#,
                    p.uri("spec/b.hozo")
                )
            };
            let got = p.serve(&[
                p.initialize(),
                definition(2, 1, 22),
                did_open(&p.uri("spec/b.hozo"), "namespace a {\n  /** あ */ state s: M?;\n}\n"),
                definition(3, 1, 22),
                definition(4, 1, 8),
            ]);
            let answers: Vec<&String> = got.iter().filter(|body| !body.contains("method")).collect();
            assert_eq!(answers[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
            assert_eq!(
                answers[2],
                &format!(
                    r#"{{"jsonrpc":"2.0","id":3,"result":{{"uri":"{}","range":{{"start":{{"line":1,"character":8}},"end":{{"line":1,"character":9}}}}}}}}"#,
                    p.uri("spec/a.hozo")
                )
            );
            assert_eq!(answers[3], r#"{"jsonrpc":"2.0","id":4,"result":null}"#);
        });
    t.case("Hover: 名前が指す宣言の説明を答える。開いている文書の中身で、求める。なければ、null", || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n");
            p.file("spec/a.hozo", "namespace a {\n  /** M の説明 */\n  model M { id: string; }\n}\n");
            p.file("spec/b.hozo", "namespace a {\n}\n");
            let hover = |id: i64, line: i64, character: i64| {
                format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/hover","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":{line},"character":{character}}}}}}}"#,
                    p.uri("spec/b.hozo")
                )
            };
            let got = p.serve(&[
                p.initialize(),
                hover(2, 1, 22),
                did_open(&p.uri("spec/b.hozo"), "namespace a {\n  /** あ */ state s: M?;\n}\n"),
                hover(3, 1, 22),
                hover(4, 1, 8),
            ]);
            let answers: Vec<&String> = got.iter().filter(|body| !body.contains("method")).collect();
            assert_eq!(answers[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
            assert_eq!(
                answers[2],
                r#"{"jsonrpc":"2.0","id":3,"result":{"contents":{"kind":"markdown","value":"```hozo\nmodel M\n```\n\nM の説明\n"},"range":{"start":{"line":1,"character":22},"end":{"line":1,"character":23}}}}"#
            );
            assert_eq!(answers[3], r#"{"jsonrpc":"2.0","id":4,"result":null}"#);
        });
    t.case("Hover: 設定の選ぶファイルを読めなければ、null", || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nsources = [\"[\"]\n");
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":0,"character":0}}}}}}"#,
                p.uri("spec/b.hozo")
            );
            assert_eq!(p.serve(&[body]), vec![r#"{"jsonrpc":"2.0","id":2,"result":null}"#]);
        });
    t.case("Vocabulary: 設定の選ぶ語彙のファイルの中身を答える。なければ、null", || {
            let p = Project::configured();
            p.file("hozo.toml", &reading(&["v"]))
                .manifest("plugins/v/hozo-plugin.toml", SUPPLYING)
                .file("plugins/v/spec/v.hozo", "namespace v { }\n");
            let vocabulary = |id: i64, uri: &str| {
                format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"hozo/vocabulary","params":{{"uri":"{uri}"}}}}"#)
            };
            let got = p.serve(&[
                vocabulary(2, "hozo:plugin/v/spec/v.hozo"),
                vocabulary(3, "hozo:plugin/v/spec/w.hozo"),
            ]);
            let want = vec![
                r#"{"jsonrpc":"2.0","id":2,"result":{"content":"namespace v { }\n"}}"#,
                r#"{"jsonrpc":"2.0","id":3,"result":null}"#,
            ];
            assert_eq!(got, want);
        });
    t.case("Vocabulary: 設定の選ぶファイルを読めなければ、null", || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nsources = [\"[\"]\n");
            let body = r#"{"jsonrpc":"2.0","id":2,"method":"hozo/vocabulary","params":{"uri":"hozo:plugin/v/spec/v.hozo"}}"#;
            assert_eq!(p.serve(&[body.to_string()]), vec![r#"{"jsonrpc":"2.0","id":2,"result":null}"#]);
        });
    t.case("Definition: 設定の選ぶファイルを読めなければ、null", || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nsources = [\"[\"]\n");
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{{"textDocument":{{"uri":"{}"}},"position":{{"line":0,"character":0}}}}}}"#,
                p.uri("spec/b.hozo")
            );
            assert_eq!(p.serve(&[body]), vec![r#"{"jsonrpc":"2.0","id":2,"result":null}"#]);
        });
    t.case(
        "Exit を読んだら、終わる。後ろのメッセージは、読まない",
        || {
            let got = Project::configured().serve(&[
                notice("exit", "null"),
                r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
            ]);
            assert_eq!(got, Vec::<String>::new());
        },
    );
    t.case("標準入力が、空でも、終了コードは 0", || {
        let (code, written, _) = Project::configured().serve_raw(Vec::new());
        assert_eq!((code, written.len()), (0, 0));
    });
    t.case("ほかのヘッダは、読まない。本文のバイト数は、Content-Length のもの", || {
            let body = r#"{"jsonrpc":"2.0","id":"あ","method":"x"}"#;
            let input = format!("Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            let (code, written, _) = Project::configured().serve_raw(input.into_bytes());
            let want = framed(r#"{"jsonrpc":"2.0","id":"あ","error":{"code":-32601,"message":"method not found"}}"#);
            assert_eq!((code, written), (0, want));
        });
    let shutdown = r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#;
    let broken: &[(&str, Vec<u8>)] = &[
        (
            "Content-Length がない",
            format!("Content-Type: x\r\n\r\n{shutdown}").into_bytes(),
        ),
        (
            "Content-Length が、数でない",
            format!("Content-Length: many\r\n\r\n{shutdown}").into_bytes(),
        ),
    ];
    for (name, input) in broken {
        t.case(
            &format!("{name}なら、終わる。終了コードは 0"),
            || {
                let mut all = framed(shutdown);
                all.extend_from_slice(input);
                all.extend_from_slice(&framed(shutdown));
                let (code, written, _) = Project::configured().serve_raw(all);
                assert_eq!(
                    (code, written),
                    (0, framed(r#"{"jsonrpc":"2.0","id":2,"result":null}"#))
                );
            },
        );
    }
    t.case(
        "本文が、足りなければ、終わる。終了コードは 0",
        || {
            let mut all = framed(shutdown);
            let short = format!("Content-Length: {}\r\n\r\n{shutdown}", shutdown.len() + 1);
            all.extend_from_slice(short.as_bytes());
            let (code, written, _) = Project::configured().serve_raw(all);
            assert_eq!(
                (code, written),
                (0, framed(r#"{"jsonrpc":"2.0","id":2,"result":null}"#))
            );
        },
    );
    t.case(
        "Initialize を読むまでのルートは、作業ディレクトリ。数え方は、Utf16",
        || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC);
            let got = p.serve(&[INITIALIZED.to_string()]);
            assert_eq!(
                published(&got),
                vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 46)])]
            );
        },
    );
    t.case(
        "rootOf が、なければ、ルートは、作業ディレクトリ",
        || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC);
            let initialize =
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#;
            let got = p.serve(&[initialize.to_string(), INITIALIZED.to_string()]);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 46)])]
            );
        },
    );
    t.case("二度目の Initialize で、rootOf が、なければ、ルートは、作業ディレクトリに戻る", || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC).file("sub/b.hozo", "");
            let root = p.uri("sub");
            let first = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root}"}}}}"#);
            let second = r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{}}"#;
            let got = p.serve(&[first, second.to_string(), INITIALIZED.to_string()]);
            assert_eq!(published(&got[2..]), vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 46)])]);
        });
    t.case("Initialize の後のルートは、rootUri のディレクトリ", || {
            let p = Project::configured();
            p.file("a.hozo", SOUND_SPEC).file("sub/b.hozo", BROKEN_SPEC).file("sub/hozo.toml", "");
            let root = p.uri("sub");
            let initialize = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root}"}}}}"#);
            let got = p.serve(&[initialize, INITIALIZED.to_string()]);
            assert_eq!(published(&got[1..]), vec![publish(&p.uri("sub/b.hozo"), &[("RES_REQ1", 0, 46)])]);
        });
}
