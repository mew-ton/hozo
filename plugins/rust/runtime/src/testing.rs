//! テストのためのもの: 基底 `rust` のテストのモジュール（`testkit`）と、相乗り `rust-design` の出力と、人が書く要求の入れ物（`plugins/rust-design/spec/rust-design.hozo` の `Requirement.RUSTDESIGN_REQ3`）が使う、ケースを走らせる [`Suite`] と、にせもの [`Fake`]、[`FakeVoid`]。
//!
//! 生成したコードが書く形の持ち主は、`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12`（単体テストの口）と
//! `Requirement.RUST_REQ13`（テストのにせもの）。このモジュールは、その形を、実装する。
//!
//! - [`Suite`]: ケースを一つずつ走らせ、`panic!` を受け止めて、失敗したケースの名前を覚える（決定 RUST_ADR74）。
//! - [`Fake`]、[`FakeVoid`]: 口のメソッド一つの、にせもの。呼ばれた引数をタプルで覚え、言われた値か例外を返す（決定 RUST_ADR76）。

use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;

use crate::{Error, Exception};

/// Suite は、走らせる関数一つの、ケースの並び。ケースの中の `panic!` を受け止め、失敗したケースの名前を、走らせた順に覚える。
#[derive(Debug, Default)]
pub struct Suite {
    ran: usize,
    failed: Vec<String>,
}

impl Suite {
    /// new は、空の Suite を作る。
    pub fn new() -> Suite {
        Suite::default()
    }

    /// case は、ケース name を走らせる: f を呼び、その中の `panic!` を、失敗として覚える（`panic!` の文面は、Rust の標準の出力に出る）。
    pub fn case(&mut self, name: &str, f: impl FnOnce()) {
        self.ran += 1;
        if panic::catch_unwind(AssertUnwindSafe(f)).is_err() {
            self.failed.push(name.to_string());
        }
    }

    /// failed は、ここまでに失敗したケースの名前（走らせた順）。
    pub fn failed(&self) -> &[String] {
        &self.failed
    }

    /// finish は、失敗したケースがあれば、その名前を並べて `panic!` する。
    pub fn finish(self) {
        if !self.failed.is_empty() {
            panic!("{} of {} cases failed: {}", self.failed.len(), self.ran, self.failed.join(", "));
        }
    }
}

/// 言われたこと: 返す値か、投げる例外（呼ばれるたびに作る）。
enum Told<R> {
    Returns(R),
    Throws(Rc<dyn Fn() -> Error>),
}

/// Fake は、値を返すメソッド一つの、にせもの。A は、呼ばれた引数のタプル、R は、返す値の型。
///
/// 言われていなければ、本物（[`Fake::call`] の `real`）を呼ぶ。本物もなければ、`panic!` する（値を作れない）。
pub struct Fake<A, R> {
    calls: RefCell<Vec<A>>,
    told: RefCell<Option<Told<R>>>,
}

impl<A, R> Default for Fake<A, R> {
    fn default() -> Self {
        Fake {
            calls: RefCell::new(Vec::new()),
            told: RefCell::new(None),
        }
    }
}

impl<A: Clone, R: Clone> Fake<A, R> {
    /// returns は、これからの呼び出しが、value を返すようにする。
    pub fn returns(&self, value: R) {
        *self.told.borrow_mut() = Some(Told::Returns(value));
    }

    /// throws は、これからの呼び出しが、例外 e を返すようにする。
    pub fn throws<E: Exception + Clone>(&self, e: E) {
        *self.told.borrow_mut() = Some(Told::Throws(Rc::new(move || e.clone().into())));
    }

    /// calls は、ここまでに呼ばれた引数（呼ばれた順）。
    pub fn calls(&self) -> Vec<A> {
        self.calls.borrow().clone()
    }

    /// call は、生成したにせものの、メソッドの本体が呼ぶ: 引数を覚え、言われたものを返す。言われていなければ、real を呼ぶ。real も
    /// なければ、name（`<にせものの型>.<フィールド>`）を言って、`panic!` する。
    pub fn call(&self, name: &str, args: A, real: Option<&dyn Fn() -> Result<R, Error>>) -> Result<R, Error> {
        self.calls.borrow_mut().push(args);
        match &*self.told.borrow() {
            Some(Told::Returns(value)) => return Ok(value.clone()),
            Some(Told::Throws(make)) => return Err(make()),
            None => {}
        }
        match real {
            Some(real) => real(),
            None => panic!("fake {} was called, but was not told what to return (returns or throws)", name),
        }
    }
}

