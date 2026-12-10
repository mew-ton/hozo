//! 入力 flows の出力を動かすテスト（plugins/rust-design の要求のテスト（requirements_test.go の behave）が、基底 rust の出力と rust-design の
//! 出力を組んだクレートの tests/ に置く）。人が書く。確かめること（plugins/rust-design/spec/rust-design.hozo の Requirement.RUSTDESIGN_REQ10 と、
//! 約束 prd.contracts.FlowTests.Run）:
//!
//! - 口を満たす型を run_flows に渡せば、フローごとに、given、フロー（配線が、操作の op を呼ぶ）、then の順に、宣言順で一度ずつ呼ばれ、
//!   どれも通れば、run_flows は返る。then は、フローが返した値を受け取る。given と then は、None なら呼ばれない。
//! - given が Err を返せば、そのフローのケースが落ち、フローも then も呼ばれない。フローが Err を返せば、そのケースが落ち、then は呼ばれない。
//!   落ちたケースがあっても、ほかのフローのケースは、続けて走り、run_flows は、落ちたフローの FQN を並べて panic! する。
//! - ops は、すべてのフローで使う: フローの間で、操作の op の実装の状態は、引き継がれる。

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use rusttest_crate::act::Receipt;
use rusttest_crate::flows::rust_design::{
    run_flows, BranchFlowCase, CheckoutFlowCase, FlowCases, LookupFlowCase, PingFlowCase, RenameFlowCase,
};
use rusttest_crate::flows::{ActOps, Impl};

/// Fail は、にせものが返す、仕様の例外でない失敗。
#[derive(Debug)]
struct Fail(&'static str);

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Fail {}

/// Log は、呼ばれたこと（操作の op、given、then）を、呼ばれた順に覚える。
type Log = Rc<RefCell<Vec<String>>>;

fn push(log: &Log, entry: String) {
    log.borrow_mut().push(entry);
}

/// Act は、操作の op（名前空間 act）の実装。呼ばれた op を log に覚える。bought は、buy が呼ばれた回数で、フローの間で引き継がれる。
/// fail_buy なら、buy が Err を返す。
struct Act {
    log: Log,
    bought: RefCell<i64>,
    fail_buy: bool,
}

impl ActOps for Act {
    fn buy(&self, item: &String, count: &i64) -> Result<Receipt, hozo_runtime::Error> {
        push(&self.log, format!("buy {item} {count}"));
        if self.fail_buy {
            return Err(hozo_runtime::Error::other(Fail("buy fails")));
        }
        *self.bought.borrow_mut() += 1;
        Ok(Receipt { item: item.clone(), count: *count + *self.bought.borrow() })
    }
    fn touch(&self) -> Result<(), hozo_runtime::Error> {
        push(&self.log, "touch".to_string());
        Ok(())
    }
    fn echo(&self, a: &String, b: &String) -> Result<String, hozo_runtime::Error> {
        push(&self.log, format!("echo {a} {b}"));
        Ok(format!("{a}+{b}"))
    }
    fn find(&self, name: &String) -> Result<Option<String>, hozo_runtime::Error> {
        push(&self.log, format!("find {name}"));
        Ok(None)
    }
    fn note(&self, text: &String) -> Result<(), hozo_runtime::Error> {
        push(&self.log, format!("note {text}"));
        Ok(())
    }
}

/// Cases は、フローのケース。given と then は、log に覚える。fail_given にあるフローの given は、Err を返す。steps が false なら、given と then は None。
struct Cases {
    log: Log,
    fail_given: &'static [&'static str],
    steps: bool,
}

impl Cases {
    fn given(&self, flow: &'static str) -> Option<Box<dyn Fn() -> Result<(), hozo_runtime::Error>>> {
        if !self.steps {
            return None;
        }
        let log = self.log.clone();
        let fail = self.fail_given.contains(&flow);
        Some(Box::new(move || {
            push(&log, format!("given {flow}"));
            if fail {
                return Err(hozo_runtime::Error::other(Fail("given fails")));
            }
            Ok(())
        }))
    }

    fn then<T: std::fmt::Debug + 'static>(&self, flow: &'static str) -> Option<Box<dyn Fn(&T)>> {
        if !self.steps {
            return None;
        }
        let log = self.log.clone();
        Some(Box::new(move |got: &T| push(&log, format!("then {flow} {got:?}"))))
    }

    fn then_void(&self, flow: &'static str) -> Option<Box<dyn Fn()>> {
        if !self.steps {
            return None;
        }
        let log = self.log.clone();
        Some(Box::new(move || push(&log, format!("then {flow}"))))
    }
}

