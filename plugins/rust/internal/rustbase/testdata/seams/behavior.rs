//! 入力 seams の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、にせものの葉と状態の単位と継ぎ目（このファイルの Fake）で組み立てたもの。Fake は、呼ばれた順を覚える。
//! 継ぎ目は、中身の前後に、自分の名前を残す。limit が真なら、t.limited の継ぎ目は、中身を呼ばずに、Closed を返す。
//! span_stops が真なら、t.trace.span の継ぎ目が、同じことをする。

use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::rc::Rc;

use hozo_runtime::Error;
use rustbase_fixture::plain;
use rustbase_fixture::shop::{Closed, Impl, Item, ItemsState, Leaves, Ops, Seams};

#[derive(Default)]
struct Fake {
    log: RefCell<Vec<String>>,
    limit: Cell<bool>,
    span_stops: Cell<bool>,
}

impl Fake {
    fn note(&self, what: &str) {
        self.log.borrow_mut().push(what.to_string());
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }

    /// around は、継ぎ目 name の中身 body を、前後に name を残して呼ぶ。
    fn around<T>(&self, name: &str, body: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
        if self.limit.get() && name.ends_with("_limited")
            || self.span_stops.get() && name.ends_with("_span")
        {
            self.note(&format!("{name}: 止めた"));
            return Err(Closed {}.into());
        }
        self.note(&format!("{name} >"));
        let out = body();
        self.note(&format!("{name} <"));
        out
    }
}

impl Seams for Fake {
    fn find_t_limited(
        &self,
        id: &String,
        body: &dyn Fn(&String) -> Result<Option<Item>, Error>,
    ) -> Result<Option<Item>, Error> {
        self.around("find_t_limited", || body(id))
    }

    fn closed_t_limited(
        &self,
        body: &dyn Fn() -> Result<Infallible, Error>,
    ) -> Result<Infallible, Error> {
        self.around("closed_t_limited", body)
    }

    fn notify_t_limited(
        &self,
        item: &Item,
        body: &dyn Fn(&Item) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.around("notify_t_limited", || body(item))
    }

    fn add_t_trace_span(
        &self,
        item: &Item,
        body: &dyn Fn(&Item) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.around("add_t_trace_span", || body(item))
    }

    fn add_t_limited(
        &self,
        item: &Item,
        body: &dyn Fn(&Item) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.around("add_t_limited", || body(item))
    }

    fn audit_t_trace_span(
        &self,
        item: &Item,
        body: &dyn Fn(&Item) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.around("audit_t_trace_span", || body(item))
    }

    fn refuse_t_limited(
        &self,
        body: &dyn Fn() -> Result<Infallible, Error>,
    ) -> Result<Infallible, Error> {
        self.around("refuse_t_limited", body)
    }

    fn sweep_t_limited(&self, body: &dyn Fn() -> Result<(), Error>) -> Result<(), Error> {
        self.around("sweep_t_limited", body)
    }

    fn post_t_limited(
        &self,
        body: &String,
        note: &String,
        body_: &dyn Fn(&String, &String) -> Result<String, Error>,
    ) -> Result<String, Error> {
        self.around("post_t_limited", || body_(body, note))
    }
}

impl Leaves for Fake {
    fn notify(&self, item: &Item) -> Result<(), Error> {
        self.note(&format!("notify {}", item.id));
        Ok(())
    }

    fn audit(&self, item: &Item) -> Result<(), Error> {
        self.note(&format!("audit {}", item.id));
        Ok(())
    }

    fn post(&self, body: &String, note: &String) -> Result<String, Error> {
        Ok(format!("{body}/{note}"))
    }

    fn plain(&self, id: &String) -> Result<Option<Item>, Error> {
        self.note("plain");
        Ok(Some(item(id)))
    }
}

impl ItemsState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<Item>, Error> {
        Ok(Vec::new())
    }

    fn item_by_id(&self, id: &String) -> Result<Option<Item>, Error> {
        self.note(&format!("item_by_id {id}"));
        Ok(Some(item(id)))
    }

    fn add_item(&self, item: &Item) -> Result<(), Error> {
        self.note(&format!("add_item {}", item.id));
        Ok(())
    }
}

fn item(id: &str) -> Item {
    Item { id: id.to_string() }
}

fn app(f: &Rc<Fake>) -> Impl {
    Impl::new(f.clone(), f.clone(), f.clone())
}

/// 継ぎ目を持つ配線は、外側が、継ぎ目を通して、中身（配線の本体）を呼ぶ。Ops からも、同じ。
#[test]
fn wiring_runs_through_the_seam() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    assert_eq!(app.find(&"i1".to_string()).unwrap(), Some(item("i1")));
    assert_eq!(
        f.log(),
        ["find_t_limited >", "item_by_id i1", "find_t_limited <"]
    );
    assert_eq!(
        Ops::find(&app, &"i2".to_string()).unwrap(),
        Some(item("i2"))
    );
    assert_eq!(f.log().len(), 6);
}

/// 継ぎ目を持つ op を、同じ名前空間の配線から呼ぶと、外側を通る。
#[test]
fn call_from_wiring_goes_through_the_outer() {
    let f = Rc::new(Fake::default());
    app(&f).look(&"i1".to_string()).unwrap();
    assert_eq!(
        f.log(),
        ["find_t_limited >", "item_by_id i1", "find_t_limited <"]
    );
}