/// FakeVoid は、値を返さないメソッド一つの、にせもの。A は、呼ばれた引数のタプル。
///
/// 言われていなければ、本物（[`FakeVoid::call`] の `real`）を呼ぶ。本物もなければ、`Ok(())` を返す。
pub struct FakeVoid<A> {
    calls: RefCell<Vec<A>>,
    throws: RefCell<Option<Rc<dyn Fn() -> Error>>>,
}

impl<A> Default for FakeVoid<A> {
    fn default() -> Self {
        FakeVoid {
            calls: RefCell::new(Vec::new()),
            throws: RefCell::new(None),
        }
    }
}

impl<A: Clone> FakeVoid<A> {
    /// throws は、これからの呼び出しが、例外 e を返すようにする。
    pub fn throws<E: Exception + Clone>(&self, e: E) {
        *self.throws.borrow_mut() = Some(Rc::new(move || e.clone().into()));
    }

    /// calls は、ここまでに呼ばれた引数（呼ばれた順）。
    pub fn calls(&self) -> Vec<A> {
        self.calls.borrow().clone()
    }

    /// call は、生成したにせものの、メソッドの本体が呼ぶ: 引数を覚え、言われた例外を返す。言われていなければ、real を呼ぶ。real も
    /// なければ、`Ok(())`。name は、[`Fake::call`] と形をそろえるためのもので、使わない。
    pub fn call(&self, name: &str, args: A, real: Option<&dyn Fn() -> Result<(), Error>>) -> Result<(), Error> {
        let _ = name;
        self.calls.borrow_mut().push(args);
        if let Some(make) = &*self.throws.borrow() {
            return Err(make());
        }
        match real {
            Some(real) => real(),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct Busy;

    impl Exception for Busy {
        fn fqn(&self) -> &'static str {
            "t.Busy"
        }
    }

    #[test]
    fn a_suite_runs_every_case_and_reports_the_failed_ones() {
        let mut s = Suite::new();
        let mut ran = Vec::new();
        s.case("a/OK", || ran.push("a"));
        s.case("a/Busy", || panic!("no"));
        s.case("b/OK", || ran.push("b"));
        assert_eq!(ran, vec!["a", "b"]);
        assert_eq!(s.failed(), ["a/Busy".to_string()]);
        let msg = panic::catch_unwind(AssertUnwindSafe(|| s.finish())).unwrap_err();
        assert_eq!(msg.downcast_ref::<String>().unwrap(), "1 of 3 cases failed: a/Busy");
    }

    #[test]
    fn a_suite_without_failures_finishes() {
        let mut s = Suite::new();
        s.case("a/OK", || {});
        s.finish();
    }

    #[test]
    fn a_fake_records_its_arguments_and_returns_what_it_was_told() {
        let f: Fake<(String, i64), i64> = Fake::default();
        f.returns(3);
        assert_eq!(f.call("F.m", ("a".to_string(), 1), None).unwrap(), 3);
        f.throws(Busy);
        let err = f.call("F.m", ("b".to_string(), 2), None).unwrap_err();
        assert!(err.downcast_ref::<Busy>().is_some());
        assert_eq!(f.calls(), vec![("a".to_string(), 1), ("b".to_string(), 2)]);
    }

    #[test]
    fn a_fake_not_told_calls_the_real_one_or_panics() {
        let f: Fake<(), i64> = Fake::default();
        assert_eq!(f.call("F.m", (), Some(&|| Ok(7))).unwrap(), 7);
        let msg = panic::catch_unwind(AssertUnwindSafe(|| f.call("F.m", (), None))).unwrap_err();
        assert_eq!(
            msg.downcast_ref::<String>().unwrap(),
            "fake F.m was called, but was not told what to return (returns or throws)"
        );
    }

    #[test]
    fn a_void_fake_not_told_calls_the_real_one_or_does_nothing() {
        let f: FakeVoid<(i64,)> = FakeVoid::default();
        assert!(f.call("F.m", (1,), None).is_ok());
        let called = std::cell::Cell::new(false);
        assert!(f
            .call(
                "F.m",
                (2,),
                Some(&|| {
                    called.set(true);
                    Ok(())
                })
            )
            .is_ok());
        assert!(called.get());
        f.throws(Busy);
        assert!(f.call("F.m", (3,), None).unwrap_err().downcast_ref::<Busy>().is_some());
        assert_eq!(f.calls(), vec![(1,), (2,), (3,)]);
    }
}