impl FlowCases for Cases {
    fn checkout(&self) -> CheckoutFlowCase {
        let log = self.log.clone();
        CheckoutFlowCase {
            item: "pen".to_string(),
            count: 2,
            given: self.given("checkout"),
            then: if self.steps {
                Some(Box::new(move |got: &Receipt| push(&log, format!("then checkout {} {}", got.item, got.count))))
            } else {
                None
            },
        }
    }
    fn ping(&self) -> PingFlowCase {
        PingFlowCase { given: self.given("ping"), then: self.then_void("ping") }
    }
    fn rename(&self) -> RenameFlowCase {
        RenameFlowCase { given_: "a".to_string(), then_: "b".to_string(), given: self.given("rename"), then: self.then("rename") }
    }
    fn branch(&self) -> BranchFlowCase {
        BranchFlowCase {
            name: "n".to_string(),
            items: vec!["i1".to_string(), "i2".to_string()],
            given: self.given("branch"),
            then: self.then("branch"),
        }
    }
    fn lookup(&self) -> LookupFlowCase {
        LookupFlowCase { name: None, given: self.given("lookup"), then: self.then("lookup") }
    }
}

/// run は、Act と Cases を組んで run_flows を走らせ、log と、run_flows が panic! したならその文面を返す。
fn run(fail_buy: bool, fail_given: &'static [&'static str], steps: bool) -> (Vec<String>, Option<String>) {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let ops = Impl::new(Rc::new(Act { log: log.clone(), bought: RefCell::new(0), fail_buy }));
    let cases = Cases { log: log.clone(), fail_given, steps };
    let result = catch_unwind(AssertUnwindSafe(|| run_flows(&ops, &cases)));
    let got = log.borrow().clone();
    (got, result.err().map(|err| message(&*err)))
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

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn test_all_pass() {
    let (log, panicked) = run(false, &[], true);
    assert_eq!(panicked, None);
    assert_eq!(
        log,
        strings(&[
            "given checkout",
            "touch",
            "buy pen 2",
            "then checkout pen 3",
            "given ping",
            "touch",
            "then ping",
            "given rename",
            "echo a b",
            "then rename \"a+b\"",
            "given branch",
            "find n",
            "note i1",
            "note i2",
            "touch",
            "note n",
            "echo n n",
            "then branch \"n+n\"",
            "given lookup",
            "find x",
            "then lookup None",
        ])
    );
}

#[test]
fn test_no_steps() {
    let (log, panicked) = run(false, &[], false);
    assert_eq!(panicked, None);
    assert_eq!(
        log,
        strings(&["touch", "buy pen 2", "touch", "echo a b", "find n", "note i1", "note i2", "touch", "note n", "echo n n", "find x"])
    );
}

#[test]
fn test_given_fails() {
    let (log, panicked) = run(false, &["ping", "lookup"], true);
    assert_eq!(panicked.as_deref(), Some("2 of 5 cases failed: flows.ping, flows.lookup"));
    assert!(log.contains(&"given ping".to_string()));
    assert!(!log.contains(&"then ping".to_string()));
    assert!(!log.contains(&"find x".to_string()));
    assert!(log.contains(&"then branch \"n+n\"".to_string()));
}

#[test]
fn test_flow_fails() {
    let (log, panicked) = run(true, &[], true);
    assert_eq!(panicked.as_deref(), Some("1 of 5 cases failed: flows.checkout"));
    assert!(log.contains(&"buy pen 2".to_string()));
    assert!(!log.iter().any(|entry| entry.starts_with("then checkout")));
    assert!(log.contains(&"then lookup None".to_string()));
}

#[test]
fn test_state_is_shared() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let ops = Impl::new(Rc::new(Act { log: log.clone(), bought: RefCell::new(0), fail_buy: false }));
    let cases = Cases { log: log.clone(), fail_given: &[], steps: true };
    run_flows(&ops, &cases);
    run_flows(&ops, &cases);
    assert!(log.borrow().contains(&"then checkout pen 3".to_string()));
    assert!(log.borrow().contains(&"then checkout pen 4".to_string()));
}

/// solo は、要求の分類を並べない単位の口: FlowCases と run_flows だけがある。
#[test]
fn test_solo() {
    use rusttest_crate::solo::rust_design::{run_flows as run_solo, FlowCases as SoloCases, OnceFlowCase};

    struct Solo(Log);
    impl SoloCases for Solo {
        fn once(&self) -> OnceFlowCase {
            let log = self.0.clone();
            OnceFlowCase { given: None, then: Some(Box::new(move || push(&log, "then once".to_string()))) }
        }
    }
    struct Touch(Log);
    impl rusttest_crate::solo::ActOps for Touch {
        fn touch(&self) -> Result<(), hozo_runtime::Error> {
            push(&self.0, "touch".to_string());
            Ok(())
        }
    }
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let ops = rusttest_crate::solo::Impl::new(Rc::new(Touch(log.clone())));
    run_solo(&ops, &Solo(log.clone()));
    assert_eq!(*log.borrow(), strings(&["touch", "then once"]));
}
