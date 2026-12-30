//! 葉と分類の、単体テスト。
//!
//! 断りの診断のメッセージの文面は、実装が決めるので、応答が決める部分を含むことだけを確かめる。

mod common;

use common::{
    diagnostic, exited, files, model, order, plugin, program, query, refused, spec, stopped, FILE,
};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::plugin::{
    CoverageRequest, CoverageResponse, CoveredFile, EmitRequest, EmitResponse, File, LineRange,
    OutputResult, ReadRequest, ReadResponse, TranspilerResult, Warning,
};
use hozo_plugin_host::generated::testkit::*;
use hozo_plugin_host::generated::{Answer, Ended, Leaves};
use hozo_plugin_host::PluginHost;
use hozo_runtime::testing::Suite;
use hozo_runtime::Error;

type Got<T> = Result<T, Error>;
type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

fn is<T: PartialEq + std::fmt::Debug + 'static>(want: T) -> Then<T> {
    then(move |got| assert_eq!(value(got), &want))
}

fn assert_request<T: hozo_runtime::Json + PartialEq + std::fmt::Debug>(
    json: &str,
    direction: &str,
    want: &T,
) {
    let raw: serde_json::Value = serde_json::from_str(json).expect("JSON");
    assert_eq!(raw["protocol"], "9.9");
    assert_eq!(raw["direction"], direction);
    let read: T = hozo_runtime::json::from_str(json).expect("request");
    assert_eq!(&read, want);
}

fn warning(code: Option<&str>, message: &str) -> Warning {
    Warning {
        code: code.map(str::to_string),
        at: None,
        message: message.to_string(),
    }
}

fn result(warnings: Vec<Warning>) -> TranspilerResult {
    TranspilerResult {
        files: vec![File {
            path: "gen/shop/a.go".to_string(),
            content: "package shop\n".to_string(),
        }],
        warnings,
        errors: None,
    }
}

struct Cases;

impl LeafCases for Cases {
    fn breakage(&self) -> &dyn BreakageCases {
        self
    }
    fn refusal(&self) -> &dyn RefusalCases {
        self
    }
    fn readers(&self) -> &dyn ReadersCases {
        self
    }
    fn read_request(&self) -> &dyn ReadRequestCases {
        self
    }
    fn read_response(&self) -> &dyn ReadResponseCases {
        self
    }
    fn read_findings(&self) -> &dyn ReadFindingsCases {
        self
    }
    fn emit_request(&self) -> &dyn EmitRequestCases {
        self
    }
    fn emit_response(&self) -> &dyn EmitResponseCases {
        self
    }
    fn emit_findings(&self) -> &dyn EmitFindingsCases {
        self
    }
    fn coverage_request(&self) -> &dyn CoverageRequestCases {
        self
    }
    fn coverage_response(&self) -> &dyn CoverageResponseCases {
        self
    }
    fn distinct(&self) -> &dyn DistinctCases {
        self
    }
}

impl BreakageCases for Cases {
    fn ok(&self) -> BreakageCase {
        BreakageCase {
            ended: stopped("unreachable"),
            then: is("unreachable".to_string()),
        }
    }
}

impl RefusalCases for Cases {
    fn ok(&self) -> RefusalCase {
        RefusalCase {
            plugin: plugin("http", &[]),
            ended: refused("protocol"),
            then: then(|got: &Got<Diagnostic>| {
                let got = value(got);
                assert_eq!(got.code, "MAN_REQ1");
                assert!(got.message.contains("because"), "{}", got.message);
                assert!(got.message.contains("http"), "{}", got.message);
            }),
        }
    }
    fn malformed_output(&self) -> RefusalCase {
        RefusalCase {
            plugin: plugin("http", &[]),
            ended: exited(2, ""),
            then: None,
        }
    }
}

impl ReadersCases for Cases {
    fn ok(&self) -> ReadersCase {
        ReadersCase {
            program: program(vec![model("shop.Order", 3, &["design.http.get"], &[])]),
            plugins: vec![
                plugin("db", &["design.db"]),
                plugin("http", &["design.http"]),
            ],
            then: is(vec![plugin("http", &["design.http"])]),
        }
    }
}

impl ReadRequestCases for Cases {
    fn ok(&self) -> ReadRequestCase {
        let sent = spec(program(vec![model("shop.Order", 3, &[], &[])]));
        ReadRequestCase {
            spec: sent.clone(),
            then: then(move |got: &Got<String>| {
                let want = ReadRequest {
                    protocol: "9.9".to_string(),
                    spec: sent.clone(),
                };
                assert_request(value(got), "read", &want);
            }),
        }
    }
}

