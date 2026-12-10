//! 入力 classify の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の判定の関数（classify_<c>）を、にせものの述語（このファイルの Fake）で呼んだものと、出力の Impl を、Fake で
//! 組み立てたもの。Fake は、呼ばれた述語の名前を、順に覚える。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::{DateTime, Error};
use rusttest_crate::app::{
    classify_address, classify_answer, classify_flag, classify_found, classify_freshness,
    classify_life, classify_load, classify_size, classify_stage, classify_warranty_kind, Address,
    AddressCases, Answer, AnswerCases, Busy, Circle, Flag, FlagCases, Found, FoundCases, Freshness,
    FreshnessState, Impl, Item, Leaves, Life, LifeCases, Load, LoadState, Ops, Order, OrdersState,
    Rect, Shape, Size, SizeCases, Stage, StageCases, Token, TokenState, WarrantyKind,
    WarrantyKindCases,
};

/// Fake は、にせものの述語と、状態の単位。述語 <名前> は、yes に <名前> があれば真、fail に <名前> があれば失敗（Busy）。
#[derive(Default)]
struct Fake {
    yes: Vec<&'static str>,
    fail: Vec<&'static str>,
    called: RefCell<Vec<&'static str>>,
}

impl Fake {
    fn yes(names: &[&'static str]) -> Fake {
        Fake {
            yes: names.to_vec(),
            ..Fake::default()
        }
    }

    fn ask(&self, name: &'static str) -> Result<bool, Error> {
        self.called.borrow_mut().push(name);
        if self.fail.contains(&name) {
            return Err(Busy {}.into());
        }
        Ok(self.yes.contains(&name))
    }

    fn called(&self) -> Vec<&'static str> {
        self.called.borrow().clone()
    }
}

impl WarrantyKindCases for Fake {
    fn standard(&self, _: &Item) -> Result<bool, Error> {
        self.ask("standard")
    }

    fn yamada(&self, _: &Item) -> Result<bool, Error> {
        self.ask("yamada")
    }

    fn type_(&self, _: &Item) -> Result<bool, Error> {
        self.ask("type_")
    }
}

impl AddressCases for Fake {
    fn valid(&self, v: &String) -> Result<bool, Error> {
        Ok(v.contains('@'))
    }

    fn invalid(&self, v: &String) -> Result<bool, Error> {
        Ok(!v.contains('@'))
    }
}

impl LifeCases for Fake {
    fn open(&self, _: &Option<Order>) -> Result<bool, Error> {
        self.ask("open")
    }

    fn closed(&self, _: &Option<Order>) -> Result<bool, Error> {
        self.ask("closed")
    }
}

impl SizeCases for Fake {
    fn big(&self, _: &Shape) -> Result<bool, Error> {
        self.ask("big")
    }

    fn small(&self, _: &Shape) -> Result<bool, Error> {
        self.ask("small")
    }

    fn flat(&self, _: &Shape) -> Result<bool, Error> {
        self.ask("flat")
    }

    fn missing(&self, _: &Shape) -> Result<bool, Error> {
        self.ask("missing")
    }
}

impl FlagCases for Fake {
    fn on(&self, _: &bool) -> Result<bool, Error> {
        self.ask("on")
    }

    fn lit(&self, _: &bool) -> Result<bool, Error> {
        self.ask("lit")
    }

    fn off(&self, _: &bool) -> Result<bool, Error> {
        self.ask("off")
    }
}

impl AnswerCases for Fake {
    fn yes(&self, _: &Option<bool>) -> Result<bool, Error> {
        self.ask("yes")
    }

    fn sure(&self, _: &Option<bool>) -> Result<bool, Error> {
        self.ask("sure")
    }

    fn no(&self, _: &Option<bool>) -> Result<bool, Error> {
        self.ask("no")
    }
}

impl FoundCases for Fake {
    fn fresh(&self, _: &Option<Order>) -> Result<bool, Error> {
        self.ask("fresh")
    }

    fn stale(&self, _: &Option<Order>) -> Result<bool, Error> {
        self.ask("stale")
    }
}

impl StageCases for Fake {
    fn draft(&self, _: &Order) -> Result<bool, Error> {
        self.ask("draft")
    }

    fn accepted(&self, _: &Order) -> Result<bool, Error> {
        self.ask("accepted")
    }
}

impl FreshnessState for Fake {
    fn current(&self) -> Result<bool, Error> {
        self.ask("current")
    }

    fn stale(&self) -> Result<bool, Error> {
        self.ask("stale")
    }

    fn refresh(&self) -> Result<(), Error> {
        self.called.borrow_mut().push("refresh");
        Ok(())
    }

    fn expire(&self, _: &DateTime) -> Result<(), Error> {
        Err(Busy {}.into())
    }
}

