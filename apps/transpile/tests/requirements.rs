//! 要求（`hozo.transpile.Requirement`）ごとのテスト。

mod common;

use common::{answer, carrier, spec, view};
use hozo_common::generated::Severity;
use hozo_ir::generated::OutputView;
use hozo_ir::plugin::Diagnostic;
use hozo_runtime::testing::Suite;
use hozo_transpile::generated::rust_design::{run_requirements, Requirements};
use hozo_transpile::generated::{Answer, Collected, MalformedOutput};
use hozo_transpile::ops;

struct Cases;

/// 出力一つ（`gen/server`）に、プラグイン `p` のトランスパイラ `go` が、`files` を返した。
fn one(files: &[(&str, &str)]) -> (Vec<OutputView>, Vec<Answer>) {
    let views = vec![view(1, "server", "gen/server", &["go"])];
    let requests = ops()
        .requests(&spec(), &views, &vec![carrier("p", &["go"])])
        .unwrap();
    let answers = vec![answer(&requests[0], &[&[files]])];
    (views, answers)
}

fn collected(views: &Vec<OutputView>, answers: &Vec<Answer>) -> Collected {
    ops()
        .collected(views, answers)
        .unwrap_or_else(|err| panic!("want no error, got {err}"))
}

fn malformed(views: &Vec<OutputView>, answers: &Vec<Answer>) -> MalformedOutput {
    let err = ops()
        .collected(views, answers)
        .expect_err("want MalformedOutput");
    let thrown = err.downcast_ref::<MalformedOutput>();
    thrown
        .unwrap_or_else(|| panic!("want MalformedOutput, got {err}"))
        .clone()
}

fn paths(collected: &Collected) -> Vec<(&str, &str, &str)> {
    let files = collected.files.iter();
    files
        .map(|file| (file.path.as_str(), file.content.as_str(), file.dir.as_str()))
        .collect()
}