impl ReadResponseCases for Cases {
    fn ok(&self) -> ReadResponseCase {
        ReadResponseCase {
            plugin: plugin("http", &[]),
            ended: exited(0, r#"{"errors":[],"warnings":[{"message":"m"}]}"#),
            then: is(ReadResponse {
                errors: vec![],
                warnings: vec![warning(None, "m")],
            }),
        }
    }
    fn malformed_output(&self) -> ReadResponseCase {
        ReadResponseCase {
            plugin: plugin("http", &[]),
            ended: exited(0, "{}"),
            then: None,
        }
    }
}

impl ReadFindingsCases for Cases {
    fn ok(&self) -> ReadFindingsCase {
        ReadFindingsCase {
            plugin: plugin("http", &[]),
            response: ReadResponse {
                errors: vec![hozo_ir::plugin::Diagnostic {
                    code: "HTTP_REQ1".to_string(),
                    at: Some("shop.Order".to_string()),
                    message: "e".to_string(),
                }],
                warnings: vec![warning(None, "w")],
            },
            program: program(vec![model("shop.Order", 3, &[], &[])]),
            files: files(),
            then: is(vec![
                diagnostic(
                    Severity::Error,
                    "HTTP_REQ1",
                    "e",
                    Some(FILE),
                    Some((3, 1, 3, 9)),
                ),
                diagnostic(Severity::Warning, "PLG_REQ4", "http: w", None, None),
            ]),
        }
    }
}

impl EmitRequestCases for Cases {
    fn ok(&self) -> EmitRequestCase {
        let sent = order("go", &[&["go", "go-http-server"]]).request;
        EmitRequestCase {
            request: sent.clone(),
            then: then(move |got: &Got<String>| {
                assert_request::<EmitRequest>(value(got), "emit", &sent);
            }),
        }
    }
}

impl EmitResponseCases for Cases {
    fn ok(&self) -> EmitResponseCase {
        EmitResponseCase {
            order: order("go", &[&["go"]]),
            ended: exited(
                0,
                r#"{"outputs":[{"results":[{"files":[{"path":"gen/shop/a.go","content":"package shop\n"}],"warnings":[]}]}]}"#,
            ),
            then: is(EmitResponse {
                outputs: vec![OutputResult {
                    results: vec![result(vec![])],
                }],
            }),
        }
    }
    fn malformed_output(&self) -> EmitResponseCase {
        EmitResponseCase {
            order: order("go", &[&["go"]]),
            ended: exited(0, r#"{"outputs":[]}"#),
            then: None,
        }
    }
}

impl CoverageRequestCases for Cases {
    fn ok(&self) -> CoverageRequestCase {
        let sent = query("go").request;
        CoverageRequestCase {
            request: sent.clone(),
            then: then(move |got: &Got<String>| {
                assert_request::<CoverageRequest>(value(got), "coverage", &sent);
            }),
        }
    }
}

impl CoverageResponseCases for Cases {
    fn ok(&self) -> CoverageResponseCase {
        CoverageResponseCase {
            plugin: plugin("go", &[]),
            ended: exited(
                0,
                r#"{"recognized":true,"files":[{"path":"gen/shop/a_test.go","lines":[{"start":3,"end":5}]}]}"#,
            ),
            then: is(CoverageResponse {
                recognized: true,
                files: vec![CoveredFile {
                    path: "gen/shop/a_test.go".to_string(),
                    lines: vec![LineRange { start: 3, end: 5 }],
                }],
            }),
        }
    }
    fn malformed_output(&self) -> CoverageResponseCase {
        CoverageResponseCase {
            plugin: plugin("go", &[]),
            ended: exited(0, r#"{"recognized":true}"#),
            then: None,
        }
    }
}

impl EmitFindingsCases for Cases {
    fn ok(&self) -> EmitFindingsCase {
        EmitFindingsCase {
            answer: Answer {
                order: order("go", &[&["go", "go-http-server"]]),
                response: EmitResponse {
                    outputs: vec![OutputResult {
                        results: vec![
                            result(vec![warning(Some("GO_REQ1"), "a")]),
                            result(vec![warning(None, "b")]),
                        ],
                    }],
                },
            },
            files: files(),
            then: is(vec![
                diagnostic(Severity::Warning, "GO_REQ1", "a", None, None),
                diagnostic(
                    Severity::Warning,
                    "PLG_REQ4",
                    "go-http-server: b",
                    None,
                    None,
                ),
            ]),
        }
    }
}

impl DistinctCases for Cases {
    fn ok(&self) -> DistinctCase {
        let one = |message: &str| diagnostic(Severity::Error, "A_REQ1", message, None, None);
        DistinctCase {
            earlier: vec![one("b"), one("a"), one("b")],
            later: vec![one("a"), one("c")],
            then: is(vec![one("b"), one("a"), one("c")]),
        }
    }
}

impl EndingExamples for Cases {
    fn answered(&self) -> Ended {
        exited(0, "")
    }
    fn refused(&self) -> Ended {
        exited(2, "")
    }
    fn broken(&self) -> Ended {
        exited(3, "")
    }
}

impl ConsultationExamples for Cases {
    fn rejected(&self) -> Vec<Diagnostic> {
        vec![
            diagnostic(Severity::Warning, "A_REQ1", "w", None, None),
            diagnostic(Severity::Error, "A_REQ2", "e", None, None),
        ]
    }
    fn accepted(&self) -> Vec<Diagnostic> {
        vec![diagnostic(Severity::Warning, "A_REQ1", "w", None, None)]
    }
}

#[test]
fn leaves() {
    run_leaves(&PluginHost, &Cases);
}

#[test]
fn ending() {
    run_ending(&PluginHost, &Cases);
}

#[test]
fn consultation() {
    run_consultation(&PluginHost, &Cases);
}

#[test]
fn breakages() {
    let mut s = Suite::new();
    s.case("理由がなければ、終了コードを含む", || {
        let got = PluginHost.breakage(&exited(3, "")).expect("reason");
        assert!(got.contains('3'), "{got}");
    });
    s.finish();
}
