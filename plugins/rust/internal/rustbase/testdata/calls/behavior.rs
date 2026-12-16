//! 入力 calls の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! calls の op（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の「calls の op」）: 葉の中身は、口 <Op>Calls からだけ、相手を呼ぶ。
//! Impl を通すと、口のメソッドが、calls に書いた相手（同じ名前空間の op、read、効果、組み込みの効果、別の名前空間の op）を、配線と同じに
//! 呼ぶこと。単体テストの口（Requirement.RUST_REQ12）は、ケースの口（にせもの）を、そのまま中身に渡し、中身が口だけを呼ぶこと。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::Error;
use rusttest_crate::app::testkit::{self, CheckoutCase, CheckoutCases, LeafCases, PriceOfCase, PriceOfCases, RetryCase, RetryCases, SettleCase, SettleCases};
use rusttest_crate::app::{CheckoutCalls, Invalid, Leaves, Ops, Order, RetryCalls};

fn order(id: &str, total: i64) -> Order {
    Order { id: id.to_string(), total }
}

// ---- 人が書く中身: 相手は、口からだけ呼ぶ

struct MyLeaves;

impl Leaves for MyLeaves {
    fn price_of(&self, order: &Order) -> Result<i64, Error> {
        Ok(order.total * 2)
    }

    /// 値段を決め、同じ番号の注文があれば Invalid。なければ、足して、請求する。
    fn checkout(&self, calls: &dyn CheckoutCalls, order: &Order) -> Result<Order, Error> {
        let price = calls.price_of(order)?;
        if calls.order_by_id(&order.id)?.is_some() {
            return Err(Invalid {}.into());
        }
        let placed = Order { id: order.id.clone(), total: price };
        calls.add_order(&placed)?;
        calls.orders_post(&placed)?;
        let receipt = calls.charge(&price)?;
        Ok(Order { id: receipt, total: price })
    }

    /// 請求を times 回やり直す。
    fn retry(&self, calls: &dyn RetryCalls, times: &i64) -> Result<(), Error> {
        for i in 0..*times {
            calls.charge(&i)?;
        }
        Ok(())
    }

    /// 単位の対象でない calls の op: 口を取らない、ふつうの葉。
    fn settle(&self, order: &Order) -> Result<String, Error> {
        Ok(format!("settled-{}", order.id))
    }
}

// ---- Impl を通す: 口のメソッドが、calls に書いた相手を呼ぶ

#[test]
fn checkout_reaches_every_callee_through_the_calls_port() {
    let f = testkit::Fakes::default();
    f.orders.order_by_id.returns(None);
    f.billing.charge.returns("r-1".to_string());
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves));
    let got = Ops::checkout(&ops, &order("o-1", 5)).unwrap();
    assert_eq!(got, order("r-1", 10));
    // 同じ名前空間の op は、Impl を通って葉に（にせものの葉が覚える）
    assert_eq!(f.leaves.price_of.calls(), vec![(order("o-1", 5),)]);
    // read、効果、組み込みの効果は、状態の単位に
    assert_eq!(f.orders.order_by_id.calls(), vec![("o-1".to_string(),)]);
    assert_eq!(f.orders.add_order.calls(), vec![(order("o-1", 10),)]);
    assert_eq!(f.orders.post.calls(), vec![(order("o-1", 10),)]);
    // 別の名前空間の op は、BillingOps に
    assert_eq!(f.billing.charge.calls(), vec![(10,)]);
    // にせものの葉は、口を覚えない（引数だけ）
    assert_eq!(f.leaves.checkout.calls(), vec![(order("o-1", 5),)]);
}

#[test]
fn an_error_from_a_callee_reaches_the_body() {
    let f = testkit::Fakes::default();
    f.orders.order_by_id.returns(Some(order("o-1", 1)));
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves));
    let err = Ops::checkout(&ops, &order("o-1", 5)).unwrap_err();
    assert!(err.downcast_ref::<Invalid>().is_some(), "want Invalid, got {}", err);
    assert!(f.orders.add_order.calls().is_empty());
    assert!(f.billing.charge.calls().is_empty());
}

#[test]
fn retry_passes_its_own_port() {
    let f = testkit::Fakes::default();
    f.billing.charge.returns(String::new());
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves));
    Ops::retry(&ops, &3).unwrap();
    assert_eq!(f.billing.charge.calls(), vec![(0,), (1,), (2,)]);
    assert_eq!(f.leaves.retry.calls(), vec![(3,)]);
}

