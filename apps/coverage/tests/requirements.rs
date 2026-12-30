//! 要求（`hozo.coverage.Requirement`）ごとのテスト。

mod common;

use common::{answer, config, emitted, entry, map, placed, reader, source, test, view, SHOWN};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_coverage::generated::rust_design::{run_requirements, Requirements};
use hozo_coverage::generated::{Placed, Source, Wanted};
use hozo_coverage::ops;
use hozo_runtime::testing::Suite;

struct Cases;

type Seen<'a> = (&'a str, Option<&'a str>, Option<[i64; 4]>, &'a str);

/// 診断の、コードと、ファイルと、始まりと終わりの行と列と、メッセージ。
fn seen(found: &[Diagnostic]) -> Vec<Seen<'_>> {
    assert!(found.iter().all(|each| each.severity == Severity::Error));
    let each = found.iter();
    each.map(|each| {
        let range = each.range.as_ref();
        let at = range.map(|it| [it.start.line, it.start.col, it.end.line, it.end.col]);
        (
            each.code.as_str(),
            each.file.as_deref(),
            at,
            each.message.as_str(),
        )
    })
    .collect()
}

fn labels(wanted: &[Wanted]) -> Vec<String> {
    let each = wanted.iter();
    each.map(|test| {
        format!(
            "{}: {} @{} {}-{} [{}] {}",
            test.transpiler,
            test.name,
            test.file,
            test.lines.start,
            test.lines.end,
            test.map,
            test.config.index
        )
    })
    .collect()
}

