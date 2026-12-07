//! 入力 testkit の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 人が書く中身（葉、分類の述語、継ぎ目）と、テストのケースを、生成したテストのモジュール app::testkit の口に渡し、走らせる関数で走らせる。
//! にせもの（Fakes と new_ops）で、配線を、本物のまま動かす。

use std::convert::Infallible;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;

use hozo_runtime::Error;
use rusttest_crate::app::testkit::{
    self, BandExamples, BuyCall, CheckPasswordCase, CheckPasswordCases, FetchCall, FetchCase, FetchCases, FindCase, FindCases, LeafCases,
    PickCase, PickCases, PickedExamples, PingCase, PingCases, PriceCase, PriceCases, SeamCases, SentCall, ShelfExamples, TQuietCase,
    TQuietCases, TSteadyCase, TSteadyCases, TTracedCase, TTracedCases,
};
use rusttest_crate::app::{Band, BandCases, Busy, InvalidCredentials, Item, Leaves, Password, PickedCases, Seams, ShelfCases};
use rusttest_crate::t;

fn item(id: &str, price: i64) -> Item {
    Item { id: id.to_string(), price }
}

// ---- 人が書く中身

/// MyLeaves は、葉の中身。broken が真なら、price が、言われた値を返さない（走らせる関数が、失敗を数えることを見る）。
#[derive(Default)]
struct MyLeaves {
    broken: bool,
}

impl Leaves for MyLeaves {
    fn check_password(&self, name: &String, password: &Password) -> Result<(), Error> {
        match (name.as_str(), password.0.as_str()) {
            (_, "secret") => Ok(()),
            ("busy", _) => Err(Busy {}.into()),
            ("tired", _) => Err(t::Busy {}.into()),
            _ => Err(InvalidCredentials {}.into()),
        }
    }

    fn price(&self, item: &Item, then: &i64) -> Result<i64, Error> {
        if self.broken {
            return Err(t::Late {}.into());
        }
        Ok(item.price + then)
    }

    fn pick(&self, id: &String) -> Result<Item, Error> {
        Ok(item(id, 10))
    }

    fn find(&self, id: &String) -> Result<Item, Error> {
        Ok(item(id, 5))
    }

    fn fetch(&self, id: &String) -> Result<Option<Item>, Error> {
        if id == "down" {
            return Err(t::Down { reason: "cable".to_string() }.into());
        }
        Ok(Some(item(id, 1)))
    }

    fn ping(&self, host: &String) -> Result<(), Error> {
        if host == "cut" {
            return Err(t::Cut {}.into());
        }
        Ok(())
    }
}

/// MyBand は、値段の帯の述語: 100 未満なら Cheap。
struct MyBand;

impl BandCases for MyBand {
    fn cheap(&self, v: &Item) -> Result<bool, Error> {
        Ok(v.price < 100)
    }

    fn dear(&self, v: &Item) -> Result<bool, Error> {
        Ok(v.price >= 100)
    }
}

/// MyShelf は、棚の述語: 値段が 0 なら Sold。
struct MyShelf;

impl ShelfCases for MyShelf {
    fn kept(&self, v: &Option<Item>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|i| i.price > 0))
    }

    fn sold(&self, v: &Option<Item>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|i| i.price == 0))
    }
}

/// MyPicked は、選んだ品物の新しさの述語: 識別子が new で始まれば Fresh。
struct MyPicked;

impl PickedCases for MyPicked {
    fn fresh(&self, v: &Item) -> Result<bool, Error> {
        Ok(v.id.starts_with("new"))
    }

    fn stale(&self, v: &Item) -> Result<bool, Error> {
        Ok(!v.id.starts_with("new"))
    }
}

/// Mode は、継ぎ目 t.traced と t.steady が、どの結果になるか。
#[derive(Clone, Copy)]
enum Mode {
    Ok,
    Busy,
    Late,
}

/// Trace は、継ぎ目の中身。t.traced: Busy は中身を呼ばずに t.Busy、Late は中身を呼んでから t.Late。t.steady: Late なら t.Late、
/// そうでなければ、中身の t.Down を受けて None。t.quiet: 中身の t.Cut を受けて、何もなかったことにする。
struct Trace {
    mode: Mode,
}

