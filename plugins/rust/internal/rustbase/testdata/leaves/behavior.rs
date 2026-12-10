//! 入力 leaves の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、にせものの葉（このファイルの Fake。Leaves と、二つの状態の単位を実装する）で組み立てたもの。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::Error;
use rusttest_crate::app::{
    Impl, InvalidCredentials, Leaves, LeavesState, Ops, Password, Unauthorized, User, UsersState,
};
use rusttest_crate::other::Denied;

#[derive(Default)]
struct Fake {
    users: RefCell<Vec<User>>,
    helped: RefCell<Vec<String>>,
}

impl Leaves for Fake {
    fn check_password(&self, user: &User, password: &Password) -> Result<(), Error> {
        if password.0 == user.name {
            Ok(())
        } else {
            Err(InvalidCredentials {}.into())
        }
    }

    fn normalize(&self, name: &String) -> Result<String, Error> {
        Ok(name.trim().to_lowercase())
    }

    fn http_get(&self, type_: &Option<String>) -> Result<Option<String>, Error> {
        Ok(type_.clone())
    }

    fn count_users(&self) -> Result<i64, Error> {
        Ok(self.users.borrow().len() as i64)
    }

    fn helper(&self, name: &String) -> Result<(), Error> {
        self.helped.borrow_mut().push(name.clone());
        Ok(())
    }

    fn outer(&self) -> Result<i64, Error> {
        Ok(self.users.borrow().len() as i64 + 100)
    }
}

impl UsersState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.users.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<User>, Error> {
        Ok(self.users.borrow().clone())
    }

    fn user_by_name(&self, name: &String) -> Result<Option<User>, Error> {
        Ok(self
            .users
            .borrow()
            .iter()
            .find(|u| u.name == *name)
            .cloned())
    }
}

impl LeavesState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(Vec::new())
    }
}

fn build() -> (Rc<Fake>, Impl) {
    let fake = Rc::new(Fake::default());
    fake.users.borrow_mut().push(User { name: "a".into() });
    let app = Impl::new(fake.clone(), fake.clone(), fake.clone());
    (fake, app)
}

#[test]
fn a_leaf_is_what_the_person_wrote() {
    let (_, app) = build();
    let user = User { name: "a".into() };
    app.check_password(&user, &Password("a".into())).unwrap();
    let err = app
        .check_password(&user, &Password("b".into()))
        .unwrap_err();
    assert!(err.downcast_ref::<InvalidCredentials>().is_some());
    assert_eq!(app.tidy(&" A ".to_string()).unwrap(), "a");
}

#[test]
fn a_wiring_calls_a_leaf_and_returns_its_failure() {
    let (_, app) = build();
    assert_eq!(
        app.find(&"a".to_string()).unwrap(),
        Some(User { name: "a".into() })
    );
    let user = User { name: "a".into() };
    app.check(&user, &Password("a".into())).unwrap();
    let err = app.check(&user, &Password("b".into())).unwrap_err();
    assert_eq!(err.fqn(), Some("app.InvalidCredentials"));
}

#[test]
fn an_op_that_returns_never_always_fails_with_its_exception() {
    let (_, app) = build();
    let ops: &dyn Ops = &app;
    let err = match ops.unauthorized() {
        Ok(never) => match never {},
        Err(err) => err,
    };
    assert_eq!(err.fqn(), Some("app.Unauthorized"));
    assert!(err.downcast_ref::<Unauthorized>().is_some());
}

#[test]
fn an_op_outside_the_unit_is_a_leaf() {
    let (fake, app) = build();
    app.run(&"x".to_string()).unwrap();
    assert_eq!(*fake.helped.borrow(), vec!["x".to_string()]);
    assert_eq!(app.via_outer().unwrap(), 101);
    let ops: &dyn Ops = &app;
    assert_eq!(ops.outer().unwrap(), 101);
}

#[test]
fn exceptions_of_another_namespace_are_named_by_their_path() {
    let denied: Error = Denied {}.into();
    assert_eq!(denied.fqn(), Some("other.Denied"));
}

/// Blank は、何も書いていない葉の実装: どのメソッドも、作ったままの中身（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ7 の
/// 「作ったままの中身」）を使う。
struct Blank;

impl Leaves for Blank {}

/// 書いていない葉は、まだ中身がないことを、葉の op の FQN で返す。仕様の例外ではない。
#[test]
fn an_unwritten_leaf_fails_with_its_fqn() {
    let err = Blank.normalize(&"x".to_string()).unwrap_err();
    assert_eq!(err.unwritten_fqn(), Some("app.normalize"));
    assert_eq!(err.fqn(), None);
    assert_eq!(err.to_string(), "app.normalize: まだ中身がない");
    assert_eq!(format!("{err:?}"), "Unwritten(app.normalize)");
    assert_eq!(
        Blank.http_get(&None).unwrap_err().unwritten_fqn(),
        Some("app.HTTPGet")
    );
}

/// 書いたメソッドだけが、作ったままの中身を置き換える。配線は、書いていない葉の失敗を、そのまま返す。
#[test]
fn a_wiring_returns_the_failure_of_an_unwritten_leaf() {
    struct Half;
    impl Leaves for Half {
        fn check_password(&self, _: &User, _: &Password) -> Result<(), Error> {
            Ok(())
        }
    }
    let fake = Rc::new(Fake::default());
    let app = Impl::new(Rc::new(Half), fake.clone(), fake.clone());
    let user = User { name: "a".into() };
    app.check(&user, &Password("b".into())).unwrap();
    let err = app.tidy(&" A ".to_string()).unwrap_err();
    assert_eq!(err.unwritten_fqn(), Some("app.normalize"));
}
