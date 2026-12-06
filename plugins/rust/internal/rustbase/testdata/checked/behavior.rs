//! 入力 checked の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、にせものの単位と述語（このファイルの Fake）で組み立てたもの。Fake は、単位が呼ばれた効果の名前を、
//! 順に覚える。述語は、支払いと注文の id を、ケースの名前として読む（id が "Held" の支払いは、Standing.Held）。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::Error;
use rustbase_fixture::app::{
    BatchCases, FoundCases, Impl, InnerCases, Leaves, LoadState, NoteState, Ops, Order, OrdersState, Payment,
    PaymentsState, StageCases, StandingCases, Yen,
};
use rustbase_fixture::pay::{Coin, MetalCases};

#[derive(Default)]
struct Fake {
    done: RefCell<Vec<&'static str>>,
    /// 分類 Inner の述語が、呼ばれた回数。
    inner_calls: std::cell::Cell<u32>,
}

impl Fake {
    fn did(&self, name: &'static str) -> Result<(), Error> {
        self.done.borrow_mut().push(name);
        Ok(())
    }

    fn done(&self) -> Vec<&'static str> {
        self.done.borrow().clone()
    }
}

impl StandingCases for Fake {
    fn pending(&self, v: &Payment) -> Result<bool, Error> {
        Ok(v.id == "Pending")
    }

    fn held(&self, v: &Payment) -> Result<bool, Error> {
        Ok(v.id == "Held")
    }

    fn settled(&self, v: &Payment) -> Result<bool, Error> {
        Ok(v.id == "Settled")
    }
}

impl InnerCases for Fake {
    fn deep(&self, v: &Payment) -> Result<bool, Error> {
        self.inner_calls.set(self.inner_calls.get() + 1);
        Ok(v.id == "Deep")
    }

    fn shallow(&self, v: &Payment) -> Result<bool, Error> {
        Ok(v.id != "Deep")
    }
}

impl FoundCases for Fake {
    fn fresh(&self, v: &Option<Payment>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|p| p.id == "Fresh"))
    }

    fn stale(&self, v: &Option<Payment>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|p| p.id != "Fresh"))
    }
}

impl BatchCases for Fake {
    fn whole(&self, v: &Option<Vec<Payment>>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|ps| ps.len() >= 2))
    }

    fn part(&self, v: &Option<Vec<Payment>>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|ps| ps.len() < 2))
    }
}

impl StageCases for Fake {
    fn draft(&self, v: &Order) -> Result<bool, Error> {
        Ok(v.id == "Draft")
    }

    fn accepted(&self, v: &Order) -> Result<bool, Error> {
        Ok(v.id != "Draft")
    }
}

impl MetalCases for Fake {
    fn gold(&self, v: &Coin) -> Result<bool, Error> {
        Ok(v.value >= 100)
    }

    fn silver(&self, v: &Coin) -> Result<bool, Error> {
        Ok(v.value < 100)
    }
}

impl PaymentsState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(false)
    }

    fn get(&self) -> Result<Vec<Payment>, Error> {
        Ok(vec![payment("Held")])
    }

    fn payment_by_id(&self, id: &String) -> Result<Option<Payment>, Error> {
        Ok(Some(payment(id)))
    }

    fn capture(&self, _: &Payment, _: &Yen) -> Result<(), Error> {
        self.did("capture")
    }

    fn cancel(&self, _: &Payment) -> Result<(), Error> {
        self.did("cancel")
    }

    fn touch(&self, _: &Payment) -> Result<(), Error> {
        self.did("touch")
    }

    fn pay(&self, _: &Coin, _: &Payment) -> Result<(), Error> {
        self.did("pay")
    }

    fn settle(&self, _: &Payment) -> Result<(), Error> {
        self.did("settle")
    }

    fn settle_all(&self, _: &Vec<Payment>) -> Result<(), Error> {
        self.did("settle_all")
    }

    fn add(&self, _: &Payment) -> Result<(), Error> {
        self.did("add")
    }
}

impl OrdersState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<Order>, Error> {
        Ok(Vec::new())
    }

    fn keep(&self, _: &Option<Order>) -> Result<(), Error> {
        self.did("keep")
    }
}

impl NoteState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Option<String>, Error> {
        Ok(None)
    }

    fn clear_note(&self) -> Result<(), Error> {
        self.did("clear_note")
    }
}

impl LoadState for Fake {
    fn light(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn heavy(&self) -> Result<bool, Error> {
        Ok(false)
    }

    fn ease(&self, _: &Order) -> Result<(), Error> {
        self.did("ease")
    }
}

impl Leaves for Fake {
    fn find_payment(&self, id: &String) -> Result<Option<Payment>, Error> {
        Ok(Some(payment(id)))
    }

    fn find_payments(&self) -> Result<Option<Vec<Payment>>, Error> {
        Ok(None)
    }
}

fn payment(id: &str) -> Payment {
    Payment { id: id.to_string() }
}

fn order(id: &str) -> Order {
    Order { id: id.to_string() }
}

fn app(f: &Rc<Fake>) -> Impl {
    Impl::new(
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
        f.clone(),
    )
}

/// 引数が、言ったとおりのケースにあれば、包んだ単位の効果を呼ぶ。
#[test]
fn effect_runs_when_the_argument_is_in_the_case() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    app.take(&payment("Held"), &Yen(30)).unwrap();
    app.drop(&payment("Pending")).unwrap();
    app.drop(&payment("Held")).unwrap();
    app.relax(&order("Draft")).unwrap();
    assert_eq!(f.done(), ["capture", "cancel", "cancel", "ease"]);
}