impl LoadState for Fake {
    fn light(&self) -> Result<bool, Error> {
        self.ask("light")
    }

    fn heavy(&self) -> Result<bool, Error> {
        self.ask("heavy")
    }
}

impl TokenState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Option<Token>, Error> {
        Ok(None)
    }

    fn sign_in(&self, _: &Token) -> Result<(), Error> {
        Ok(())
    }
}

impl OrdersState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<Order>, Error> {
        Ok(Vec::new())
    }

    fn clear_orders(&self) -> Result<(), Error> {
        Ok(())
    }

    fn accept(&self, _: &Order) -> Result<(), Error> {
        Ok(())
    }

    fn patch(&self, _: &Order) -> Result<(), Error> {
        Ok(())
    }

    fn purge(&self, _: &Order) -> Result<(), Error> {
        Ok(())
    }

    fn keep(&self, _: &Option<Order>) -> Result<(), Error> {
        Ok(())
    }
}

impl Leaves for Fake {
    fn find_order(&self, id: &String) -> Result<Option<Order>, Error> {
        Ok(Some(order(id)))
    }
}

fn item() -> Item {
    Item {
        name: "pen".to_string(),
        price: 100,
    }
}

fn order(id: &str) -> Order {
    Order {
        id: id.to_string(),
        note: String::new(),
    }
}

/// hits は、分類の誤り（hozo_runtime::ClassificationError）の、分類の FQN と、真になったケースの名前。
fn hits<K: std::fmt::Debug>(r: Result<K, Error>) -> (&'static str, Vec<&'static str>) {
    let e = r.expect_err("分類の誤りのはず");
    let c = e.classification().expect("ClassificationError のはず");
    (c.classify, c.hits.clone())
}

/// 真がちょうど一つなら、そのケース。すべての述語が、宣言順に呼ばれる。name は、仕様での名前。
#[test]
fn one_true_predicate_decides() {
    let f = Fake::yes(&["yamada"]);
    let got = classify_warranty_kind(&f, &item()).unwrap();
    assert_eq!(got, WarrantyKind::Yamada);
    assert_eq!(f.called(), ["standard", "yamada", "type_"]);
    assert_eq!(got.name(), "Yamada");
    assert_eq!(WarrantyKind::Standard.name(), "Standard");
    assert_eq!(WarrantyKind::Type.name(), "Type");
}

/// 真が 0 か、二つ以上なら、分類の誤り（分類の FQN と、真になったケースの、仕様での名前）。
#[test]
fn zero_or_many_true_predicates_are_an_error() {
    let none = Fake::default();
    assert_eq!(
        hits(classify_warranty_kind(&none, &item())),
        ("app.WarrantyKind", vec![])
    );
    let two = Fake::yes(&["standard", "type_"]);
    assert_eq!(
        hits(classify_warranty_kind(&two, &item())),
        ("app.WarrantyKind", vec!["Standard", "Type"])
    );
}

/// 失敗した述語があれば、最初の失敗を返す（残りの述語も、呼ぶ）。
#[test]
fn failing_predicate_is_returned() {
    let f = Fake {
        yes: vec!["standard"],
        fail: vec!["yamada"],
        ..Fake::default()
    };
    let e = classify_warranty_kind(&f, &item()).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Busy"));
    assert_eq!(f.called(), ["standard", "yamada", "type_"]);
}

/// 述語の要る絞り込みの as を持つケースは、as を持たないケースと同じに、述語を呼ぶ。
#[test]
fn predicate_narrowing_calls_the_predicate() {
    let f = Fake::default();
    assert_eq!(
        classify_address(&f, &"a@example.com".to_string()).unwrap(),
        Address::Valid
    );
    assert_eq!(
        classify_address(&f, &"nobody".to_string()).unwrap(),
        Address::Invalid
    );
}

/// ない側のケースは、値がないことで決まり、ほかのケースの述語は、呼ばない。値があれば、ほかのケースの述語で決まる。
#[test]
fn absent_case_is_decided_without_predicates() {
    let f = Fake::yes(&["open", "closed", "fresh"]);
    assert_eq!(classify_life(&f, &None).unwrap(), Life::Absent);
    assert_eq!(classify_found(&f, &None).unwrap(), Found::Gone);
    assert!(f.called().is_empty());
    assert_eq!(Life::Absent.name(), "Absent");

    assert_eq!(
        classify_found(&f, &Some(order("o1"))).unwrap(),
        Found::Fresh
    );
    assert_eq!(f.called(), ["fresh", "stale"]);
    assert_eq!(
        hits(classify_life(&f, &Some(order("o1")))),
        ("app.Life", vec!["Open", "Closed"])
    );
    let closed = Fake::yes(&["closed"]);
    assert_eq!(
        classify_life(&closed, &Some(order("o1"))).unwrap(),
        Life::Closed
    );
}