impl Requirements for Cases {
    fn transpile_req1(&self, t: &mut Suite) {
        t.case(
            "プラグインごとに、そのトランスパイラのある出力を、views の順に",
            || {
                let views = vec![
                    view(1, "server", "gen/server", &["go", "go-http-server", "ts"]),
                    view(2, "client", "gen/client", &["ts"]),
                    view(3, "batch", "gen/batch", &["go-http-server", "go"]),
                ];
                let carriers = vec![
                    carrier("typescript", &["ts"]),
                    carrier("idle", &["rust"]),
                    carrier("golang", &["go", "go-http-server"]),
                ];
                let got = ops().requests(&spec(), &views, &carriers).unwrap();
                let seen: Vec<_> = got
                    .iter()
                    .map(|request| {
                        let outputs = request.request.outputs.iter();
                        let each = outputs.map(|output| {
                            (output.view.viewer.as_str(), output.transpilers.join(","))
                        });
                        (request.plugin.as_str(), each.collect::<Vec<_>>())
                    })
                    .collect();
                let text = |pairs: &[(&'static str, &str)]| -> Vec<(&'static str, String)> {
                    pairs
                        .iter()
                        .map(|(viewer, names)| (*viewer, names.to_string()))
                        .collect()
                };
                assert_eq!(
                    seen,
                    [
                        (
                            "golang",
                            text(&[
                                ("server", "go,go-http-server"),
                                ("batch", "go-http-server,go")
                            ])
                        ),
                        ("typescript", text(&[("server", "ts"), ("client", "ts")])),
                    ]
                );
                assert_eq!(got[0].request.protocol, "9.9");
                assert_eq!(got[0].request.spec, spec());
                assert_eq!(got[0].request.outputs[1].view, views[2]);
            },
        );
    }

    fn transpile_req2(&self, t: &mut Suite) {
        t.case(
            "views の順、transpilers の順に集める。path は、きれいにする",
            || {
                let views = vec![
                    view(1, "server", "gen/server", &["go", "ts", "go-http-server"]),
                    view(2, "client", "", &["ts", "idle"]),
                    view(3, "server", "gen/again", &["go"]),
                ];
                let carriers = vec![
                    carrier("typescript", &["ts"]),
                    carrier("golang", &["go", "go-http-server"]),
                ];
                let requests = ops().requests(&spec(), &views, &carriers).unwrap();
                let answers = vec![
                    answer(
                        &requests[1],
                        &[
                            &[&[("gen/server/t.ts", "1")]],
                            &[&[("z.ts", "2"), ("a\\.\\b//c/../d.ts", "3")]],
                        ],
                    ),
                    answer(
                        &requests[0],
                        &[
                            &[
                                &[("gen/server/./deep/../deep/a.go", "4")],
                                &[("gen/server/h.go", "5")],
                            ],
                            &[&[("gen/again/a.go", "6")]],
                        ],
                    ),
                ];
                let got = collected(&views, &answers);
                assert_eq!(
                    paths(&got),
                    [
                        ("a/b/d.ts", "3", ""),
                        ("gen/again/a.go", "6", "gen/again"),
                        ("gen/server/deep/a.go", "4", "gen/server"),
                        ("gen/server/h.go", "5", "gen/server"),
                        ("gen/server/t.ts", "1", "gen/server"),
                        ("z.ts", "2", ""),
                    ]
                );
                assert_eq!(got.diagnostics, []);
            },
        );
        t.case("置き場の下にない path は、PLG_REQ1", || {
            let outside = ["../x.go", "gen/server/../../../x.go", "/abs/x.go", "\\abs\\x.go", "C:x.go", "", "x.go", "gen/x.go", "gen/client/x.go", "gen/server", "gen/server/", "gen/serverx/a.go"];
            for path in outside {
                let (views, answers) = one(&[(path, "x")]);
                let thrown = malformed(&views, &answers);
                assert_eq!(thrown.plugin, "p");
                let want = format!("PLG_REQ1: files の path \"{path}\" が、1 番目の [[emit]] の名前空間 server の出力先 gen/server の下にない");
                assert_eq!(thrown.reason, want);
            }
            let rooted = |path: &str| {
                let views = vec![view(1, "server", "", &["go"])];
                let requests = ops().requests(&spec(), &views, &vec![carrier("p", &["go"])]).unwrap();
                ops().collected(&views, &vec![answer(&requests[0], &[&[&[(path, "x")]]])])
            };
            for path in ["../x.go", "..", "a/..", "../../gen/x.go", "/abs/x.go", "\\abs\\x.go", "C:x.go"] {
                assert!(rooted(path).is_err(), "{path}");
            }
            assert!(rooted("C/x.go").is_ok());
        });
        t.case(
            "同じ単位の、ほかの出力の置き場と、その下は、PLG_REQ1",
            || {
                let views = |other: i64| {
                    vec![
                        view(1, "a", "gen/a", &["go"]),
                        view(other, "a.child", "gen/a/child", &["go"]),
                    ]
                };
                let run = |other: i64, path: &str| {
                    let views = views(other);
                    let requests = ops()
                        .requests(&spec(), &views, &vec![carrier("p", &["go"])])
                        .unwrap();
                    let answers = vec![answer(&requests[0], &[&[&[(path, "x")]], &[&[]]])];
                    ops().collected(&views, &answers).map(|got| got.files.len())
                };
                assert!(run(1, "gen/a/child/x.go").is_err());
                let views = views(1);
                let requests = ops().requests(&spec(), &views, &vec![carrier("p", &["go"])]).unwrap();
                let answers = vec![answer(&requests[0], &[&[&[("gen/a/child/x.go", "x")]], &[&[]]])];
                let want = "PLG_REQ1: files の path \"gen/a/child/x.go\" が、1 番目の [[emit]] の名前空間 a の出力先 gen/a の下にない";
                assert_eq!(malformed(&views, &answers).reason, want);
                assert!(run(1, "gen/a/child").is_err());
                assert_eq!(run(1, "gen/a/children.go").unwrap(), 1);
                assert_eq!(run(2, "gen/a/child/x.go").unwrap(), 1);
            },
        );
        t.case(
            "同じ答えに、同じ path が二度あれば、PLG_REQ2",
            || {
                let (views, answers) = one(&[("gen/server/a.go", "1"), ("gen/server/./a.go", "2")]);
                let thrown = malformed(&views, &answers);
                assert_eq!(thrown.plugin, "p");
                assert_eq!(
                    thrown.reason,
                    "PLG_REQ2: files の path \"gen/server/./a.go\" が二度ある"
                );
            },
        );
        t.case("errors のある答えは、飛ばす", || {
            let (views, mut answers) = one(&[("gen/server/a.go", "1")]);
            answers[0].response.outputs[0].results[0].errors = Some(vec![]);
            assert_eq!(collected(&views, &answers).files.len(), 1);
            let error = Diagnostic {
                code: "X_REQ1".to_string(),
                at: None,
                message: "m".to_string(),
            };
            answers[0].response.outputs[0].results[0].errors = Some(vec![error]);
            assert_eq!(collected(&views, &answers).files, []);
        });
        t.case(
            "答えのないトランスパイラは、飛ばす",
            || {
                let views = vec![view(1, "server", "gen/server", &["go"])];
                assert_eq!(collected(&views, &vec![]).files, []);
            },
        );
    }

    fn transpile_req3(&self, t: &mut Suite) {
        t.case("path の等しいファイルが、二つ以上あれば、最後に集めたものを残して、path ごとに warning の CFG_REQ1", || {
            let views = vec![
                view(1, "server", "gen", &["go", "ts"]),
                view(2, "client", "gen", &["ts"]),
            ];
            let carriers = vec![carrier("typescript", &["ts"]), carrier("golang", &["go"])];
            let requests = ops().requests(&spec(), &views, &carriers).unwrap();
            let answers = vec![
                answer(&requests[1], &[&[&[("gen/b.txt", "ts1"), ("gen/a.txt", "x")]], &[&[("gen/b.txt", "ts2"), ("gen/a.txt", "y")]]]),
                answer(&requests[0], &[&[&[("gen/b.txt", "go1"), ("gen/c.txt", "z")]]]),
            ];
            let got = collected(&views, &answers);
            let contents: Vec<&str> = got.files.iter().map(|file| file.content.as_str()).collect();
            assert_eq!(contents, ["y", "ts2", "z"]);
            let seen: Vec<_> = got.diagnostics.iter().map(|each| (each.code.as_str(), each.file.as_deref(), each.message.as_str())).collect();
            assert_eq!(
                seen,
                [
                    ("CFG_REQ1", Some("gen/a.txt"), "gen/a.txt に二つ以上の出どころが書こうとした: トランスパイラ ts（1 番目の [[emit]] の名前空間 server）、トランスパイラ ts（2 番目の [[emit]] の名前空間 client）"),
                    ("CFG_REQ1", Some("gen/b.txt"), "gen/b.txt に二つ以上の出どころが書こうとした: トランスパイラ go（1 番目の [[emit]] の名前空間 server）、トランスパイラ ts（1 番目の [[emit]] の名前空間 server）、トランスパイラ ts（2 番目の [[emit]] の名前空間 client）"),
                ]
            );
            assert!(got.diagnostics.iter().all(|each| each.severity == Severity::Warning && each.range.is_none()));
        });
        t.case("並びは、バイトの並びの小さい順", || {
            let (views, answers) = one(&[
                ("gen/server/b", "1"),
                ("gen/server/B", "2"),
                ("gen/server/a/x", "3"),
                ("gen/server/a-x", "4"),
            ]);
            let got = collected(&views, &answers);
            let order: Vec<&str> = got.files.iter().map(|file| file.content.as_str()).collect();
            assert_eq!(order, ["2", "4", "3", "1"]);
        });
    }

    fn transpile_req4(&self, t: &mut Suite) {
        const MAP: &str = "gen/server/hozo-tests.go.json";
        const TEST: &str =
            r#"{"name": "a", "file": "gen/server/a.go", "lines": {"start": 1, "end": 2}}"#;
        let reason = |path: &str, why: &str| {
            format!("PLG_REQ3: files の、テストの対応表 \"{path}\" が、約束の形でない: {why}")
        };
        let thrown = |files: &[(&str, &str)]| {
            let (views, answers) = one(files);
            malformed(&views, &answers)
        };
        t.case("約束の形の対応表は、ほかのファイルと同じに集める。知らない鍵は、見ない", || {
            let content = format!(
                r#"{{"more": 1, "tests": [{TEST}, {{"name": "b", "file": "gen/server/./a.go", "lines": {{"start": 3, "end": 3}}, "x": null}}]}}"#
            );
            let (views, answers) =
                one(&[("gen/server/./a.go", "x"), ("gen/server/in/hozo-tests.go.json", &content)]);
            let got = collected(&views, &answers);
            assert_eq!(got.files.len(), 2);
            let (views, answers) = one(&[("gen/server/hozo-tests.json", "{"), ("gen/server/hozo-tests.go.jsonl", "{")]);
            assert_eq!(collected(&views, &answers).files.len(), 2);
        });
        t.case("名前の、トランスパイラの名前が違えば、PLG_REQ3。path の誤りが、先", || {
            for (path, between) in [("gen/server/hozo-tests.ts.json", "ts"), ("gen/server/hozo-tests..json", "")] {
                let got = thrown(&[(path, "{")]);
                let why = format!("対応表の名前のトランスパイラ \"{between}\" が、起動したトランスパイラ \"go\" でない");
                assert_eq!((got.plugin.as_str(), got.reason), ("p", reason(path, &why)));
            }
            let got = thrown(&[("gen/server/hozo-tests.ts.json", "{"), ("gen/a.go", "x")]);
            assert!(got.reason.starts_with("PLG_REQ1: "), "{}", got.reason);
        });
        t.case("対応表の形の誤りは、表の上の行が先", || {
            let cases: &[(&str, &str)] = &[
                ("{", "対応表が JSON のオブジェクトでない"),
                ("null", "対応表が JSON のオブジェクトでない"),
                ("[]", "対応表が JSON のオブジェクトでない"),
                ("{}", "tests がない"),
                (r#"{"tests": null}"#, "tests がない"),
                (r#"{"tests": {}}"#, "tests が配列でない"),
                (r#"{"tests": [null]}"#, "tests[0] がオブジェクトでない"),
                (r#"{"tests": [1]}"#, "tests[0] がオブジェクトでない"),
                (r#"{"tests": [{}]}"#, "tests[0] に name がない"),
                (r#"{"tests": [{"name": null, "file": 1}]}"#, "tests[0] に name がない"),
                (r#"{"tests": [{"name": 1}]}"#, "tests[0] の name が文字列でない"),
                (r#"{"tests": [{"name": "", "file": null}]}"#, "tests[0] に file がない"),
                (r#"{"tests": [{"name": "", "file": 1}]}"#, "tests[0] の file が文字列でない"),
                (r#"{"tests": [{"name": "", "file": "nope"}]}"#, "tests[0] に lines がない"),
                (r#"{"tests": [{"name": "", "file": "nope", "lines": null}]}"#, "tests[0] に lines がない"),
                (r#"{"tests": [{"name": "", "file": "nope", "lines": {"start": 1, "end": 1}}]}"#, "tests[0] の name が空"),
                (r#"{"tests": [{"name": "a", "file": "nope", "lines": {"start": 1, "end": 1}}]}"#, "tests[0] の file \"nope\" が、同じ応答の files にない"),
            ];
            for (content, why) in cases {
                let got = thrown(&[("gen/server/a.go", "x"), (MAP, content)]);
                assert_eq!(got.reason, reason(MAP, why), "{content}");
            }
        });
        t.case("lines は、1 以上の整数の start と end（start ≦ end）を持つオブジェクト", || {
            let why = "tests[1] の lines が、1 以上の整数の start と end（始まり ≦ 終わり）を持つオブジェクトでない";
            for lines in [
                "1", "[1, 2]", "{}", r#"{"start": 1}"#, r#"{"end": 1}"#, r#"{"start": 0, "end": 1}"#,
                r#"{"start": 2, "end": 1}"#, r#"{"start": "1", "end": 2}"#, r#"{"start": 1.0, "end": 2}"#,
                r#"{"start": 1, "end": 1e2}"#, r#"{"start": 1, "end": 2147483648}"#,
            ] {
                let content = format!(r#"{{"tests": [{TEST}, {{"name": "", "file": 1, "lines": {lines}}}]}}"#).replace(r#""file": 1"#, r#""file": "nope""#);
                let got = thrown(&[("gen/server/a.go", "x"), (MAP, &content)]);
                assert_eq!(got.reason, reason(MAP, why), "{lines}");
            }
            let content = r#"{"tests": [{"name": "a", "file": "gen/server/a.go", "lines": {"start": 2147483647, "end": 2147483647}}]}"#;
            let (views, answers) = one(&[("gen/server/a.go", "x"), (MAP, content)]);
            assert_eq!(collected(&views, &answers).files.len(), 2);
        });
        t.case("name が、前の要素と等しければ、PLG_REQ3。file は、書いたとおりの path でも、きれいにした path でもよい", || {
            let content = format!(r#"{{"tests": [{TEST}, {TEST}]}}"#);
            let got = thrown(&[("gen/server/a.go", "x"), (MAP, &content)]);
            assert_eq!(got.reason, reason(MAP, "name \"a\" が二度ある"));
            let other = TEST.replace("\"a\"", "\"b\"").replace("gen/server/a.go", "gen/server/x/../a.go");
            let content = format!(r#"{{"tests": [{TEST}, {other}]}}"#);
            let (views, answers) = one(&[("gen/server/x/../a.go", "x"), (MAP, &content)]);
            assert_eq!(collected(&views, &answers).files.len(), 2);
        });
        t.case("確かめるのは、答えごと: ほかのトランスパイラの答えのファイルは、file に書けない。errors のある答えは、見ない", || {
            let views = vec![view(1, "server", "gen/server", &["go", "ts"])];
            let requests = ops()
                .requests(&spec(), &views, &vec![carrier("p", &["go", "ts"])])
                .unwrap();
            let content = format!(r#"{{"tests": [{TEST}]}}"#);
            let map: &[(&str, &str)] = &[(MAP, &content)];
            let answers = vec![answer(&requests[0], &[&[map, &[("gen/server/a.go", "x")]]])];
            let got = malformed(&views, &answers);
            assert_eq!(got.reason, reason(MAP, "tests[0] の file \"gen/server/a.go\" が、同じ応答の files にない"));
            let mut failed = answers.clone();
            failed[0].response.outputs[0].results[0].errors = Some(vec![Diagnostic {
                code: "X_REQ1".to_string(),
                message: "m".to_string(),
                at: None,
            }]);
            assert_eq!(collected(&views, &failed).files.len(), 1);
        });
    }
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
