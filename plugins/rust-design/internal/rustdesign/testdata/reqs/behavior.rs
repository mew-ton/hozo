//! 入力 reqs の出力を動かすテスト（plugins/rust-design の要求のテスト（requirements_test.go の behave）が、基底 rust の出力と rust-design の
//! 出力を組んだクレートの tests/ に置く）。人が書く。確かめること（plugins/rust-design/spec/rust-design.hozo の Requirement.RUSTDESIGN_REQ3）:
//!
//! - 口を満たす型を run_requirements に渡せば、要求ごとの入れ物が、分類の順、その中は宣言順に、一度ずつ呼ばれ、どれも通れば、run_requirements は返る。
//! - 入れ物の中に、ケースを t.case でいくつでも書ける。中のケースが一つでも落ちれば、その要求のケースが落ち、中の残りのケースも走る。
//! - 入れ物が、ケースを書かずに panic! しても、その要求のケースが落ちる。
//! - 落ちた要求があっても、ほかの要求の入れ物は、続けて走る。run_requirements は、落ちた要求の名前（<分類の FQN>.<ケース>）を並べて panic! する。

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};

use hozo_runtime::testing::Suite;
use rusttest_crate::app::rust_design::{run_requirements, Requirements};

/// Log は、入れ物を満たす型。呼ばれた入れ物と、入れ物の中のケースを、呼ばれた順に覚える。fail に名前のある入れ物は、落ちる。
struct Log {
    calls: RefCell<Vec<String>>,
    fail: &'static [&'static str],
}

impl Log {
    fn new(fail: &'static [&'static str]) -> Log {
        Log { calls: RefCell::new(Vec::new()), fail }
    }

    /// visit は、入れ物 name を覚え、中に、ケースを二つ書く。name が fail にあれば、一つ目のケースを落とす。
    fn visit(&self, name: &str, t: &mut Suite) {
        self.calls.borrow_mut().push(name.to_string());
        let failing = self.fail.contains(&name);
        t.case("first", || {
            self.calls.borrow_mut().push(format!("{name}/first"));
            assert!(!failing, "{name} の first が落ちる");
        });
        t.case("second", || {
            self.calls.borrow_mut().push(format!("{name}/second"));
        });
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl Requirements for Log {
    fn r1(&self, t: &mut Suite) {
        self.visit("r1", t);
    }
    fn r2(&self, t: &mut Suite) {
        self.visit("r2", t);
    }
    fn r3(&self, t: &mut Suite) {
        self.visit("r3", t);
    }
    fn move_(&self, t: &mut Suite) {
        self.visit("move_", t);
    }
    fn x1(&self, t: &mut Suite) {
        self.visit("x1", t);
    }
    fn union_json(&self, t: &mut Suite) {
        self.visit("union_json", t);
    }
}

/// panic の値の文面。
fn message(err: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = err.downcast_ref::<String>() {
        return s.clone();
    }
    if let Some(s) = err.downcast_ref::<&str>() {
        return (*s).to_string();
    }
    String::new()
}

fn all_calls() -> Vec<String> {
    let mut want = Vec::new();
    for name in ["r1", "r2", "r3", "move_", "x1", "union_json"] {
        want.push(name.to_string());
        want.push(format!("{name}/first"));
        want.push(format!("{name}/second"));
    }
    want
}

#[test]
fn test_all_pass() {
    let log = Log::new(&[]);
    run_requirements(&log);
    assert_eq!(log.calls(), all_calls());
}

#[test]
fn test_inner_case_fails() {
    let log = Log::new(&["r2", "x1"]);
    let err = catch_unwind(AssertUnwindSafe(|| run_requirements(&log))).expect_err("落ちた要求があるのに、run_requirements が返った");
    assert_eq!(message(err.as_ref()), "2 of 6 cases failed: design.Req.R2, design.Extra.X1");
    assert_eq!(log.calls(), all_calls());
}

/// Bare は、ケースを書かずに、入れ物 r3 で panic! する型。
struct Bare {
    calls: RefCell<Vec<&'static str>>,
}

impl Requirements for Bare {
    fn r1(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("r1");
    }
    fn r2(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("r2");
    }
    fn r3(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("r3");
        panic!("r3 が落ちる");
    }
    fn move_(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("move_");
    }
    fn x1(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("x1");
    }
    fn union_json(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("union_json");
    }
}

#[test]
fn test_container_panics() {
    let bare = Bare { calls: RefCell::new(Vec::new()) };
    let err = catch_unwind(AssertUnwindSafe(|| run_requirements(&bare))).expect_err("落ちた要求があるのに、run_requirements が返った");
    assert_eq!(message(err.as_ref()), "1 of 6 cases failed: design.Req.r3");
    assert_eq!(*bare.calls.borrow(), ["r1", "r2", "r3", "move_", "x1", "union_json"]);
}

/// Tools は、単位 tools の口（design.Extra だけ）を満たす型。
struct Tools {
    calls: RefCell<Vec<&'static str>>,
}

impl rusttest_crate::tools::rust_design::Requirements for Tools {
    fn x1(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("x1");
    }
    fn union_json(&self, _t: &mut Suite) {
        self.calls.borrow_mut().push("union_json");
    }
}

#[test]
fn test_other_unit() {
    let tools = Tools { calls: RefCell::new(Vec::new()) };
    rusttest_crate::tools::rust_design::run_requirements(&tools);
    assert_eq!(*tools.calls.borrow(), ["x1", "union_json"]);
}