#[test]
fn an_outside_calls_op_is_a_leaf_without_a_port() {
    let f = testkit::Fakes::default();
    let ops = testkit::new_ops(&f, Rc::new(MyLeaves));
    assert_eq!(Ops::close_order(&ops, &order("o-1", 0)).unwrap(), "settled-o-1");
    assert_eq!(f.leaves.settle.calls(), vec![(order("o-1", 0),)]);
}

// ---- 単体テストの口: ケースが、口のにせものを持つ

/// FakeCheckoutCalls は、ケースが書く、口のにせもの: 呼ばれた相手を、順に覚える。
struct FakeCheckoutCalls {
    existing: bool,
    log: Rc<RefCell<Vec<String>>>,
}

impl CheckoutCalls for FakeCheckoutCalls {
    fn price_of(&self, order: &Order) -> Result<i64, Error> {
        self.log.borrow_mut().push("price_of".to_string());
        Ok(order.total)
    }

    fn order_by_id(&self, id: &String) -> Result<Option<Order>, Error> {
        self.log.borrow_mut().push("order_by_id".to_string());
        Ok(if self.existing { Some(order(id, 0)) } else { None })
    }

    fn add_order(&self, _: &Order) -> Result<(), Error> {
        self.log.borrow_mut().push("add_order".to_string());
        Ok(())
    }

    fn orders_post(&self, _: &Order) -> Result<(), Error> {
        self.log.borrow_mut().push("orders_post".to_string());
        Ok(())
    }

    fn charge(&self, _: &i64) -> Result<String, Error> {
        self.log.borrow_mut().push("charge".to_string());
        Ok("paid".to_string())
    }
}

struct FakeRetryCalls {
    log: Rc<RefCell<Vec<String>>>,
}

impl RetryCalls for FakeRetryCalls {
    fn charge(&self, amount: &i64) -> Result<String, Error> {
        self.log.borrow_mut().push(format!("charge {}", amount));
        Ok(String::new())
    }
}

struct Cases {
    log: Rc<RefCell<Vec<String>>>,
}

impl LeafCases for Cases {
    fn price_of(&self) -> &dyn PriceOfCases {
        self
    }
    fn checkout(&self) -> &dyn CheckoutCases {
        self
    }
    fn retry(&self) -> &dyn RetryCases {
        self
    }
    fn settle(&self) -> &dyn SettleCases {
        self
    }
}

impl PriceOfCases for Cases {
    fn ok(&self) -> PriceOfCase {
        PriceOfCase {
            order: order("o", 2),
            then: Some(Box::new(|got| assert_eq!(got.as_ref().ok(), Some(&4)))),
        }
    }
}

impl CheckoutCases for Cases {
    fn ok(&self) -> CheckoutCase {
        CheckoutCase {
            calls: Box::new(FakeCheckoutCalls { existing: false, log: self.log.clone() }),
            order: order("o-1", 7),
            then: Some(Box::new(|got| assert_eq!(got.as_ref().ok(), Some(&order("paid", 7))))),
        }
    }

    fn invalid(&self) -> CheckoutCase {
        CheckoutCase {
            calls: Box::new(FakeCheckoutCalls { existing: true, log: self.log.clone() }),
            order: order("o-1", 7),
            then: None,
        }
    }
}

impl RetryCases for Cases {
    fn ok(&self) -> RetryCase {
        RetryCase { calls: Box::new(FakeRetryCalls { log: self.log.clone() }), times: 2, then: None }
    }
}

impl SettleCases for Cases {
    fn ok(&self) -> SettleCase {
        SettleCase {
            order: order("o-2", 0),
            then: Some(Box::new(|got| assert_eq!(got.as_ref().ok(), Some(&"settled-o-2".to_string())))),
        }
    }
}

#[test]
fn run_leaves_passes_the_case_port_to_the_body() {
    let log = Rc::new(RefCell::new(Vec::new()));
    testkit::run_leaves(&MyLeaves, &Cases { log: log.clone() });
    // 中身が呼んだのは、ケースの口だけ（正常のケース、例外のケース、retry の順）
    assert_eq!(
        *log.borrow(),
        vec![
            "price_of", "order_by_id", "add_order", "orders_post", "charge", // checkout/OK
            "price_of", "order_by_id", // checkout/Invalid
            "charge 0", "charge 1", // retry/OK
        ]
    );
}