impl Requirements for Cases {
    fn coverage_req1(&self, t: &mut Suite) {
        t.case(
            "並びは、views の順、transpilers の順、files の順、tests の順",
            || {
                let views = vec![
                    view(config(2, "go", "gen/b", &["go-http-server", "go"])),
                    view(config(1, "go", "gen/a", &["go"])),
                ];
                let files = vec![
                    emitted(
                        "gen/a/hozo-tests.go.json",
                        &map(&[entry("a1", "gen/a/x.go", 1, 2)]),
                        "gen/a",
                    ),
                    emitted(
                        "gen/b/hozo-tests.go-http-server.json",
                        &map(&[entry("h1", "gen/b/h.go", 3, 4)]),
                        "gen/b",
                    ),
                    emitted(
                        "gen/b/hozo-tests.go.json",
                        &map(&[
                            entry("b2", "gen/b/x.go", 7, 9),
                            entry("b1", "gen/b/x.go", 1, 2),
                        ]),
                        "gen/b",
                    ),
                    emitted(
                        "gen/b/in/hozo-tests.go.json",
                        &map(&[entry("b3", "gen/b/in/y.go", 5, 5)]),
                        "gen/b",
                    ),
                ];
                let got = ops().wanted(&views, &files).unwrap();
                assert_eq!(
                    labels(&got),
                    [
                        "go-http-server: h1 @gen/b/h.go 3-4 [gen/b/hozo-tests.go-http-server.json] 2",
                        "go: b2 @gen/b/x.go 7-9 [gen/b/hozo-tests.go.json] 2",
                        "go: b1 @gen/b/x.go 1-2 [gen/b/hozo-tests.go.json] 2",
                        "go: b3 @gen/b/in/y.go 5-5 [gen/b/in/hozo-tests.go.json] 2",
                        "go: a1 @gen/a/x.go 1-2 [gen/a/hozo-tests.go.json] 1",
                    ]
                );
                assert_eq!(got[0].config, views[0].config);
            },
        );
        t.case("対応表は、置き場が出力の dir で、最後の要素が hozo-tests.<トランスパイラ>.json のファイルだけ", || {
            let views = vec![view(config(1, "go", "gen/a", &["go"]))];
            let content = map(&[entry("t", "gen/a/x.go", 1, 1)]);
            let named = |path: &str, dir: &str| {
                let got = ops().wanted(&views, &vec![emitted(path, &content, dir)]).unwrap();
                got.len()
            };
            assert_eq!(named("gen/a/hozo-tests.go.json", "gen/a"), 1);
            assert_eq!(named("gen/a/hozo-tests.go.json", "gen/b"), 0);
            assert_eq!(named("gen/a/hozo-tests.ts.json", "gen/a"), 0);
            assert_eq!(named("gen/a/hozo-tests.go.json.txt", "gen/a"), 0);
            assert_eq!(named("gen/a/x-hozo-tests.go.json", "gen/a"), 0);
            assert_eq!(named("gen/a/hozo-tests.go.json/x.go", "gen/a"), 0);
        });
        t.case("file は、畳む", || {
            let views = vec![view(config(1, "go", "gen/a", &["go"]))];
            let folded = |file: &str| {
                let content = map(&[entry("t", file, 1, 1)]);
                let files = vec![emitted("gen/a/hozo-tests.go.json", &content, "gen/a")];
                ops().wanted(&views, &files).unwrap()[0].file.clone()
            };
            assert_eq!(folded("gen/a/./in//../x.go"), "gen/a/x.go");
            assert_eq!(folded("gen\\\\a\\\\x.go"), "gen/a/x.go");
            assert_eq!(folded("../x.go"), "../x.go");
        });
        t.case(
            "tests が配列でない対応表と、name、file、lines の型の違う要素は、飛ばす",
            || {
                let views = vec![view(config(1, "go", "gen/a", &["go"]))];
                let count = |content: &str| {
                    let files = vec![emitted("gen/a/hozo-tests.go.json", content, "gen/a")];
                    ops().wanted(&views, &files).unwrap().len()
                };
                let good = entry("t", "gen/a/x.go", 1, 1);
                assert_eq!(count("not json"), 0);
                assert_eq!(count("[]"), 0);
                assert_eq!(count(r#"{"tests":1}"#), 0);
                assert_eq!(count(&map(&["1".to_string(), good.clone()])), 1);
                assert_eq!(
                    count(&map(&[
                        r#"{"name":"t","file":"x","lines":{"start":"1","end":1}}"#.to_string(),
                        good.clone()
                    ])),
                    1
                );
                assert_eq!(
                    count(&map(&[
                        r#"{"name":1,"file":"x","lines":{"start":1,"end":1}}"#.to_string(),
                        good.clone()
                    ])),
                    1
                );
                assert_eq!(
                    count(&map(&[
                        r#"{"name":"t","lines":{"start":1,"end":1}}"#.to_string(),
                        good
                    ])),
                    1
                );
            },
        );
    }

    fn coverage_req2(&self, t: &mut Suite) {
        let server = config(1, "go", "gen/a", &["go", "go-http-server"]);
        let wanted = vec![
            test("go-http-server", "h", "gen/a/x.go", (1, 2), &server),
            test("go", "b", "gen/a/x.go", (4, 5), &server),
            test("go", "a", "gen/a/B.go", (1, 2), &server),
        ];
        let files = vec![
            emitted("gen/a/B.go", "B", "gen/a"),
            emitted("gen/a/hozo-tests.go-http-server.json", "H", "gen/a"),
            emitted("gen/a/hozo-tests.go.json", "G", "gen/a"),
            emitted("gen/a/other.go", "O", "gen/a"),
            emitted("gen/a/x.go", "X", "gen/a"),
        ];
        t.case(
            "watched は、対応表と、テストのファイル。同じパスは、一つで、バイトの並びの小さい順",
            || {
                assert_eq!(
                    ops().watched(&wanted).unwrap(),
                    [
                        "gen/a/B.go",
                        "gen/a/hozo-tests.go-http-server.json",
                        "gen/a/hozo-tests.go.json",
                        "gen/a/x.go"
                    ]
                );
            },
        );
        t.case(
            "置き場のものと同じなら、診断は、ない。watched でないファイルは、比べない",
            || {
                let placed = vec![
                    placed("gen/a/x.go", Some("X")),
                    placed("gen/a/hozo-tests.go.json", Some("G")),
                    placed("gen/a/hozo-tests.go-http-server.json", Some("H")),
                    placed("gen/a/B.go", Some("B")),
                ];
                assert_eq!(ops().stale(&wanted, &files, &placed).unwrap(), vec![]);
            },
        );
        t.case(
            "ないファイルと、違うファイルは、files の順に、ファイルごとに TESTS_REQ2",
            || {
                let placed = vec![
                    placed("gen/a/x.go", None),
                    Placed {
                        found: false,
                        ..placed("gen/a/hozo-tests.go-http-server.json", Some("H"))
                    },
                    placed("gen/a/B.go", Some("b")),
                ];
                let got = ops().stale(&wanted, &files, &placed).unwrap();
                const AGAIN: &str = "（hozoc build をやり直して、テストを走らせ直す）";
                assert_eq!(
                    seen(&got),
                    [
                        (
                            "TESTS_REQ2",
                            Some("gen/a/B.go"),
                            None,
                            format!("置き場の gen/a/B.go が、今の仕様から集めたものと違う{AGAIN}")
                                .as_str()
                        ),
                        (
                            "TESTS_REQ2",
                            Some("gen/a/hozo-tests.go-http-server.json"),
                            None,
                            format!("gen/a/hozo-tests.go-http-server.json が、置き場にない{AGAIN}")
                                .as_str()
                        ),
                        (
                            "TESTS_REQ2",
                            Some("gen/a/hozo-tests.go.json"),
                            None,
                            format!("gen/a/hozo-tests.go.json が、置き場にない{AGAIN}").as_str()
                        ),
                        (
                            "TESTS_REQ2",
                            Some("gen/a/x.go"),
                            None,
                            format!("置き場の gen/a/x.go が、今の仕様から集めたものと違う{AGAIN}")
                                .as_str()
                        ),
                    ]
                );
            },
        );
    }

    fn coverage_req3(&self, t: &mut Suite) {
        let a = config(4, "go", "gen/a", &["go", "go-http-server"]);
        let b = config(1, "rust", "gen/b", &["rust"]);
        let c = config(3, "go", "gen/c", &["go"]);
        let d = config(3, "go", "gen/c/sub", &["go"]);
        let wanted = vec![
            test("go-http-server", "h", "gen/a/x.go", (1, 2), &a),
            test("go", "g", "gen/a/B.go", (1, 2), &a),
            test("go", "g2", "gen/a/x.go", (4, 5), &a),
            test("rust", "r", "gen/b/r.rs", (1, 2), &b),
            test("go", "c", "gen/c/c.go", (1, 2), &c),
            test("go", "c2", "gen/a/c.go", (1, 2), &c),
            test("go", "d", "gen/c/sub/d.go", (1, 2), &d),
        ];
        t.case(
            "プラグインは、ベースを提供するもの。並びは、単位の順に、最初に現れた順",
            || {
                let readers = vec![
                    reader("golang", &["go"], true),
                    reader("http", &["go-http-server"], true),
                    reader("rs", &["rust", "rust-cli"], true),
                ];
                let got = ops()
                    .requests(&"9.9".to_string(), &wanted, &readers, &source())
                    .unwrap();
                assert_eq!(got.diagnostics, vec![]);
                let plugins: Vec<&str> = got
                    .requests
                    .iter()
                    .map(|each| each.plugin.as_str())
                    .collect();
                assert_eq!(plugins, ["rs", "golang"]);
                let go = &got.requests[1].request;
                assert_eq!(go.protocol, "9.9");
                assert_eq!(
                    (go.coverage.path.as_str(), go.coverage.content.as_str()),
                    ("/abs/out/cover.out", "mode: set\n")
                );
                assert_eq!(
                    go.files,
                    [
                        "gen/a/B.go",
                        "gen/a/c.go",
                        "gen/a/x.go",
                        "gen/c/c.go",
                        "gen/c/sub/d.go"
                    ]
                );
                assert_eq!(go.outputs, vec![c.clone(), d.clone(), a.clone()]);
                assert_eq!(got.requests[0].request.files, ["gen/b/r.rs"]);
                assert_eq!(got.requests[0].request.outputs, vec![b.clone()]);
            },
        );
        t.case("[coverage] enabled でないプラグインには、リクエストを作らず、プラグインごとに TESTS_REQ3", || {
            let readers = vec![reader("golang", &["go"], false), reader("rs", &["rust"], true)];
            let got = ops().requests(&"9.9".to_string(), &wanted, &readers, &source()).unwrap();
            let plugins: Vec<&str> = got.requests.iter().map(|each| each.plugin.as_str()).collect();
            assert_eq!(plugins, ["rs"]);
            assert_eq!(
                seen(&got.diagnostics),
                [("TESTS_REQ3", Some(SHOWN), None, "基底のプラグイン golang は、カバレッジを読めない（マニフェストの [coverage] enabled が true でない）")]
            );
        });
        t.case(
            "カバレッジのファイルの中身がなければ、リクエストを作らず、TESTS_REQ3 一つだけ",
            || {
                let readers = vec![
                    reader("golang", &["go"], false),
                    reader("rs", &["rust"], true),
                ];
                let asked = |failure: Option<&str>, wanted: &Vec<Wanted>| {
                    let unread = Source {
                        content: None,
                        failure: failure.map(ToString::to_string),
                        ..source()
                    };
                    ops()
                        .requests(&"9.9".to_string(), wanted, &readers, &unread)
                        .unwrap()
                };
                let got = asked(Some("no such file or directory"), &wanted);
                assert_eq!(got.requests, vec![]);
                assert_eq!(
                    seen(&got.diagnostics),
                    [(
                        "TESTS_REQ3",
                        Some(SHOWN),
                        None,
                        "カバレッジのファイル out/cover.out を読めない: no such file or directory"
                    )]
                );
                let got = asked(None, &wanted);
                assert_eq!(got.requests, vec![]);
                assert_eq!(
                    seen(&got.diagnostics),
                    [(
                        "TESTS_REQ3",
                        Some(SHOWN),
                        None,
                        "カバレッジのファイル out/cover.out が、UTF-8 の文字列でない"
                    )]
                );
                let got = asked(None, &vec![]);
                assert_eq!((got.requests, got.diagnostics), (vec![], vec![]));
            },
        );
        t.case(
            "ベースを提供するプラグインが readers にないテストは、見ない",
            || {
                let readers = vec![reader("rs", &["rust"], true)];
                let got = ops()
                    .requests(&"9.9".to_string(), &wanted, &readers, &source())
                    .unwrap();
                assert_eq!(got.requests.len(), 1);
                assert_eq!(got.diagnostics, vec![]);
            },
        );
    }

    fn coverage_req4(&self, t: &mut Suite) {
        let a = config(1, "go", "gen/a", &["go", "go-http-server"]);
        let b = config(2, "rust", "gen/b", &["rust"]);
        let readers = vec![
            reader("golang", &["go"], true),
            reader("rs", &["rust"], true),
        ];
        let wanted = vec![
            test("go-http-server", "h", "gen/a/x.go", (10, 12), &a),
            test("go", "g", "gen/a/y.go", (3, 5), &a),
            test("rust", "r", "gen/b/r.rs", (1, 2), &b),
        ];
        let shown = SHOWN.to_string();
        t.case(
            "行が、一行でも重なれば、走った。ran は、求めるテストの順",
            || {
                let answers = vec![
                    answer("rs", true, &[("gen/b/r.rs", &[(2, 9)])]),
                    answer(
                        "golang",
                        true,
                        &[
                            ("gen/a/y.go", &[(1, 2), (5, 5)]),
                            ("gen/a/x.go", &[(1, 10)]),
                        ],
                    ),
                ];
                let got = ops().matched(&wanted, &readers, &answers, &shown).unwrap();
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.ran, ["go-http-server: h", "go: g", "rust: r"]);
            },
        );
        t.case("重ならないテストと、ファイルのないテストは、TESTS_REQ1。ほかのプラグインの応答のファイルは、見ない", || {
            let answers = vec![
                answer("rs", true, &[("gen/a/y.go", &[(3, 5)])]),
                answer("golang", true, &[("gen/a/x.go", &[(1, 9), (13, 20)]), ("gen/b/r.rs", &[(1, 2)])]),
            ];
            let got = ops().matched(&wanted, &readers, &answers, &shown).unwrap();
            assert_eq!(got.ran, Vec::<String>::new());
            assert_eq!(
                seen(&got.diagnostics),
                [
                    ("TESTS_REQ1", Some("gen/a/x.go"), Some([10, 1, 10, 1]), "求めるテスト go-http-server: h が、走っていない（カバレッジが、gen/a/x.go の 10〜12 行目を、実行済みと言っていない）"),
                    ("TESTS_REQ1", Some("gen/a/y.go"), Some([3, 1, 3, 1]), "求めるテスト go: g が、走ったと確かめられない（カバレッジが、ファイル gen/a/y.go を測っていない）"),
                    ("TESTS_REQ1", Some("gen/b/r.rs"), Some([1, 1, 1, 1]), "求めるテスト rust: r が、走ったと確かめられない（カバレッジが、ファイル gen/b/r.rs を測っていない）"),
                ]
            );
        });
        t.case(
            "走ったテストと、走っていないテストが、混ざる",
            || {
                let answers = vec![
                    answer(
                        "golang",
                        true,
                        &[("gen/a/x.go", &[(12, 12)]), ("gen/a/y.go", &[(6, 6)])],
                    ),
                    answer("rs", true, &[("gen/b/r.rs", &[(1, 1)])]),
                ];
                let got = ops().matched(&wanted, &readers, &answers, &shown).unwrap();
                assert_eq!(got.ran, ["go-http-server: h", "rust: r"]);
                assert_eq!(got.diagnostics.len(), 1);
            },
        );
        t.case("recognized が偽の応答があれば、応答ごとに TESTS_REQ3 で、ran も、TESTS_REQ1 も、ない", || {
            let answers = vec![
                answer("golang", false, &[]),
                answer("rs", true, &[]),
            ];
            let got = ops().matched(&wanted, &readers, &answers, &shown).unwrap();
            assert_eq!(got.ran, Vec::<String>::new());
            assert_eq!(
                seen(&got.diagnostics),
                [("TESTS_REQ3", Some(SHOWN), None, "基底のプラグイン golang は、カバレッジのファイル out/cover.out を、読める形と認めなかった")]
            );
        });
        t.case(
            "応答のないプラグインのテストがあれば、ran も、診断も、空",
            || {
                let answers = vec![answer("rs", true, &[("gen/b/r.rs", &[(1, 1)])])];
                let got = ops().matched(&wanted, &readers, &answers, &shown).unwrap();
                assert_eq!((got.ran, got.diagnostics), (vec![], vec![]));
            },
        );
    }
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
