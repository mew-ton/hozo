//! 要求（`hozo.plugin_host.Requirement`）ごとのテスト。
//!
//! 例外の `reason` の文面は、実装が決めるので、空でないことだけを確かめる。

mod common;

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use common::{
    applied, diagnostic, exited, files, model, order, order_on, plugin, program, query, refused,
    span, spec, stopped, text, FILE, VOCABULARY,
};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{
    Classify, ClassifyCase, ClassifySubject, DecidedBy, Decl, Program, TypeSubject,
};
use hozo_plugin_host::generated::rust_design::{run_requirements, Requirements};
use hozo_plugin_host::generated::{
    BodiesState, Covered, Crashed, Ended, MalformedOutput, Order, Outcome, Plugin, Query,
};
use hozo_plugin_host::ops;
use hozo_runtime::testing::Suite;
use hozo_runtime::Error;

const QUIET: &str = r#"{"errors":[],"warnings":[]}"#;

const DONE: &str = r#"{"outputs":[{"results":[{"files":[],"warnings":[]}]}]}"#;

#[derive(Default)]
struct Script {
    endings: RefCell<BTreeMap<String, VecDeque<Ended>>>,
    runs: RefCell<Vec<String>>,
}

impl BodiesState for Script {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(false)
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(vec![])
    }

    fn run(&self, plugin: &Plugin, input: &String) -> Result<Ended, Error> {
        let request: serde_json::Value = serde_json::from_str(input).expect("request");
        let direction = request["direction"].as_str().expect("direction");
        let run = format!("{direction} {}", plugin.name);
        self.runs.borrow_mut().push(run.clone());
        let mut endings = self.endings.borrow_mut();
        let ending = endings.get_mut(&run).and_then(VecDeque::pop_front);
        Ok(ending.unwrap_or_else(|| panic!("{run}: 台本にない起動")))
    }
}

struct Asked {
    got: Result<Outcome, Error>,
    runs: Vec<String>,
}

fn ask(
    plugins: &[Plugin],
    program: &Program,
    orders: &[Order],
    endings: &[(&str, Ended)],
) -> Asked {
    let script = Rc::new(Script::default());
    for (run, ended) in endings {
        let mut all = script.endings.borrow_mut();
        all.entry((*run).to_string())
            .or_default()
            .push_back(ended.clone());
    }
    let got = ops(script.clone()).ask(
        &plugins.to_vec(),
        &spec(program.clone()),
        &orders.to_vec(),
        &files(),
    );
    let runs = script.runs.borrow().clone();
    Asked { got, runs }
}

impl Asked {
    fn outcome(&self) -> &Outcome {
        match &self.got {
            Ok(outcome) => outcome,
            Err(err) => panic!("want an outcome, got {err}"),
        }
    }

    fn assert_crashed(&self, plugin: &str) {
        let err = self.got.as_ref().expect_err("want Crashed");
        let thrown = err.downcast_ref::<Crashed>();
        let thrown = thrown.unwrap_or_else(|| panic!("want Crashed, got {err}"));
        assert_eq!(thrown.plugin, plugin);
        assert!(!thrown.reason.is_empty());
    }

    fn assert_malformed(&self, plugin: &str) {
        let err = self.got.as_ref().expect_err("want MalformedOutput");
        let thrown = err.downcast_ref::<MalformedOutput>();
        let thrown = thrown.unwrap_or_else(|| panic!("want MalformedOutput, got {err}"));
        assert_eq!(thrown.plugin, plugin);
        assert!(!thrown.reason.is_empty());
    }
}

const READ: &str = r#"{"recognized":true,"files":[]}"#;

/// `queries` を送る。`endings` は、起動（`coverage <プラグインの名前>`）ごとの終わり方。
fn cover(queries: &[Query], endings: &[(&str, Ended)]) -> (Result<Covered, Error>, Vec<String>) {
    let script = Rc::new(Script::default());
    for (run, ended) in endings {
        let mut all = script.endings.borrow_mut();
        all.entry((*run).to_string())
            .or_default()
            .push_back(ended.clone());
    }
    let got = ops(script.clone()).covered(&queries.to_vec());
    let runs = script.runs.borrow().clone();
    (got, runs)
}

