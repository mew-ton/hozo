//! テスト実行用の [`Suite`] とメソッド差し替え用の [`Fake`]・[`FakeVoid`]（RUST_REQ12・RUST_REQ13・RUSTDESIGN_REQ3）。

use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;

use crate::{Error, Exception};

/// 各ケースの `panic!` を捕捉して失敗ケース名を記録するテストランナー。
#[derive(Debug, Default)]
pub struct Suite {
    ran: usize,
    failed: Vec<String>,
}

impl Suite {
    pub fn new() -> Suite {
        Suite::default()
    }

    /// ケースを実行し、中の `panic!` を失敗として記録する。
    pub fn case(&mut self, name: &str, f: impl FnOnce()) {
        self.ran += 1;
        if panic::catch_unwind(AssertUnwindSafe(f)).is_err() {
            self.failed.push(name.to_string());
        }
    }

    pub fn failed(&self) -> &[String] {
        &self.failed
    }

    pub fn finish(self) {
        if !self.failed.is_empty() {
            panic!("{} of {} cases failed: {}", self.failed.len(), self.ran, self.failed.join(", "));
        }
    }
}

enum Told<R> {
    Returns(R),
    Throws(Rc<dyn Fn() -> Error>),
}

/// 値を返すメソッドのフェイク。戻り値未設定時は `real` を呼び、それもなければ `panic!` する。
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
    pub fn returns(&self, value: R) {
        *self.told.borrow_mut() = Some(Told::Returns(value));
    }

    pub fn throws<E: Exception + Clone>(&self, e: E) {
        *self.told.borrow_mut() = Some(Told::Throws(Rc::new(move || e.clone().into())));
    }

    pub fn calls(&self) -> Vec<A> {
        self.calls.borrow().clone()
    }

    /// 呼び出しを記録し、設定値・`real` の順で返す（いずれもなければ `name` 付きで `panic!`）。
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

/// 値を返さないメソッドのフェイク。未設定時は `real` を呼び、それもなければ `Ok(())` を返す。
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
    pub fn throws<E: Exception + Clone>(&self, e: E) {
        *self.throws.borrow_mut() = Some(Rc::new(move || e.clone().into()));
    }

    pub fn calls(&self) -> Vec<A> {
        self.calls.borrow().clone()
    }

    /// 呼び出しを記録し、設定例外・`real`・`Ok(())` の順で返す（`name` は [`Fake::call`] と署名を揃えるため）。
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
