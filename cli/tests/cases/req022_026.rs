//! `Requirement.CLI_REQ22` から `Requirement.CLI_REQ26` までのケース。

use super::*;

pub(super) fn cli_req22(t: &mut Suite) {
    const ANALYZE: [&str; 3] = ["coverage-analyze", "--coverage", "cover.out"];
    const TEST: &str = "gen/a/a_test.go";
    const MAP: &str = "gen/a/hozo-tests.go.json";
    const TESTS: &str =
        r#"{"tests":[{"name":"T","file":"gen/a/a_test.go","lines":{"start":3,"end":5}}]}"#;
    const COUNT: &str = "0 errors, 0 warnings\n";
    /// 名前空間 `a` の出力に、トランスパイラ `go` が、テストのファイルと、テスト `T`（3〜5 行目）の対応表を返すプロジェクト。
    /// プラグイン `golang` は、カバレッジを読める。カバレッジのファイルは、`cover.out`。
    fn tested() -> Project {
        let p = emitting(&[("a", "gen/a")]);
        p.manifest(
            "plugins/golang/hozo-plugin.toml",
            &format!("{GO}\n[coverage]\nenabled = true\n"),
        )
        .file("cover.out", "mode: set\n");
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers =
            vec![answered(order, &[&[(TEST, "package a\n"), (MAP, TESTS)]])];
        p
    }
    /// プラグイン `golang` が、`query` に、`TEST` の `lines` を実行済みと答える。
    fn replied(query: &Query, lines: &[(i64, i64)]) -> Covered {
        let lines = lines.iter().map(|&(start, end)| LineRange { start, end });
        Covered {
            answers: vec![Reply {
                query: query.clone(),
                response: CoverageResponse {
                    recognized: true,
                    files: vec![CoveredFile {
                        path: TEST.to_string(),
                        lines: lines.collect(),
                    }],
                },
            }],
            diagnostics: vec![],
        }
    }
    /// 一度走らせて、送った `coverage` を取り、その応答を `lines` にして、もう一度走らせる。
    fn analyzed(p: &Project, lines: &[(i64, i64)]) -> Outcome {
        let first = p.run_whole(&ANALYZE);
        *p.covered.borrow_mut() = replied(&first.queried[0][0], lines);
        p.run_whole(&ANALYZE)
    }

    t.case(
        "置き場が同じで、テストの行が実行済みなら、成功。ファイルは、書かない",
        || {
            let p = tested();
            p.emit_whole();
            fs::remove_file(p.root.join("gen/a/.hozoc-outputs.json")).unwrap();
            let got = analyzed(&p, &[(5, 9)]);
            got.assert_passed(&format!("{COUNT}ran: go: T\n"));
            assert!(!p.root.join("gen/a/.hozoc-outputs.json").exists());
        },
    );
    t.case("プラグインに渡すもの", || {
        let p = tested();
        p.emit_whole();
        let got = p.run_whole(&ANALYZE);
        assert_eq!(got.queried.len(), 1, "{got:?}");
        let [query] = &got.queried[0][..] else {
            panic!("{got:?}")
        };
        assert_eq!(query.plugin, got.asked[0].0[0]);
        let request = &query.request;
        assert_eq!(request.protocol, ir_version());
        let cover = p.root.join("cover.out").to_string_lossy().into_owned();
        assert_eq!(
            (
                request.coverage.path.as_str(),
                request.coverage.content.as_str()
            ),
            (cover.as_str(), "mode: set\n")
        );
        assert_eq!(request.files, [TEST]);
        let dirs: Vec<&str> = request.outputs.iter().map(|o| o.dir.as_str()).collect();
        assert_eq!(dirs, ["gen/a"]);
    });
    t.case(
        "カバレッジのファイルは、絶対パスでも渡せる",
        || {
            let p = tested();
            p.emit_whole();
            p.file("../far/cover.out", "far\n");
            let far = p.outside("far/cover.out");
            let got = p.run_whole(&["coverage-analyze", "--coverage", &far]);
            let coverage = &got.queried[0][0].request.coverage;
            assert_eq!(
                (coverage.path.as_str(), coverage.content.as_str()),
                (far.as_str(), "far\n")
            );
        },
    );
    t.case("置き場にないファイルと、中身の違うファイルは、TESTS_REQ2", || {
            let p = tested();
            let got = analyzed(&p, &[(3, 3)]);
            let hint = "（hozoc build をやり直して、テストを走らせ直す）";
            got.assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: {TEST} が、置き場にない{hint}\n{MAP}: error[TESTS_REQ2]: {MAP} が、置き場にない{hint}\n2 errors, 0 warnings\n"
            ));
            assert!(!p.root.join("gen").exists());
            p.emit_whole();
            p.file(TEST, "package b\n");
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: 置き場の {TEST} が、今の仕様から集めたものと違う{hint}\n1 error, 0 warnings\n"
            ));
            let order = p.asked.borrow().answers[0].order.clone();
            p.asked.borrow_mut().answers =
                vec![answered(&order, &[&[(TEST, "\u{fffd}"), (MAP, TESTS)]])];
            fs::write(p.root.join(TEST), [0xff]).unwrap();
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: 置き場の {TEST} が、今の仕様から集めたものと違う{hint}\n1 error, 0 warnings\n"
            ));
            fs::remove_file(p.root.join(TEST)).unwrap();
            p.dir(TEST);
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: {TEST} が、置き場にない{hint}\n1 error, 0 warnings\n"
            ));
        });
    t.case("カバレッジのファイルを読めなければ、TESTS_REQ3 で、プラグインに頼まない", || {
            let p = tested();
            p.emit_whole();
            fs::remove_file(p.root.join("cover.out")).unwrap();
            let got = p.run_whole(&ANALYZE);
            got.assert_failed(5, "cover.out: error[TESTS_REQ3]: カバレッジのファイル cover.out を読めない: no such file or directory\n1 error, 0 warnings\n");
            assert_eq!(got.queried, [vec![]]);
            fs::write(p.root.join("cover.out"), [0xff]).unwrap();
            p.run_whole(&ANALYZE).assert_failed(5, "cover.out: error[TESTS_REQ3]: カバレッジのファイル cover.out が、UTF-8 の文字列でない\n1 error, 0 warnings\n");
        });
    t.case("テストの行が実行済みでなければ、TESTS_REQ1", || {
            let p = tested();
            p.emit_whole();
            analyzed(&p, &[(1, 2), (6, 6)]).assert_failed(4, &format!(
                "{TEST}:3:1: error[TESTS_REQ1]: 求めるテスト go: T が、走っていない（カバレッジが、{TEST} の 3〜5 行目を、実行済みと言っていない）\n1 error, 0 warnings\n"
            ));
        });
    t.case(
        "プラグインの断った診断も、並べて出す",
        || {
            let p = tested();
            p.emit_whole();
            let first = p.run_whole(&ANALYZE);
            *p.covered.borrow_mut() = Covered {
                diagnostics: vec![
                    error("ZZZ", "後", Some("a.hozo"), at(1, 1)),
                    warning("AAA", "前", None, None),
                ],
                ..replied(&first.queried[0][0], &[(3, 3)])
            };
            p.run_whole(&ANALYZE).assert_failed(
                1,
                "hozoc: warning[AAA]: 前\na.hozo:1:1: error[ZZZ]: 後\n1 error, 1 warning\n",
            );
        },
    );
    t.case(
        "build と同じ診断に error があれば、プラグインに頼まず、求めるテストは、ない",
        || {
            let p = tested();
            let found = error("RES_REQ1", "ない", Some("a.hozo"), at(1, 1));
            let got = p.run_linted(&ANALYZE, vec![found], vec![]);
            got.assert_failed(
                1,
                "a.hozo:1:1: error[RES_REQ1]: ない\n1 error, 0 warnings\n",
            );
            assert_eq!((got.asked.len(), &got.queried), (0, &vec![vec![]]));
        },
    );
    t.case(
        "プラグインの例外は、そのまま投げる",
        || {
            let p = tested();
            p.emit_whole();
            *p.uncovered.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            p.run_whole(&ANALYZE)
                .assert_failed(70, "hozoc: hozo.plugin_host.Crashed: golang: 止まった\n");
        },
    );
}

