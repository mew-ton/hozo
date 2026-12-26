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
                    view(1, "server", "gen/server", &["go", "go-http", "ts"]),
                    view(2, "client", "gen/client", &["ts"]),
                    view(3, "batch", "gen/batch", &["go-http", "go"]),
                ];
                let carriers = vec![
                    carrier("typescript", &["ts"]),
                    carrier("idle", &["rust"]),
                    carrier("golang", &["go", "go-http"]),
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
                            text(&[("server", "go,go-http"), ("batch", "go-http,go")])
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
                    view(1, "server", "gen/server", &["go", "ts", "go-http"]),
                    view(2, "client", "", &["ts", "idle"]),
                    view(3, "server", "gen/again", &["go"]),
                ];
                let carriers = vec![
                    carrier("typescript", &["ts"]),
                    carrier("golang", &["go", "go-http"]),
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
        t.case("path の等しいファイルが、二つ以上あれば、path ごとに CFG_REQ1", || {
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
            assert_eq!(contents, ["x", "y", "go1", "ts1", "ts2", "z"]);
            let seen: Vec<_> = got.diagnostics.iter().map(|each| (each.code.as_str(), each.file.as_deref(), each.message.as_str())).collect();
            assert_eq!(
                seen,
                [
                    ("CFG_REQ1", Some("gen/a.txt"), "gen/a.txt に二つ以上の出どころが書こうとした: トランスパイラ ts（1 番目の [[emit]] の名前空間 server）、トランスパイラ ts（2 番目の [[emit]] の名前空間 client）"),
                    ("CFG_REQ1", Some("gen/b.txt"), "gen/b.txt に二つ以上の出どころが書こうとした: トランスパイラ go（1 番目の [[emit]] の名前空間 server）、トランスパイラ ts（1 番目の [[emit]] の名前空間 server）、トランスパイラ ts（2 番目の [[emit]] の名前空間 client）"),
                ]
            );
            assert!(got.diagnostics.iter().all(|each| each.severity == Severity::Error && each.range.is_none()));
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
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
