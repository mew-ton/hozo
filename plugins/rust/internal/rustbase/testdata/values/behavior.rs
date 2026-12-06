//! 入力 values の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、受け取った値を記録する状態の単位（このファイルの Recorder）で組み立てたもの。効果 take… は、
//! 受け取った値の `{:?}` を、一行として記録する: 配線の式が作った値を、そのまま見る。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::Error;
use rustbase_fixture::app::{
    Account, Address, Contact, Email, Impl, Labels, LogState, MeState, Measure, Node, Ops,
    OwnerState, Profile, Relay,
};
use rustbase_fixture::kit::{Card, Page};

#[derive(Default)]
struct Recorder {
    log: RefCell<Vec<String>>,
    me: RefCell<Option<Account>>,
}

impl Recorder {
    fn note<T: std::fmt::Debug>(&self, v: &T) -> Result<(), Error> {
        self.log.borrow_mut().push(format!("{:?}", v));
        Ok(())
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.borrow_mut())
    }
}

impl LogState for Recorder {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.log.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(self.log.borrow().clone())
    }

    fn take_string(&self, v: &String) -> Result<(), Error> {
        self.note(v)
    }

    fn take_int(&self, v: &i64) -> Result<(), Error> {
        self.note(v)
    }

    fn take_float(&self, v: &f64) -> Result<(), Error> {
        self.note(v)
    }

    fn take_bool(&self, v: &bool) -> Result<(), Error> {
        self.note(v)
    }

    fn take_duration(&self, v: &hozo_runtime::Duration) -> Result<(), Error> {
        self.note(v)
    }

    fn take_account(&self, v: &Account) -> Result<(), Error> {
        self.note(v)
    }

    fn take_profile(&self, v: &Profile) -> Result<(), Error> {
        self.note(v)
    }

    fn take_node(&self, v: &Node) -> Result<(), Error> {
        self.note(v)
    }

    fn take_table(&self, v: &Labels) -> Result<(), Error> {
        self.note(v)
    }

    fn take_contact(&self, v: &Contact) -> Result<(), Error> {
        self.note(v)
    }

    fn take_strings(&self, v: &Vec<String>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_contacts(&self, v: &Vec<Contact>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_string(&self, v: &Option<String>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_int(&self, v: &Option<i64>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_float(&self, v: &Option<f64>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_profile(&self, v: &Option<Profile>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_node(&self, v: &Option<Node>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_contact(&self, v: &Option<Contact>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_tags(&self, v: &Option<Vec<String>>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_optional_strings(&self, v: &Vec<Option<String>>) -> Result<(), Error> {
        self.note(v)
    }

    fn take_page(&self, v: &Page) -> Result<(), Error> {
        self.note(v)
    }

    fn take_card(&self, v: &Card) -> Result<(), Error> {
        self.note(v)
    }
}

/// 状態 owner は、読まれない: 配線が読むのは、リテラルの型のフィールドだけ。
impl OwnerState for Recorder {
    fn get(&self) -> Result<Profile, Error> {
        panic!("状態 owner を読んだ")
    }
}

impl MeState for Recorder {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.me.borrow().is_none())
    }

    fn get(&self) -> Result<Option<Account>, Error> {
        Ok(self.me.borrow().clone())
    }
}

fn build() -> (Rc<Recorder>, Impl) {
    let recorder = Rc::new(Recorder::default());
    let app = Impl::new(recorder.clone(), recorder.clone(), recorder.clone());
    (recorder, app)
}

fn s(v: &str) -> String {
    v.to_string()
}

fn email(v: &str) -> Email {
    Email(v.to_string())
}

fn address() -> Address {
    Address { city: s("kyoto"), zip: Some(s("600")), tags: vec![s("home")] }
}

fn account(profile: Option<Profile>) -> Account {
    Account { id: s("u1"), profile, email: email("a@x") }
}

fn node(value: i64, next: Option<Node>) -> Node {
    Node { value, next: next.map(Box::new) }
}

/// lines は、値の並びの、記録と同じ形（`{:?}` の一行ずつ）。
macro_rules! lines {
    ($($v:expr),* $(,)?) => { vec![$(format!("{:?}", $v)),*] };
}

#[test]
fn names_and_paths_pass_the_value() {
    let (rec, app) = build();
    let a = account(None);
    app.names(&a).unwrap();
    assert_eq!(rec.take(), lines![a, s("u1"), None::<String>]);
}

#[test]
fn literals_become_values_of_the_applied_type() {
    let (rec, app) = build();
    app.literals().unwrap();
    assert_eq!(
        rec.take(),
        lines![
            s("a\"b\n"),
            42_i64,
            -7_i64,
            1.5_f64,
            2.0_f64,
            3.0_f64,
            Some(4.0_f64),
            true,
            hozo_runtime::Duration(300_000_000_000),
            Some(s("lit")),
        ]
    );
}

#[test]
fn records_fill_every_field_of_the_model() {
    let (rec, app) = build();
    app.records(&s("n"), &email("e@x")).unwrap();
    assert_eq!(
        rec.take(),
        lines![
            Profile { name: s("n"), address: None },
            Account {
                id: s("1"),
                profile: Some(Profile { name: s("inner"), address: None }),
                email: email("e@x"),
            },
            Some(Profile {
                name: s("p"),
                address: Some(Address { city: s("c"), zip: None, tags: Vec::new() }),
            }),
            Labels(std::collections::BTreeMap::new()),
        ]
    );
}

#[test]
fn lists_align_each_item_to_the_item_type() {
    let (rec, app) = build();
    app.lists(&s("n"), &email("e@x")).unwrap();
    assert_eq!(
        rec.take(),
        lines![
            vec![s("n"), s("x")],
            Vec::<String>::new(),
            vec![Some(s("n")), None],
            Some(vec![s("n")]),
            vec![s("e@x")],
        ]
    );
}

#[test]
fn values_are_aligned_to_the_applied_type() {
    let (rec, app) = build();
    let emails = vec![email("a@x"), email("b@x")];
    let names = vec![s("p"), s("q")];
    app.aligns(&s("n"), &email("e@x"), &Some(email("m@x")), &emails, &names).unwrap();
    assert_eq!(
        rec.take(),
        lines![
            Some(s("n")),
            s("e@x"),
            Some(s("e@x")),
            Some(s("m@x")),
            vec![s("a@x"), s("b@x")],
            vec![Some(s("p")), Some(s("q"))],
            Some(names.clone()),
        ]
    );
    app.aligns(&s("n"), &email("e@x"), &None, &Vec::new(), &Vec::new()).unwrap();
    assert_eq!(rec.take()[3..6], lines![None::<String>, Vec::<String>::new(), Vec::<Option<String>>::new()]);
}

#[test]
fn values_in_a_type_cycle_are_boxed_and_unboxed() {
    let (rec, app) = build();
    let tail = node(30, None);
    let mid = node(20, Some(tail.clone()));
    let head = node(10, Some(mid.clone()));
    let prev = node(5, None);
    app.cycles(&head, &Some(prev.clone())).unwrap();
    assert_eq!(
        rec.take(),
        lines![
            Some(mid.clone()),
            node(1, Some(head.clone())),
            node(2, Some(prev.clone())),
            node(3, Some(mid.clone())),
            Some(20_i64),
            Some(tail.clone()),
        ]
    );
    app.cycles(&tail, &None).unwrap();
    assert_eq!(
        rec.take(),
        lines![
            None::<Node>,
            node(1, Some(tail.clone())),
            node(2, None),
            node(3, None),
            None::<i64>,
            None::<Node>,
        ]
    );
}

#[test]
fn a_path_through_an_optional_model_is_optional() {
    let (rec, app) = build();
    let full = account(Some(Profile { name: s("n"), address: Some(address()) }));
    assert_eq!(app.optional_paths(&full).unwrap(), Some(s("600")));
    assert_eq!(
        rec.take(),
        lines![Some(s("n")), Some(vec![s("home")]), Some(s("profile")), Some(s("kyoto"))]
    );
    let bare = account(Some(Profile { name: s("n"), address: None }));
    assert_eq!(app.optional_paths(&bare).unwrap(), None);
    assert_eq!(
        rec.take(),
        lines![Some(s("n")), None::<Vec<String>>, Some(s("profile")), None::<String>]
    );
    assert_eq!(app.optional_paths(&account(None)).unwrap(), None);
    assert_eq!(
        rec.take(),
        lines![None::<String>, None::<Vec<String>>, None::<String>, None::<String>]
    );
}

#[test]
fn a_literal_field_reads_as_its_literal() {
    let (rec, app) = build();
    app.literal_field(&Profile { name: s("n"), address: None }).unwrap();
    assert_eq!(rec.take(), lines![s("profile")]);
}

#[test]
fn a_coalesce_takes_the_fallback_only_when_the_value_is_absent() {
    let (rec, app) = build();
    let got = app.coalesces(&Some(s("nick")), &Some(s("other")), &s("name"), &Some(vec![s("t")])).unwrap();
    assert_eq!(got, "nick");
    assert_eq!(rec.take(), lines![s("nick"), Some(s("nick")), Some(s("nick")), s("t")]);

    let got = app.coalesces(&None, &Some(s("other")), &s("name"), &None).unwrap();
    assert_eq!(got, "other");
    assert_eq!(rec.take(), lines![s("none"), Some(s("other")), Some(s("name"))]);

    let got = app.coalesces(&None, &None, &s("name"), &None).unwrap();
    assert_eq!(got, "name");
    assert_eq!(rec.take(), lines![s("none"), None::<String>, Some(s("name"))]);
}

#[test]
fn a_value_put_in_a_union_position_is_wrapped_in_its_arm() {
    let (rec, app) = build();
    let relay = Relay { to: Contact::Unknown };
    let got = app.unions(&email("e@x"), &address(), &relay).unwrap();
    assert_eq!(got, Contact::Home(address()));
    assert_eq!(
        rec.take(),
        lines![
            Contact::Mail(email("e@x")),
            Contact::Home(Address { city: s("c"), zip: None, tags: Vec::new() }),
            Contact::Unknown,
            Contact::Via(Box::new(relay.clone())),
            Some(Contact::Home(address())),
            vec![Contact::Mail(email("e@x")), Contact::Home(address())],
            Contact::Mail(email("e@x")),
            Contact::Via(Box::new(relay.clone())),
        ]
    );
}

#[test]
fn an_int_literal_value_becomes_a_float() {
    let (rec, app) = build();
    let m = Measure { name: s("m") };
    assert_eq!(app.floats(&m, &Some(m.clone())).unwrap(), 3.0);
    assert_eq!(
        rec.take(),
        lines![3.0_f64, Some(3.0_f64), Some(3.0_f64), 3_i64, Some(3.0_f64), Some(3.0_f64)]
    );
    assert_eq!(app.floats(&m, &None).unwrap(), 3.0);
    assert_eq!(
        rec.take(),
        lines![3.0_f64, Some(3.0_f64), None::<f64>, 3_i64, Some(3.0_f64), None::<f64>]
    );
}

#[test]
fn a_state_read_only_for_a_literal_field_is_not_read() {
    let (rec, app) = build();
    // 読めば、OwnerState の get が panic する
    assert_eq!(app.owner_kind().unwrap(), "profile");
    assert_eq!(rec.take(), lines![s("profile")]);
}

#[test]
fn a_coalesce_can_be_a_method_receiver() {
    let (rec, app) = build();
    app.receivers(&Some(email("a@x")), &email("b@x"), &Some(email("c@x"))).unwrap();
    assert_eq!(rec.take(), lines![s("a@x"), Some(s("a@x"))]);
    app.receivers(&None, &email("b@x"), &Some(email("c@x"))).unwrap();
    assert_eq!(rec.take(), lines![s("b@x"), Some(s("c@x"))]);
    app.receivers(&None, &email("b@x"), &None).unwrap();
    assert_eq!(rec.take(), lines![s("b@x"), None::<String>]);
}

#[test]
fn types_of_another_namespace_are_built_by_their_path() {
    let (rec, app) = build();
    let card = Card { id: s("k") };
    app.far(&card).unwrap();
    assert_eq!(
        rec.take(),
        lines![Page::Ready(card.clone()), Card { id: s("c") }, Page::Ready(Card { id: s("d") })]
    );
}

#[test]
fn parameters_named_like_temporaries_are_passed_through() {
    let (rec, app) = build();
    app.temps(&Some(email("a@x")), &vec![email("b@x")]).unwrap();
    assert_eq!(rec.take(), lines![Some(s("a@x")), vec![s("b@x")]]);
}

#[test]
fn a_state_value_is_read_through_its_path() {
    let (rec, app) = build();
    assert_eq!(app.mine().unwrap(), None);
    *rec.me.borrow_mut() = Some(account(None));
    let ops: &dyn Ops = &app;
    assert_eq!(ops.mine().unwrap(), Some(s("u1")));
}