impl Trace {
    fn traced<T>(&self, body: impl Fn() -> Result<T, Error>) -> Result<T, Error> {
        match self.mode {
            Mode::Busy => Err(t::Busy {}.into()),
            Mode::Late => {
                body()?;
                Err(t::Late {}.into())
            }
            Mode::Ok => body(),
        }
    }
}

impl Seams for Trace {
    fn fetch_t_steady(&self, id: &String, body: &dyn Fn(&String) -> Result<Option<Item>, Error>) -> Result<Option<Item>, Error> {
        if let Mode::Late = self.mode {
            return Err(t::Late {}.into());
        }
        match body(id) {
            Err(err) if err.downcast_ref::<t::Down>().is_some() => Ok(None),
            other => other,
        }
    }

    fn refuse_t_traced(&self, body: &dyn Fn() -> Result<Infallible, Error>) -> Result<Infallible, Error> {
        self.traced(body)
    }

    fn buy_t_traced(
        &self,
        name: &String,
        password: &Password,
        id: &String,
        body: &dyn Fn(&String, &Password, &String) -> Result<Option<Item>, Error>,
    ) -> Result<Option<Item>, Error> {
        self.traced(|| body(name, password, id))
    }

    fn sent_t_traced(&self, body: &dyn Fn() -> Result<i64, Error>) -> Result<i64, Error> {
        self.traced(body)
    }

    fn rest_t_quiet(&self, body: &dyn Fn() -> Result<(), Error>) -> Result<(), Error> {
        match body() {
            Err(err) if err.downcast_ref::<t::Cut>().is_some() => Ok(()),
            other => other,
        }
    }
}

// ---- テストのケース

struct Cases;

impl CheckPasswordCases for Cases {
    fn ok(&self) -> CheckPasswordCase {
        CheckPasswordCase { name: "ann".to_string(), password: Password("secret".to_string()), then: None }
    }

    fn invalid_credentials(&self) -> CheckPasswordCase {
        CheckPasswordCase { name: "ann".to_string(), password: Password("wrong".to_string()), then: None }
    }

    fn app_busy(&self) -> CheckPasswordCase {
        CheckPasswordCase { name: "busy".to_string(), password: Password("wrong".to_string()), then: None }
    }

    fn t_busy(&self) -> CheckPasswordCase {
        CheckPasswordCase { name: "tired".to_string(), password: Password("wrong".to_string()), then: None }
    }
}

impl PriceCases for Cases {
    fn ok(&self) -> PriceCase {
        PriceCase {
            item: item("a", 3),
            then_: 4,
            then: Some(Box::new(|got| assert_eq!(*got.as_ref().unwrap(), 7))),
        }
    }
}

impl PickCases for Cases {
    fn ok(&self) -> PickCase {
        PickCase { id: "a".to_string(), then: None }
    }
}

impl FindCases for Cases {
    fn ok(&self) -> FindCase {
        FindCase { id: "a".to_string(), then: None }
    }
}

impl FetchCases for Cases {
    fn ok(&self) -> FetchCase {
        FetchCase { id: "a".to_string(), then: Some(Box::new(|got| assert_eq!(got.as_ref().unwrap(), &Some(item("a", 1))))) }
    }

    fn down(&self) -> FetchCase {
        FetchCase { id: "down".to_string(), then: None }
    }
}

impl PingCases for Cases {
    fn ok(&self) -> PingCase {
        PingCase { host: "home".to_string(), then: None }
    }

    fn cut(&self) -> PingCase {
        PingCase { host: "cut".to_string(), then: None }
    }
}

/// Leaves は、LeafCases の実装。
struct LeafCasesImpl;

impl LeafCases for LeafCasesImpl {
    fn check_password(&self) -> &dyn CheckPasswordCases {
        &Cases
    }
    fn price(&self) -> &dyn PriceCases {
        &Cases
    }
    fn pick(&self) -> &dyn PickCases {
        &Cases
    }
    fn find(&self) -> &dyn FindCases {
        &Cases
    }
    fn fetch(&self) -> &dyn FetchCases {
        &Cases
    }
    fn ping(&self) -> &dyn PingCases {
        &Cases
    }
}

struct Examples;

impl BandExamples for Examples {
    fn cheap(&self) -> Item {
        item("a", 1)
    }
    fn dear(&self) -> Item {
        item("a", 500)
    }
}

impl ShelfExamples for Examples {
    fn kept(&self) -> Option<Item> {
        Some(item("a", 1))
    }
    fn sold(&self) -> Option<Item> {
        Some(item("a", 0))
    }
}