/// variant の as を持つケースは、値が、その型のアームでなければ、述語を呼ばずに偽。
#[test]
fn variant_narrowing_skips_predicates_of_other_arms() {
    let f = Fake::yes(&["big", "flat", "missing"]);
    let circle = Shape::Circle(Circle { r: 1 });
    assert_eq!(classify_size(&f, &circle).unwrap(), Size::Big);
    assert_eq!(f.called(), ["big", "small"]);

    let f = Fake::yes(&["big", "flat", "missing"]);
    let rect = Shape::Rect(Rect { w: 1, h: 2 });
    assert_eq!(classify_size(&f, &rect).unwrap(), Size::Flat);
    assert_eq!(f.called(), ["flat"]);

    let f = Fake::yes(&["big", "flat", "missing"]);
    assert_eq!(classify_size(&f, &Shape::Nothing).unwrap(), Size::Missing);
    assert_eq!(f.called(), ["missing"]);
}

/// literal の as を持つケースは、値が、そのリテラルでなければ、述語を呼ばずに偽（対象の型が boolean と、boolean?）。
#[test]
fn literal_narrowing_skips_predicates_of_the_other_value() {
    let f = Fake::yes(&["lit", "off"]);
    assert_eq!(classify_flag(&f, &true).unwrap(), Flag::Lit);
    assert_eq!(f.called(), ["on", "lit"]);
    let f = Fake::yes(&["lit", "off"]);
    assert_eq!(classify_flag(&f, &false).unwrap(), Flag::Off);
    assert_eq!(f.called(), ["off"]);

    let f = Fake::yes(&["yes", "no"]);
    assert_eq!(classify_answer(&f, &Some(true)).unwrap(), Answer::Yes);
    assert_eq!(f.called(), ["yes", "sure"]);
    let f = Fake::yes(&["yes", "no"]);
    assert_eq!(classify_answer(&f, &Some(false)).unwrap(), Answer::No);
    assert_eq!(f.called(), ["no"]);
    let f = Fake::yes(&["yes", "no"]);
    assert_eq!(hits(classify_answer(&f, &None)), ("app.Answer", vec![]));
    assert!(f.called().is_empty());
}

/// 述語で決まる状態の分類は、状態の単位の述語で決まる。
#[test]
fn state_classification_asks_the_unit() {
    let f = Fake::yes(&["stale", "heavy"]);
    assert_eq!(classify_freshness(&f).unwrap(), Freshness::Stale);
    assert_eq!(classify_load(&f).unwrap(), Load::Heavy);
    assert_eq!(f.called(), ["current", "stale", "light", "heavy"]);
    assert_eq!(Freshness::Current.name(), "Current");
    assert_eq!(
        hits(classify_freshness(&Fake::default())),
        ("app.Freshness", vec![])
    );
    assert_eq!(
        classify_stage(&Fake::yes(&["draft"]), &order("o1")).unwrap(),
        Stage::Draft
    );
}

/// 配線は、状態の分類の遷移を宛先にする効果を、その分類の単位に呼ぶ。
#[test]
fn wiring_calls_the_transition_on_the_classification_unit() {
    let f = Rc::new(Fake::default());
    let app = Impl::new(f.clone(), f.clone(), f.clone(), f.clone(), f.clone());
    app.renew().unwrap();
    assert_eq!(f.called(), ["refresh"]);
    assert_eq!(
        Ops::lookup(&app, &"o7".to_string()).unwrap(),
        Some(order("o7"))
    );
    let at = DateTime::parse("2026-11-20T18:00:00Z").unwrap();
    assert_eq!(f.expire(&at).unwrap_err().fqn(), Some("app.Busy"));
}

/// Blank は、何も書いていない述語の実装: どのメソッドも、作ったままの中身（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の
/// 「作ったままの中身」）を使う。
struct Blank;

impl WarrantyKindCases for Blank {}

/// 書いていない述語は、まだ中身がないことを、<分類の FQN>.<ケース> で返し、判定の関数は、最初の失敗を返す（残りの述語も、呼ぶ）。
#[test]
fn an_unwritten_predicate_fails_with_its_case() {
    let err = Blank.yamada(&item()).unwrap_err();
    assert_eq!(err.unwritten_fqn(), Some("app.WarrantyKind.Yamada"));
    assert_eq!(err.to_string(), "app.WarrantyKind.Yamada: まだ中身がない");
    let err = classify_warranty_kind(&Blank, &item()).unwrap_err();
    assert_eq!(err.unwritten_fqn(), Some("app.WarrantyKind.Standard"));
    assert!(err.classification().is_none());
}