fn thrown<T: Clone + hozo_runtime::Exception>(got: &Result<Covered, Error>) -> T {
    let err = got.as_ref().expect_err("want an exception");
    let thrown = err.downcast_ref::<T>();
    thrown.unwrap_or_else(|| panic!("got {err}")).clone()
}

fn using_http() -> Program {
    program(vec![model("shop.Order", 3, &["design.http.get"], &[])])
}

fn http() -> Plugin {
    plugin("http", &["design.http"])
}

fn classify(name: &str, on: &str) -> Decl {
    Decl::Classify(Classify {
        name: name.to_string(),
        description: None,
        decorators: vec![],
        span: span(1),
        project: None,
        uses: vec![],
        exported: true,
        subject: ClassifySubject::Type(TypeSubject { type_: text() }),
        cases: vec![ClassifyCase {
            name: "Only".to_string(),
            description: None,
            decorators: applied(on),
            as_: vec![],
            exceptions: None,
            rest: None,
            span: span(1),
        }],
        decided_by: DecidedBy::Predicate,
        absent: None,
    })
}

/// 宣言が `decls` の仕様で、`plugins` を渡したときの、起動の並び。
fn consulted(plugins: &[Plugin], decls: Vec<Decl>) -> Vec<String> {
    let endings: Vec<(String, Ended)> = plugins
        .iter()
        .map(|each| (format!("read {}", each.name), exited(0, QUIET)))
        .collect();
    let endings: Vec<(&str, Ended)> = endings
        .iter()
        .map(|(run, ended)| (run.as_str(), ended.clone()))
        .collect();
    let asked = ask(plugins, &program(decls), &[], &endings);
    asked.outcome();
    asked.runs
}

fn answered(stdout: &str) -> Asked {
    ask(
        &[http()],
        &using_http(),
        &[],
        &[("read http", exited(0, stdout))],
    )
}

/// `emit` の応答が `stdout` のときの結果。出力は二つで、トランスパイラは、二つと一つ。
fn built(stdout: &str) -> Asked {
    let sent = order("go", &[&["go", "go-http"], &["go"]]);
    ask(
        &[],
        &program(vec![]),
        &[sent],
        &[("emit go", exited(0, stdout))],
    )
}

/// 診断の位置: ファイルと、範囲（始まりの行、列、終わりの行、列）。
type Place = (Option<String>, Option<(i64, i64, i64, i64)>);