impl PickedExamples for Examples {
    fn fresh(&self) -> Item {
        item("new-1", 1)
    }
    fn stale(&self) -> Item {
        item("old-1", 1)
    }
}

fn trace(mode: Mode) -> Rc<dyn Seams> {
    Rc::new(Trace { mode })
}

impl TSteadyCases for Cases {
    fn ok(&self) -> TSteadyCase {
        TSteadyCase { seams: trace(Mode::Ok) }
    }
    fn late(&self) -> TSteadyCase {
        TSteadyCase { seams: trace(Mode::Late) }
    }
}

impl TQuietCases for Cases {
    fn ok(&self) -> TQuietCase {
        TQuietCase { seams: trace(Mode::Ok) }
    }
}

impl TTracedCases for Cases {
    fn ok(&self) -> TTracedCase {
        TTracedCase { seams: trace(Mode::Ok) }
    }
    fn busy(&self) -> TTracedCase {
        TTracedCase { seams: trace(Mode::Busy) }
    }
    fn late(&self) -> TTracedCase {
        TTracedCase { seams: trace(Mode::Late) }
    }
}

impl SeamCases for Cases {
    fn t_steady(&self) -> &dyn TSteadyCases {
        &Cases
    }
    fn t_traced(&self) -> &dyn TTracedCases {
        &Cases
    }
    fn t_quiet(&self) -> &dyn TQuietCases {
        &Cases
    }
    fn fetch_call(&self) -> FetchCall {
        FetchCall { id: "a".to_string(), returns: Some(item("a", 1)) }
    }
    fn buy_call(&self) -> BuyCall {
        BuyCall { name: "ann".to_string(), password: Password("secret".to_string()), id: "a".to_string(), returns: None }
    }
    fn sent_call(&self) -> SentCall {
        SentCall { returns: 3 }
    }
    fn caught_t_down(&self) -> t::Down {
        t::Down { reason: "cable".to_string() }
    }
}

/// panic_message は、f が panic した文面。panic しなければ None。
fn panic_message(f: impl FnOnce()) -> Option<String> {
    let err = panic::catch_unwind(AssertUnwindSafe(f)).err()?;
    err.downcast_ref::<String>().cloned().or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
}

// ---- 走らせる関数（Requirement.RUST_REQ12）

#[test]
fn run_leaves_passes_for_leaves_that_keep_their_cases() {
    testkit::run_leaves(&MyLeaves::default(), &MyBand, &MyShelf, &LeafCasesImpl);
}

#[test]
fn run_leaves_counts_the_failed_cases() {
    // price が、言われた値を返さない: 正常のケースが落ち、名前が、走らせた順に並ぶ
    let msg = panic_message(|| testkit::run_leaves(&MyLeaves { broken: true }, &MyBand, &MyShelf, &LeafCasesImpl)).expect("run_leaves did not fail");
    assert_eq!(msg, "1 of 11 cases failed: app.price/OK");
}

#[test]
fn run_leaves_checks_the_case_of_a_refined_return() {
    // 述語が、葉の返した値を Dear と言えば、pick（Item on Band.Cheap）の正常のケースが落ちる
    struct AllDear;
    impl BandCases for AllDear {
        fn cheap(&self, _: &Item) -> Result<bool, Error> {
            Ok(false)
        }
        fn dear(&self, _: &Item) -> Result<bool, Error> {
            Ok(true)
        }
    }
    let msg = panic_message(|| testkit::run_leaves(&MyLeaves::default(), &AllDear, &MyShelf, &LeafCasesImpl)).expect("run_leaves did not fail");
    assert_eq!(msg, "1 of 11 cases failed: app.pick/OK");
}

#[test]
fn run_classify_passes_for_examples_of_each_case() {
    testkit::run_band(&MyBand, &Examples);
    testkit::run_shelf(&MyShelf, &Examples);
    testkit::run_picked(&MyPicked, &Examples);
}

#[test]
fn run_seams_passes_for_seams_that_keep_the_declaration() {
    testkit::run_seams(&Cases);
}

