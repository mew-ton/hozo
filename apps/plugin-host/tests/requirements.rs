//! 要求（`hozo.plugin_host.Requirement`）ごとのテスト。
//!
//! 例外の `reason` の文面は、実装が決めるので、空でないことだけを確かめる。

mod cases;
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
    let sent = order("go", &[&["go", "go-http-server"], &["go"]]);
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

fn assert_refusal(asked: &Asked, code: &str, manifest: &str) {
    let [found] = asked.outcome().diagnostics.as_slice() else {
        panic!("want one, got {:?}", asked.outcome().diagnostics);
    };
    assert_eq!(found.severity, Severity::Error);
    assert_eq!(found.code, code);
    assert_eq!(found.file.as_deref(), Some(manifest));
    assert_eq!(found.range, None);
}