fn located(at: &str) -> Place {
    let stdout =
        format!(r#"{{"errors":[{{"code":"HTTP_REQ1","at":{at},"message":"m"}}],"warnings":[]}}"#);
    let asked = answered(&stdout);
    let [found] = asked.outcome().diagnostics.as_slice() else {
        panic!("want one, got {:?}", asked.outcome().diagnostics);
    };
    let range = found.range.as_ref();
    let range = range.map(|x| (x.start.line, x.start.col, x.end.line, x.end.col));
    (found.file.clone(), range)
}

fn error(code: &str, message: &str) -> Diagnostic {
    diagnostic(Severity::Error, code, message, None, None)
}

fn warning(code: &str, message: &str) -> Diagnostic {
    diagnostic(Severity::Warning, code, message, None, None)
}

struct Cases;

impl Requirements for Cases {
    fn pluginhost_req1(&self, t: &mut Suite) {
        t.case(
            "宣言、フィールド、ケースのデコレータで選ぶ",
            || {
                let plugins = [
                    plugin("cli", &["design.cli"]),
                    plugin("db", &["design.db"]),
                    plugin("http", &["design.http"]),
                    plugin("valid", &["design.valid"]),
                ];
                let decls = vec![
                    model("shop.Order", 3, &["design.http.get"], &["design.db.id"]),
                    classify("shop.Kind", "design.valid.message"),
                ];
                assert_eq!(
                    consulted(&plugins, decls),
                    ["read db", "read http", "read valid"]
                );
            },
        );
        t.case(
            "名前空間は、最後の名前を除いた全体を比べる",
            || {
                let plugins = [plugin("db", &["design"]), plugin("http", &["design.http"])];
                let deeper = vec![model("shop.Order", 3, &["design.http.v2.get"], &[])];
                assert_eq!(consulted(&plugins, deeper), [""; 0]);
            },
        );
        t.case(
            "どれか一つの名前空間で足り、一度だけ送る",
            || {
                let plugins = [plugin("web", &["design.html", "design.http", "design.db"])];
                let decls = vec![model(
                    "shop.Order",
                    3,
                    &["design.http.get", "design.http.auth"],
                    &["design.db.id"],
                )];
                assert_eq!(consulted(&plugins, decls), ["read web"]);
            },
        );
        t.case("名前の辞書順に送る", || {
            let plugins = [http(), plugin("a", &["design.http"])];
            let decls = vec![model("shop.Order", 3, &["design.http.get"], &[])];
            assert_eq!(consulted(&plugins, decls), ["read a", "read http"]);
        });
    }

    fn pluginhost_req2(&self, t: &mut Suite) {
        let orders = || [order("ts", &[&["ts"]]), order("go", &[&["go"]])];
        t.case("並びの順に、read の後に送る", || {
            let asked = ask(
                &[http()],
                &using_http(),
                &orders(),
                &[
                    (
                        "read http",
                        exited(0, r#"{"errors":[],"warnings":[{"message":"m"}]}"#),
                    ),
                    ("emit ts", exited(0, DONE)),
                    ("emit go", exited(0, DONE)),
                ],
            );
            assert_eq!(asked.runs, ["read http", "emit ts", "emit go"]);
            let sent: Vec<Order> = asked
                .outcome()
                .answers
                .iter()
                .map(|each| each.order.clone())
                .collect();
            assert_eq!(sent, orders());
        });
        t.case("read に error があれば、送らない", || {
            let stdout = r#"{"errors":[{"code":"HTTP_REQ1","message":"m"}],"warnings":[]}"#;
            let asked = ask(
                &[http()],
                &using_http(),
                &orders(),
                &[("read http", exited(0, stdout))],
            );
            assert_eq!(asked.runs, ["read http"]);
            assert_eq!(asked.outcome().answers, []);
            assert_eq!(asked.outcome().diagnostics, [error("HTTP_REQ1", "m")]);
        });
        t.case("emit の error は、後ろの emit を止めない", || {
            let failed = r#"{"outputs":[{"results":[{"files":[],"warnings":[],"errors":[{"code":"TS_REQ1","message":"m"}]}]}]}"#;
            let asked = ask(
                &[],
                &program(vec![]),
                &orders(),
                &[
                    ("emit ts", exited(0, failed)),
                    ("emit go", exited(0, DONE)),
                ],
            );
            assert_eq!(asked.runs, ["emit ts", "emit go"]);
            assert_eq!(asked.outcome().answers.len(), 2);
            assert_eq!(asked.outcome().diagnostics, [error("TS_REQ1", "m")]);
        });
    }

    fn pluginhost_req3(&self, t: &mut Suite) {
        for (code, want) in [("protocol", "MAN_REQ1"), ("unsupported", "MAN_REQ4")] {
            t.case(
                &format!("read の断り {code}: 後ろにも送る"),
                || {
                    let plugins = [http(), plugin("web", &["design.http"])];
                    let asked = ask(
                        &plugins,
                        &using_http(),
                        &[order("go", &[&["go"]])],
                        &[("read http", refused(code)), ("read web", exited(0, QUIET))],
                    );
                    assert_eq!(asked.runs, ["read http", "read web"]);
                    assert_refusal(&asked, want, "plugins/http/hozo-plugin.toml");
                },
            );
            t.case(
                &format!("emit の断り {code}: 後ろにも送る"),
                || {
                    let asked = ask(
                        &[],
                        &program(vec![]),
                        &[order("ts", &[&["ts"]]), order("go", &[&["go"]])],
                        &[("emit ts", refused(code)), ("emit go", exited(0, DONE))],
                    );
                    assert_eq!(asked.runs, ["emit ts", "emit go"]);
                    assert_eq!(asked.outcome().answers.len(), 1);
                    assert_eq!(asked.outcome().answers[0].order.plugin.name, "go");
                    assert_refusal(&asked, want, "plugins/ts/hozo-plugin.toml");
                },
            );
        }
        let not_utf8 = Ended {
            code: Some(2),
            stdout: None,
            failure: None,
        };
        for (name, ended) in [
            ("ほかの code", refused("other")),
            ("応答の形", exited(2, QUIET)),
            ("UTF-8 でない", not_utf8),
        ] {
            t.case(&format!("終了コード 2 で、{name}"), || {
                let plugins = [http(), plugin("web", &["design.http"])];
                let asked = ask(
                    &plugins,
                    &using_http(),
                    &[],
                    &[("read http", ended.clone())],
                );
                asked.assert_malformed("http");
                assert_eq!(asked.runs, ["read http"]);
            });
        }
        for (name, ended) in [
            ("終了コード 1", exited(1, QUIET)),
            ("終了コード 3", exited(3, DONE)),
            ("終了コードがない", stopped("unreachable")),
        ] {
            t.case(&format!("read の、{name}"), || {
                let plugins = [http(), plugin("web", &["design.http"])];
                let asked = ask(
                    &plugins,
                    &using_http(),
                    &[],
                    &[("read http", ended.clone())],
                );
                asked.assert_crashed("http");
                assert_eq!(asked.runs, ["read http"]);
            });
            t.case(&format!("emit の、{name}"), || {
                let asked = ask(
                    &[],
                    &program(vec![]),
                    &[order("ts", &[&["ts"]]), order("go", &[&["go"]])],
                    &[("emit ts", ended.clone())],
                );
                asked.assert_crashed("ts");
                assert_eq!(asked.runs, ["emit ts"]);
            });
        }
    }

    fn pluginhost_req6(&self, t: &mut Suite) {
        t.case("並びの順に、一つずつ送る。answers は、送った順", || {
            let queries = [query("ts"), query("go")];
            let go = r#"{"recognized":false,"files":[{"path":"a","lines":[{"start":1,"end":1},{"start":2,"end":2147483647}]}]}"#;
            let (got, runs) = cover(&queries, &[("coverage go", exited(0, go)), ("coverage ts", exited(0, READ))]);
            assert_eq!(runs, ["coverage ts", "coverage go"]);
            let got = got.unwrap();
            assert_eq!(got.diagnostics, vec![]);
            let plugins: Vec<&str> = got.answers.iter().map(|each| each.query.plugin.name.as_str()).collect();
            assert_eq!(plugins, ["ts", "go"]);
            assert_eq!(got.answers[0].query, queries[0]);
            assert!(got.answers[0].response.recognized);
            assert!(!got.answers[1].response.recognized);
            assert_eq!(got.answers[1].response.files[0].lines.len(), 2);
        });
        t.case(
            "送るものがなければ、何も動かさない",
            || {
                let (got, runs) = cover(&[], &[]);
                assert_eq!(runs, Vec::<String>::new());
                assert_eq!(got.unwrap().answers, vec![]);
            },
        );
        for (code, want) in [("protocol", "MAN_REQ1"), ("unsupported", "MAN_REQ4")] {
            t.case(
                &format!("断り {code}: 診断にして、後ろにも送る"),
                || {
                    let (got, runs) = cover(
                        &[query("ts"), query("go")],
                        &[
                            ("coverage ts", refused(code)),
                            ("coverage go", exited(0, READ)),
                        ],
                    );
                    assert_eq!(runs, ["coverage ts", "coverage go"]);
                    let got = got.unwrap();
                    assert_eq!(got.answers.len(), 1);
                    assert_eq!(got.answers[0].query.plugin.name, "go");
                    let [found] = got.diagnostics.as_slice() else {
                        panic!("want one, got {:?}", got.diagnostics);
                    };
                    assert_eq!(
                        (found.severity.clone(), found.code.as_str()),
                        (Severity::Error, want)
                    );
                    assert_eq!(found.file.as_deref(), Some("plugins/ts/hozo-plugin.toml"));
                    assert_eq!(found.range, None);
                },
            );
        }
        t.case(
            "終了コード 2 で、断りの応答でなければ、MalformedOutput で、そこで終わる",
            || {
                let (got, runs) = cover(
                    &[query("ts"), query("go")],
                    &[("coverage ts", exited(2, READ))],
                );
                assert_eq!(thrown::<MalformedOutput>(&got).plugin, "ts");
                assert_eq!(runs, ["coverage ts"]);
            },
        );
        for ended in [exited(1, READ), stopped("unreachable")] {
            t.case(
                &format!(
                    "ほかの終わり方（{:?}）は、Crashed で、そこで終わる",
                    ended.code
                ),
                || {
                    let (got, runs) = cover(
                        &[query("ts"), query("go")],
                        &[("coverage ts", ended.clone())],
                    );
                    let crashed = thrown::<Crashed>(&got);
                    assert_eq!(crashed.plugin, "ts");
                    assert!(!crashed.reason.is_empty());
                    assert_eq!(runs, ["coverage ts"]);
                },
            );
        }
    }

    fn pluginhost_req4(&self, t: &mut Suite) {
        for stdout in [
            "",
            "[]",
            r#"{"files":[]}"#,
            r#"{"recognized":true}"#,
            r#"{"recognized":null,"files":[]}"#,
            r#"{"recognized":"yes","files":[]}"#,
            r#"{"recognized":true,"files":null}"#,
            r#"{"recognized":true,"files":{}}"#,
            r#"{"recognized":true,"files":[]} 1"#,
            r#"{"recognized":true,"files":[{"lines":[]}]}"#,
            r#"{"recognized":true,"files":[{"path":1,"lines":[]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a"}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":null}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":1}]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":"1","end":1}]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":0,"end":1}]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":1.5,"end":2}]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":2,"end":1}]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":1,"end":2147483648}]}]}"#,
            r#"{"recognized":true,"files":[{"path":"a","lines":[]},{"path":"b","lines":[{"start":1,"end":1},{"start":-1,"end":1}]}]}"#,
        ] {
            t.case(&format!("coverage: {stdout}"), || {
                let (got, _) = cover(&[query("go")], &[("coverage go", exited(0, stdout))]);
                assert_eq!(thrown::<MalformedOutput>(&got).plugin, "go");
            });
        }
        t.case("coverage: UTF-8 でない", || {
            let ended = Ended {
                code: Some(0),
                stdout: None,
                failure: None,
            };
            let (got, _) = cover(&[query("go")], &[("coverage go", ended)]);
            assert_eq!(thrown::<MalformedOutput>(&got).plugin, "go");
        });
        t.case("coverage: 型にないフィールドと、後ろの空白", || {
            let stdout = r#"{"more":1,"recognized":true,"files":[{"path":"a","lines":[{"start":1,"end":1,"x":1}],"y":2}]} "#;
            let (got, _) = cover(&[query("go")], &[("coverage go", exited(0, stdout))]);
            assert_eq!(got.unwrap().answers[0].response.files[0].path, "a");
        });

        t.case("UTF-8 でない", || {
            let ended = Ended {
                code: Some(0),
                stdout: None,
                failure: None,
            };
            let asked = ask(&[http()], &using_http(), &[], &[("read http", ended)]);
            asked.assert_malformed("http");
        });
        for stdout in [
            "",
            "null",
            "[]",
            r#"{"errors":[],"warnings":[]} {}"#,
            r#"{"errors":[]}"#,
            r#"{"warnings":[]}"#,
            r#"{"errors":null,"warnings":[]}"#,
            r#"{"errors":[],"warnings":null}"#,
            r#"{"errors":{},"warnings":[]}"#,
            r#"{"errors":[null],"warnings":[]}"#,
            r#"{"errors":[{"message":"m"}],"warnings":[]}"#,
            r#"{"errors":[{"code":null,"message":"m"}],"warnings":[]}"#,
            r#"{"errors":[{"code":"A_REQ1"}],"warnings":[]}"#,
            r#"{"errors":[{"code":"A_REQ1","at":1,"message":"m"}],"warnings":[]}"#,
            r#"{"errors":[],"warnings":[{}]}"#,
            r#"{"errors":[],"warnings":[{"code":1,"message":"m"}]}"#,
        ] {
            t.case(&format!("read: {stdout}"), || {
                answered(stdout).assert_malformed("http");
            });
        }
        t.case("read: なくてよいものと、型にないフィールドと、後ろの空白", || {
            let stdout = concat!(
                r#"{"more":1,"errors":[{"code":"A_REQ1","at":null,"message":"m","severity":"x"}],"#,
                r#""warnings":[{"code":null,"at":null,"message":"n"}]}"#,
                " \n"
            );
            let asked = answered(stdout);
            assert_eq!(
                asked.outcome().diagnostics,
                [error("A_REQ1", "m"), warning("PLG_REQ4", "http: n")]
            );
        });
        let one = r#"{"files":[],"warnings":[]}"#;
        for stdout in [
            r#"{}"#.to_string(),
            r#"{"outputs":null}"#.to_string(),
            format!(r#"{{"outputs":[{{"results":[{one},{one}]}}]}}"#),
            format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{one}]}},{{"results":[]}}]}}"#
            ),
            format!(r#"{{"outputs":[{{"results":[{one}]}},{{"results":[{one}]}}]}}"#),
            format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{one},{one}]}}]}}"#),
            format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{}}]}}"#),
            format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[]}}]}}]}}"#
            ),
            format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":null}}]}}"#),
            format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":null,"warnings":[]}}]}}]}}"#
            ),
            format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[],"warnings":null}}]}}]}}"#
            ),
            format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[{{"path":"a"}}],"warnings":[]}}]}}]}}"#
            ),
        ] {
            t.case(&format!("emit: {stdout}"), || {
                built(&stdout).assert_malformed("go");
            });
        }
        t.case(
            "emit: トランスパイラのない出力の results が null",
            || {
                let asked = ask(
                    &[],
                    &program(vec![]),
                    &[order("go", &[&[]])],
                    &[("emit go", exited(0, r#"{"outputs":[{"results":null}]}"#))],
                );
                asked.assert_malformed("go");
            },
        );
        t.case("emit: errors は、null でもよい", || {
            let stdout = format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[],"warnings":[],"errors":null}}]}}]}}"#
            );
            assert_eq!(built(&stdout).outcome().answers.len(), 1);
        });
    }

    fn pluginhost_req5(&self, t: &mut Suite) {
        let shop = || Some(FILE.to_string());
        for (at, file, range) in [
            ("null", None, None),
            (r#""""#, None, None),
            (r#""shop.Order""#, shop(), Some((3, 1, 3, 9))),
            (r#""shop.Missing""#, None, None),
            (r#""spec/shop.hozo:7:2""#, shop(), Some((7, 2, 7, 2))),
            (
                r#""hozo:plugin/http/http.hozo:4:5""#,
                Some(VOCABULARY.to_string()),
                Some((4, 5, 4, 5)),
            ),
            (r#""other.hozo:7:2""#, Some("other.hozo".to_string()), None),
            (r#""spec/shop.hozo:0:2""#, None, None),
            (r#""spec/shop.hozo:7:0""#, None, None),
            (r#""spec/shop.hozo:7:x""#, None, None),
            (r#""spec/shop.hozo:7""#, None, None),
            (r#""spec/shop.hozo""#, shop(), None),
            (
                r#""hozo:plugin/http/http.hozo""#,
                Some(VOCABULARY.to_string()),
                None,
            ),
            (r#""other.hozo""#, None, None),
        ] {
            t.case(&format!("位置 {at}"), || {
                assert_eq!(located(at), (file.clone(), range));
            });
        }
        t.case("read: errors、warnings の順で、code のない警告に、プラグインの名前", || {
            let stdout = concat!(
                r#"{"warnings":[{"code":"W_REQ1","message":"w1"},{"message":"w2"},{"code":"","message":"w3"}],"#,
                r#""errors":[{"code":"E_REQ1","message":"e1"},{"code":"E_REQ2","message":"e2"}]}"#
            );
            let want = [
                error("E_REQ1", "e1"),
                error("E_REQ2", "e2"),
                warning("W_REQ1", "w1"),
                warning("PLG_REQ4", "http: w2"),
                warning("PLG_REQ4", "http: w3"),
            ];
            assert_eq!(answered(stdout).outcome().diagnostics, want);
        });
        t.case("emit: 結果ごとの順で、宣言の位置は、送った仕様で引く", || {
            let result = |name: &str| {
                format!(
                    r#"{{"files":[],"warnings":[{{"message":"{name}"}}],"errors":[{{"code":"E_REQ1","at":"shop.Order","message":"{name}"}}]}}"#
                )
            };
            let stdout = format!(
                r#"{{"outputs":[{{"results":[{},{}]}},{{"results":[{}]}}]}}"#,
                result("a"),
                result("b"),
                result("c")
            );
            let decls = program(vec![model("shop.Order", 5, &[], &[])]);
            let asked = ask(
                &[],
                &program(vec![]),
                &[order_on("go", &[&["go", "go-http"], &["ts"]], decls)],
                &[("emit go", exited(0, &stdout))],
            );
            let placed = |message: &str| {
                let range = Some((5, 1, 5, 9));
                diagnostic(Severity::Error, "E_REQ1", message, Some(FILE), range)
            };
            let want = [
                placed("a"),
                warning("PLG_REQ4", "go: a"),
                placed("b"),
                warning("PLG_REQ4", "go-http: b"),
                placed("c"),
                warning("PLG_REQ4", "ts: c"),
            ];
            assert_eq!(asked.outcome().diagnostics, want);
        });
        t.case("同じ診断は、read と emit をまたいで、最初の一つ", || {
            let heard = r#"{"errors":[],"warnings":[{"code":"A_REQ1","message":"m"},{"code":"A_REQ1","message":"m"}]}"#;
            let result = concat!(
                r#"{"files":[],"errors":[{"code":"A_REQ1","message":"m"}],"warnings":["#,
                r#"{"code":"A_REQ1","message":"m"},{"code":"A_REQ1","message":"n"},"#,
                r#"{"code":"B_REQ1","message":"m"},{"code":"A_REQ1","at":"spec/shop.hozo","message":"m"}]}"#
            );
            let asked = ask(
                &[http()],
                &using_http(),
                &[order("go", &[&["go"]])],
                &[
                    ("read http", exited(0, heard)),
                    (
                        "emit go",
                        exited(0, &format!(r#"{{"outputs":[{{"results":[{result}]}}]}}"#)),
                    ),
                ],
            );
            let want = [
                warning("A_REQ1", "m"),
                error("A_REQ1", "m"),
                warning("A_REQ1", "n"),
                warning("B_REQ1", "m"),
                diagnostic(Severity::Warning, "A_REQ1", "m", Some(FILE), None),
            ];
            assert_eq!(asked.outcome().diagnostics, want);
        });
    }
}

fn assert_refusal(asked: &Asked, code: &str, manifest: &str) {
    let [found] = asked.outcome().diagnostics.as_slice() else {
        panic!("want one, got {:?}", asked.outcome().diagnostics);
    };
    assert_eq!(found.severity, Severity::Error);
    assert_eq!(found.code, code);
    assert_eq!(found.file.as_deref(), Some(manifest));
    assert_eq!(found.range, None);
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