pub(super) fn cli_req23(t: &mut Suite) {
    const ANALYZE: [&str; 3] = ["coverage-analyze", "--coverage", "cover.out"];
    let found = |codes: &[&str]| -> Vec<Diagnostic> {
        let each = codes.iter();
        each.map(|code| error(code, "m", Some("a.hozo"), None))
            .collect()
    };
    let ended = |codes: &[&str]| {
        let p = Project::new();
        p.file("hozo.toml", "[hozo]\n");
        p.run_linted(&ANALYZE, found(codes), vec![])
    };
    let shown = |codes: &[&str]| -> String {
        let lines = codes
            .iter()
            .map(|code| format!("a.hozo: error[{code}]: m\n"));
        format!(
            "{}{}\n",
            lines.collect::<String>(),
            match codes.len() {
                1 => "1 error, 0 warnings".to_string(),
                n => format!("{n} errors, 0 warnings"),
            }
        )
    };
    t.case("ケースごとの終了コードと、出す先", || {
        for (codes, code) in [
            (&["CFG_REQ4", "RES_REQ1", "TESTS_REQ2"][..], 2),
            (&["RES_REQ1", "TESTS_REQ2"], 1),
            (&["TESTS_REQ1", "TESTS_REQ2"], 5),
            (&["TESTS_REQ1", "TESTS_REQ3"], 5),
            (&["TESTS_REQ1"], 4),
        ] {
            ended(codes).assert_failed(code, &shown(codes));
        }
    });
    t.case(
        "error がなければ、成功: warning と、件数の行",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\n");
            let warned = warning("TESTS_REQ1", "m", Some("a.hozo"), None);
            p.run_linted(&ANALYZE, vec![warned], vec![])
                .assert_passed("a.hozo: warning[TESTS_REQ1]: m\n0 errors, 1 warning\n");
        },
    );
    t.case(
        "フラグ --coverage がなければ、使い方の誤り",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\n");
            let got = p.run_linted(&["coverage-analyze"], vec![], vec![]);
            assert_eq!((got.code, got.stdout.as_str()), (64, ""));
        },
    );
}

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