/// 言ったケースになければ、hozo_runtime::CaseError を返し、包んだ単位の効果は、呼ばない。仕様の例外では、ない。
#[test]
fn effect_is_refused_when_the_argument_is_in_another_case() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    let e = app.take(&payment("Pending"), &Yen(30)).unwrap_err();
    assert_eq!(e.fqn(), None);
    let c = e.case().expect("CaseError のはず");
    assert_eq!(
        (c.effect, c.param, c.classify, c.want, c.got),
        (
            "app.capture",
            "payment",
            "app.Standing",
            &["Held"][..],
            "Pending"
        )
    );

    let e = Ops::drop(&app, &payment("Settled")).unwrap_err();
    let c = e.case().expect("CaseError のはず");
    assert_eq!((c.want, c.got), (&["Pending", "Held"][..], "Settled"));

    let e = app.relax(&order("o1")).unwrap_err();
    let c = e.case().expect("CaseError のはず");
    assert_eq!(
        (c.effect, c.param, c.classify, c.got),
        ("app.ease", "order", "app.Stage", "Accepted")
    );
    assert!(f.done().is_empty());
}

/// すべてのケースを言う引数は、どのケースでも通る。
#[test]
fn every_case_passes_when_all_are_named() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    for id in ["Pending", "Held", "Settled"] {
        app.poke(&payment(id)).unwrap();
    }
    assert_eq!(f.done(), ["touch", "touch", "touch"]);
}

/// 確かめる引数が二つなら、宣言の順に確かめ、どちらかで断れば、効果は呼ばない。
#[test]
fn two_checked_arguments_are_checked_in_order() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    app.buy(&Coin { value: 100 }, &payment("Deep")).unwrap();
    assert_eq!(f.done(), ["pay"]);

    let before = f.inner_calls.get();
    let e = app.buy(&Coin { value: 1 }, &payment("x")).unwrap_err();
    let c = e.case().expect("CaseError のはず");
    assert_eq!(
        (c.effect, c.param, c.classify, c.want, c.got),
        ("app.pay", "coin", "pay.Metal", &["Gold"][..], "Silver")
    );
    // 先の引数 coin で断ったら、後ろの引数 payment は、確かめない: 分類 Inner の述語は、呼ばれない
    assert_eq!(f.inner_calls.get(), before);

    let e = app.buy(&Coin { value: 100 }, &payment("x")).unwrap_err();
    let c = e.case().expect("CaseError のはず");
    assert_eq!(
        (c.param, c.classify, c.want, c.got),
        ("payment", "app.Inner", &["Deep"][..], "Shallow")
    );
    assert_eq!(f.done(), ["pay"]);
}

/// 対象の型が optional の分類の述語は、引数を Some に包んだ値を受ける（型の引数を持つ型でも）。
#[test]
fn optional_target_receives_the_argument_in_some() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    app.close(&payment("Fresh")).unwrap();
    app.close_all(&vec![payment("a"), payment("b")]).unwrap();
    assert_eq!(f.done(), ["settle", "settle_all"]);

    let e = app.close(&payment("old")).unwrap_err();
    assert_eq!(e.case().expect("CaseError のはず").got, "Stale");
    let e = app.close_all(&vec![payment("a")]).unwrap_err();
    let c = e.case().expect("CaseError のはず");
    assert_eq!(
        (c.effect, c.param, c.classify, c.got),
        ("app.settleAll", "all", "app.Batch", "Part")
    );
    assert_eq!(f.done(), ["settle", "settle_all"]);
}

/// どのケースにも当たらない引数は、判定の関数の、分類の誤りが、そのまま返る。
#[test]
fn classification_error_is_returned_as_is() {
    let f = Rc::new(Fake::default());
    let e = app(&f).take(&payment("?"), &Yen(30)).unwrap_err();
    assert_eq!(e.classification().unwrap().classify, "app.Standing");
    assert!(f.done().is_empty());
}

/// 確かめを持たないメソッド（問い合わせ、read）は、包んだ単位を、そのまま呼ぶ。
#[test]
fn other_methods_pass_through() {
    let f = Rc::new(Fake::default());
    assert_eq!(
        app(&f).find(&"p1".to_string()).unwrap(),
        Some(payment("p1"))
    );
}

/// Impl::new に渡す前の単位を、直に呼べば、確かめは掛からない。
#[test]
fn raw_unit_is_not_checked() {
    let f = Fake::default();
    PaymentsState::capture(&f, &payment("Pending"), &Yen(1)).unwrap();
    PaymentsState::pay(&f, &Coin { value: 1 }, &payment("x")).unwrap();
    PaymentsState::settle(&f, &payment("x")).unwrap();
    PaymentsState::touch(&f, &payment("x")).unwrap();
    assert_eq!(f.done(), ["capture", "pay", "settle", "touch"]);
}