/// 二つの継ぎ目は、先に書かれたものほど外側。add は、二つの間に、op を包まないデコレータ（@t.plain）を持つが、層にならない:
/// 外側（span）は、内側（limited）を、直に呼ぶ。
#[test]
fn seams_nest_in_the_written_order() {
    let f = Rc::new(Fake::default());
    app(&f).add(&item("i1")).unwrap();
    assert_eq!(
        f.log(),
        [
            "add_t_trace_span >",
            "add_t_limited >",
            "add_item i1",
            "add_t_limited <",
            "add_t_trace_span <"
        ]
    );
}

/// 葉と、never を返す op の中身も、継ぎ目を通る。継ぎ目のない op は、通らない。
#[test]
fn leaf_and_never_run_through_the_seam() {
    let f = Rc::new(Fake::default());
    let app = app(&f);
    app.notify(&item("i1")).unwrap();
    assert_eq!(app.closed().unwrap_err().fqn(), Some("shop.Closed"));
    assert_eq!(app.post(&"a".to_string(), &"b".to_string()).unwrap(), "a/b");
    app.plain(&"i1".to_string()).unwrap();
    assert_eq!(
        f.log(),
        [
            "notify_t_limited >",
            "notify i1",
            "notify_t_limited <",
            "closed_t_limited >",
            "closed_t_limited <",
            "post_t_limited >",
            "post_t_limited <",
            "plain"
        ]
    );
}

/// 継ぎ目の実装は、中身を呼ばないことも、決められる。
#[test]
fn seam_decides_whether_to_call_the_body() {
    let f = Rc::new(Fake::default());
    f.limit.set(true);
    let app = app(&f);
    assert_eq!(app.add(&item("i1")).unwrap_err().fqn(), Some("shop.Closed"));
    assert_eq!(
        f.log(),
        [
            "add_t_trace_span >",
            "add_t_limited: 止めた",
            "add_t_trace_span <"
        ]
    );
}

/// 約束 language.contracts.Base.DecoratorOrder: 外の継ぎ目（span）が、包んだものを呼ばなければ、内の継ぎ目（limited）も、op の
/// 中身も、動かない。
#[test]
fn inner_seam_does_not_run_when_the_outer_does_not_call_it() {
    let f = Rc::new(Fake::default());
    f.span_stops.set(true);
    let app = app(&f);
    assert_eq!(app.add(&item("i1")).unwrap_err().fqn(), Some("shop.Closed"));
    assert_eq!(f.log(), ["add_t_trace_span: 止めた"]);
}

/// 継ぎ目を宣言したトランスパイラを並べない単位の出力は、継ぎ目を持たない（Impl::new は、seams を取らない）。
#[test]
fn unit_without_the_transpilers_has_no_seams() {
    struct Bare(Rc<Fake>);
    impl plain::Leaves for Bare {
        fn notify(&self, _: &plain::Item) -> Result<(), Error> {
            Ok(())
        }

        fn audit(&self, _: &plain::Item) -> Result<(), Error> {
            Ok(())
        }

        fn post(&self, body: &String, _: &String) -> Result<String, Error> {
            Ok(body.clone())
        }

        fn plain(&self, _: &String) -> Result<Option<plain::Item>, Error> {
            Ok(None)
        }
    }
    impl plain::ItemsState for Bare {
        fn is_empty(&self) -> Result<bool, Error> {
            Ok(true)
        }

        fn get(&self) -> Result<Vec<plain::Item>, Error> {
            Ok(Vec::new())
        }

        fn item_by_id(&self, id: &String) -> Result<Option<plain::Item>, Error> {
            self.0.note(&format!("item_by_id {id}"));
            Ok(None)
        }

        fn add_item(&self, _: &plain::Item) -> Result<(), Error> {
            Ok(())
        }
    }
    let f = Rc::new(Fake::default());
    let bare = Rc::new(Bare(f.clone()));
    let app = plain::Impl::new(bare.clone(), bare);
    assert_eq!(app.find(&"i1".to_string()).unwrap(), None);
    assert_eq!(app.closed().unwrap_err().fqn(), Some("shop.Closed"));
    assert_eq!(f.log(), ["item_by_id i1"]);
}

/// 状態 seams を持つ名前空間でも（継ぎ目の引数は seams_）、外側は、継ぎ目を通して、中身を呼ぶ。
#[test]
fn seams_argument_coexists_with_a_state_named_seams() {
    use rustbase_fixture::desk;

    struct Desk(RefCell<u32>);

    impl desk::SeamsState for Desk {
        fn is_empty(&self) -> Result<bool, Error> {
            Ok(true)
        }

        fn get(&self) -> Result<Option<String>, Error> {
            Ok(None)
        }
    }

    impl desk::Seams for Desk {
        fn run_t_limited(&self, body: &dyn Fn() -> Result<(), Error>) -> Result<(), Error> {
            *self.0.borrow_mut() += 1;
            body()
        }

        fn _1_t_limited(&self, body: &dyn Fn() -> Result<(), Error>) -> Result<(), Error> {
            *self.0.borrow_mut() += 10;
            body()
        }
    }

    let d = Rc::new(Desk(RefCell::new(0)));
    desk::Ops::run(&desk::Impl::new(d.clone(), d.clone())).unwrap();
    assert_eq!(*d.0.borrow(), 1);
    // 数字で始まる語になる名前の op _1: 外側 _1 が、継ぎ目 _1_t_limited を通して、中身 _1_body を呼ぶ
    desk::Ops::_1(&desk::Impl::new(d.clone(), d.clone())).unwrap();
    assert_eq!(*d.0.borrow(), 11);
}