#[test]
fn run_seams_fails_a_seam_that_calls_the_body_when_it_prevents_effects() {
    // t.traced の Busy のケースに、Late の継ぎ目（中身を呼ぶ）を渡すと、prevents effects の確かめと、例外の確かめで落ちる
    struct Wrong;
    impl TTracedCases for Wrong {
        fn ok(&self) -> TTracedCase {
            TTracedCase { seams: trace(Mode::Ok) }
        }
        fn busy(&self) -> TTracedCase {
            TTracedCase { seams: trace(Mode::Late) }
        }
        fn late(&self) -> TTracedCase {
            TTracedCase { seams: trace(Mode::Late) }
        }
    }
    struct WrongCases;
    impl SeamCases for WrongCases {
        fn t_steady(&self) -> &dyn TSteadyCases {
            &Cases
        }
        fn t_traced(&self) -> &dyn TTracedCases {
            &Wrong
        }
        fn t_quiet(&self) -> &dyn TQuietCases {
            &Cases
        }
        fn fetch_call(&self) -> FetchCall {
            Cases.fetch_call()
        }
        fn buy_call(&self) -> BuyCall {
            Cases.buy_call()
        }
        fn sent_call(&self) -> SentCall {
            Cases.sent_call()
        }
        fn caught_t_down(&self) -> t::Down {
            Cases.caught_t_down()
        }
    }
    let msg = panic_message(|| testkit::run_seams(&WrongCases)).expect("run_seams did not fail");
    assert_eq!(msg, "2 of 11 cases failed: app.buy@t.traced/Busy, app.sent@t.traced/Busy");
}

// ---- にせもの（Requirement.RUST_REQ13）

#[test]
fn new_ops_runs_the_real_wiring_on_the_fakes_and_records_the_calls() {
    let f = testkit::Fakes::default();
    f.items.item_by_id.returns(Some(item("a", 10)));
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves::default()), Rc::new(MyBand));
    let got = ops.buy(&"ann".to_string(), &Password("secret".to_string()), &"a".to_string()).unwrap();
    assert_eq!(got, Some(item("a", 10)));
    // 言われていない葉は、本物を呼び、呼ばれた引数を覚える
    assert_eq!(f.leaves.check_password.calls(), vec![("ann".to_string(), Password("secret".to_string()))]);
    assert_eq!(f.leaves.pick.calls(), vec![("a".to_string(),)]);
    // 状態の単位と、別の名前空間の op は、にせもの: 呼ばれた引数を覚える
    assert_eq!(f.items.add_item.calls(), vec![(item("a", 10),)]);
    assert_eq!(f.mail.send.calls(), vec![("ann".to_string(),)]);
    assert_eq!(f.items.item_by_id.calls(), vec![("a".to_string(),)]);
    // 言われていない継ぎ目は、中身を、そのまま呼ぶ
    assert_eq!(f.seams.buy_t_traced.calls().len(), 1);
}

#[test]
fn a_told_fake_returns_or_throws_what_it_was_told() {
    let f = testkit::Fakes::default();
    f.leaves.pick.returns(item("b", 20));
    f.mail.count.returns(9);
    f.mail.send.throws(t::Cut {});
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves::default()), Rc::new(MyBand));
    assert_eq!(ops.pick(&"a".to_string()).unwrap(), item("b", 20));
    assert_eq!(ops.sent().unwrap(), 9);
    let err = ops.buy(&"ann".to_string(), &Password("secret".to_string()), &"a".to_string()).unwrap_err();
    assert!(err.downcast_ref::<t::Cut>().is_some(), "{}", err);
    // 継ぎ目に言えば、中身を呼ばない
    f.seams.sent_t_traced.throws(t::Busy {});
    assert!(ops.sent().unwrap_err().downcast_ref::<t::Busy>().is_some());
    assert_eq!(f.mail.count.calls().len(), 1);
}

#[test]
fn an_untold_fake_that_returns_a_value_panics_with_its_name() {
    let f = testkit::Fakes::default();
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves::default()), Rc::new(MyBand));
    let msg = panic_message(|| {
        let _ = ops.sent();
    })
    .expect("sent did not panic");
    assert_eq!(msg, "fake MailOpsFake.count was called, but was not told what to return (returns or throws)");
}

#[test]
fn is_steers_the_predicates_and_the_entry_check_applies_to_the_fake_unit() {
    let f = testkit::Fakes::default();
    f.band.is(Band::Dear);
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves::default()), Rc::new(MyBand));
    let err = ops.buy(&"ann".to_string(), &Password("secret".to_string()), &"a".to_string()).unwrap_err();
    assert_eq!(err.case().expect("a CaseError").got, "Dear");
    assert!(f.items.add_item.calls().is_empty());
}