pub(super) fn cli_req25(t: &mut Suite) {
    let saved = || notice("textDocument/didSave", r#"{"textDocument":{"uri":"x"}}"#);
    let watched = || notice("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
    t.case(
        "hozo.toml がなければ、仕様のファイルごとに LSP_REQ1 を足す",
        || {
            let p = Project::new();
            p.file("a.hozo", BROKEN_SPEC)
                .file("b.hozo", "namespace b {}\n");
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!(
                published(&got[1..]),
                vec![
                    publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 48), ("LSP_REQ1", 0, 0)]),
                    publish(&p.uri("b.hozo"), &[("LSP_REQ1", 0, 0)]),
                ]
            );
        },
    );
    t.case(
        "Initialized で、診断を送る。位置は、選んだ数え方",
        || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 48)])]
            );
            let message: serde_json::Value = serde_json::from_str(&got[1]).unwrap();
            let diagnostic = &message["params"]["diagnostics"][0];
            assert_eq!(diagnostic["severity"], 1);
            assert_eq!(diagnostic["source"], "hozoc");
            assert_eq!(diagnostic["range"]["end"]["character"], 52);
        },
    );
    t.case(
        "診断がなければ、何も送らない。同じ診断は、送り直さない",
        || {
            let p = Project::configured();
            p.file("a.hozo", SOUND_SPEC);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string(), saved(), watched()]);
            assert_eq!(got.len(), 1);
            p.file("a.hozo", BROKEN_SPEC);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string(), saved(), watched()]);
            assert_eq!(got.len(), 2);
        },
    );
    t.case(
        "開いている文書の中身は、ディスクの中身より、優先する。閉じたら、ディスクの中身に戻る",
        || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC);
            let uri = p.uri("a.hozo");
            let got = p.serve(&[
                p.initialize(),
                did_open(&uri, SOUND_SPEC),
                did_change(&uri, &format!("\n{BROKEN_SPEC}")),
                did_close(&uri),
            ]);
            let want = [
                publish(&uri, &[]),
                publish(&uri, &[("RES_REQ1", 1, 48)]),
                publish(&uri, &[("RES_REQ1", 0, 48)]),
            ];
            // 開く前に、送っていないので、誤りのない中身で開いても、空の通知は、送らない。
            assert_eq!(published(&got[1..]), want[1..]);
            let got = p.serve(&[
                p.initialize(),
                INITIALIZED.to_string(),
                did_open(&uri, SOUND_SPEC),
            ]);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&uri, &[("RES_REQ1", 0, 48)]), want[0].clone()]
            );
        },
    );
    t.case(
        "ディスクにないファイルは、開いていても、足さない",
        || {
            let p = Project::configured();
            p.file("a.hozo", SOUND_SPEC);
            let got = p.serve(&[p.initialize(), did_open(&p.uri("b.hozo"), BROKEN_SPEC)]);
            assert_eq!(got.len(), 1);
        },
    );
    t.case(
        "ルートの外の、別のプロジェクトのファイルも、開いている中身で読む",
        || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nprojects = [\"../lib\"]\n");
            p.file(
                "a.hozo",
                "namespace a { /** m */ model M { /** i */ id: lib.T; } }\n",
            );
            p.file("../lib/hozo.toml", "");
            p.file(
                "../lib/t.hozo",
                "namespace lib { /** t */ export model T { /** i */ id: string; } }\n",
            );
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!(got.len(), 1, "{got:?}");
            let outside = file_uri(&p.outside("lib/t.hozo"));
            let got = p.serve(&[p.initialize(), did_open(&outside, "namespace lib { }\n")]);
            let sent = published(&got[1..]);
            assert_eq!(sent.len(), 1, "{got:?}");
            assert_eq!(sent[0].0, p.uri("a.hozo"));
        },
    );
    t.case(
        "設定の診断も、送る。位置のない診断は、0 行 0 文字",
        || {
            let p = Project::configured();
            p.file("hozo.toml", BROKEN_TOML);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            let sent = published(&got[1..]);
            assert_eq!(sent.len(), 1, "{got:?}");
            assert_eq!(sent[0].0, p.uri("hozo.toml"));
            assert_eq!((sent[0].1[0].1, sent[0].1[0].2), (0, 0));
        },
    );
    t.case(
        "開いている hozo.toml の中身も、優先する",
        || {
            let p = Project::configured();
            p.file("hozo.toml", "");
            let got = p.serve(&[p.initialize(), did_open(&p.uri("hozo.toml"), BROKEN_TOML)]);
            assert_eq!(published(&got[1..]).len(), 1, "{got:?}");
        },
    );
    t.case(
        "配線 inspected が、誤りで終われば、出し直さず、続ける",
        || {
            let p = Project::configured();
            fs::write(p.root.join("a.hozo"), [0xff, 0xfe]).unwrap();
            let got = p.serve(&[
                p.initialize(),
                INITIALIZED.to_string(),
                r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
            ]);
            assert_eq!(got.len(), 2, "{got:?}");
            assert_eq!(got[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
        },
    );
}

pub(super) fn cli_req26(t: &mut Suite) {
    const DISK: &str = "namespace a {\n  /** m */\n  export model M { x: string; }\n}\n";
    const EDITED: &str = "namespace a {\n  /** m */\n  export model M { y: string; }\n}\n";
    let saved = || notice("textDocument/didSave", r#"{"textDocument":{"uri":"x"}}"#);
    let watched = || notice("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
    // プラグインが、a.hozo に、warning PLG を返す。
    let complaining = || {
        let p = emitting(&[("a", "gen/a")]);
        let found = diagnostic(Severity::Warning, "PLG", "p", Some("a.hozo"), None);
        p.asked.borrow_mut().diagnostics = vec![found];
        p
    };
    t.case(
        "Saved は、プラグインに頼む。同じ中身でも、頼む",
        || {
            let p = complaining();
            let (got, asked) = p.serve_asking(&[p.initialize(), saved(), saved()]);
            assert_eq!(asked, 2);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
            );
        },
    );
    t.case("Initialized は、頼まない", || {
        let p = complaining();
        let (got, asked) = p.serve_asking(&[p.initialize(), INITIALIZED.to_string()]);
        assert_eq!((got.len(), asked), (1, 0));
    });
    t.case(
        "Opened と Watched は、覚えている診断の中身が、今の中身と同じなら、頼まない",
        || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let (got, asked) = p.serve_asking(&[
                p.initialize(),
                did_open(&uri, DISK),
                watched(),
                did_open(&uri, DISK),
                INITIALIZED.to_string(),
            ]);
            assert_eq!(asked, 1);
            assert_eq!(published(&got[1..]), vec![publish(&uri, &[("PLG", 0, 0)])]);
            let (_, asked) = p.serve_asking(&[p.initialize(), watched(), did_open(&uri, EDITED)]);
            assert_eq!(asked, 2);
        },
    );
    t.case(
        "中身は、hozo.toml と、語彙のファイルも",
        || {
            let p = complaining();
            let config = fs::read_to_string(p.root.join("hozo.toml")).unwrap();
            let (_, asked) = p.serve_asking(&[p.initialize(), watched(), watched()]);
            assert_eq!(asked, 1);
            let (_, asked) = p.serve_asking(&[
                p.initialize(),
                watched(),
                did_open(&p.uri("hozo.toml"), &format!("{config}\n")),
            ]);
            assert_eq!(asked, 2);
            let (_, asked) = p.serve_asking(&[
                p.initialize(),
                watched(),
                did_open(&p.uri("plugins/golang/spec/v.hozo"), "namespace go { }\n"),
            ]);
            assert_eq!(asked, 2);
        },
    );
    t.case("Changed と Closed は、頼まない。中身が変われば、配線 inspected の診断に戻り、中身が戻れば、覚えている診断", || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let plg = vec![publish(&uri, &[("PLG", 0, 0)])];
            let none = vec![publish(&uri, &[])];
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&did_open(&uri, EDITED));
            gate.wait(1);
            gate.pass();
            assert_eq!(published(&[live.next()]), plg);
            live.send(&did_close(&uri));
            assert_eq!(published(&[live.next()]), none);
            live.send(&did_open(&uri, DISK));
            gate.wait(2);
            gate.pass();
            assert_eq!(published(&[live.next()]), plg);
            // 覚えるのは、最後の一つ: 最初の中身（EDITED）の診断は、覚えていない。
            live.send(&did_change(&uri, EDITED));
            assert_eq!(published(&[live.next()]), none);
            live.send(&did_change(&uri, DISK));
            assert_eq!(published(&[live.next()]), plg);
            assert_eq!((live.end(), gate.entered()), (0, 2));
            assert_eq!(live.written, b"");
        });
    t.case(
        "頼んでいる間も、次のメッセージに答える。答えが来たら、出す",
        || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!(
                published(&[live.next()]),
                vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
            );
            assert_eq!(live.end(), 0);
        },
    );
    t.case(
        "頼んでいる間に、中身が変われば、答えを捨てる",
        || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            live.send(&did_change(&p.uri("a.hozo"), EDITED));
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!((live.end(), gate.entered()), (0, 1));
            assert_eq!(live.written, b"");
        },
    );
    t.case(
        "頼んでいる間の Saved は、答えが来た後で、もう一度だけ頼む",
        || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            live.send(&saved());
            live.send(&saved());
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!(
                published(&[live.next()]),
                vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
            );
            gate.wait(2);
            gate.pass();
            assert_eq!((live.end(), gate.entered()), (0, 2));
            assert_eq!(live.written, b"");
        },
    );
    t.case(
        "頼んでいる中身が、今の中身と同じなら、Opened と Watched は、頼まない",
        || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&watched());
            gate.wait(1);
            live.send(&watched());
            live.send(&did_open(&uri, DISK));
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!(
                published(&[live.next()]),
                vec![publish(&uri, &[("PLG", 0, 0)])]
            );
            assert_eq!((live.end(), gate.entered()), (0, 1));
        },
    );
    t.case("Exit は、頼んでいる答えを、待たない", || {
        let p = complaining();
        let gate = Gate::shut();
        let mut live = p.live(gate.clone());
        live.send(&p.initialize());
        live.next();
        live.send(&saved());
        gate.wait(1);
        live.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
        assert_eq!(live.ended(), 0);
    });
    t.case("配線 diagnosed が、誤りで終われば、配線 inspected の診断と、LSP_REQ2。覚えて、続ける", || {
            let p = complaining();
            // 名前の書き方に合わない model: 配線 inspected の診断（warning）が、一つ。
            p.file("a.hozo", "namespace a {\n  /** m */\n  export model bad_name { x: string; }\n}\n");
            *p.crashed.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            assert_eq!(published(&[live.next()])[0].0, p.uri("a.hozo"));
            gate.wait(1);
            gate.pass();
            let body = live.next();
            assert_eq!(
                published(std::slice::from_ref(&body)),
                vec![publish(&p.uri("hozo.toml"), &[("LSP_REQ2", 0, 0)])]
            );
            let message: serde_json::Value = serde_json::from_str(&body).unwrap();
            let last = &message["params"]["diagnostics"][0];
            assert_eq!(last["severity"], 2);
            assert_eq!(
                last["message"],
                "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: hozo.plugin_host.Crashed: golang: 止まった"
            );
            live.send(&watched());
            assert_eq!(live.settled(2), Vec::<String>::new());
            assert_eq!((live.end(), gate.entered()), (0, 1));
        });
}
