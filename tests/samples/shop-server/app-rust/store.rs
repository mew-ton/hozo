//! 名前空間 store の op の振る舞いのテスト。人が書く。走らせるのは、`gen/rust/store`（`rust` の期待する出力）の `Impl` を、
//! メモリの上の状態の単位（このファイルの `Memory`）で組み立てたもの。
//!
//! 確かめるのは、仕様（store.hozo の read と効果と、その説明）から、保存先によらずに言えること。Go の側の同じテストは
//! `app/storetest`。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::{Date, DateTime, Error, TimeOfDay};
use shop_server::store::{Impl, NotificationsState, Ops, OrdersState, SessionsState, UsersState};
use shop_server::type_::{
    Email, EmailTaken, ItemId, Notification, Order, OrderId, OrderLine, Session, Token, User,
    UserId,
};

/// メモリの上の、四つの状態。一つの値が、四つの状態の単位を、すべて実装する。
#[derive(Default)]
struct Memory {
    users: RefCell<Vec<User>>,
    sessions: RefCell<Vec<Session>>,
    orders: RefCell<Vec<Order>>,
    notifications: RefCell<Vec<Notification>>,
}

impl UsersState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.users.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<User>, Error> {
        Ok(self.users.borrow().clone())
    }

    fn user_by_email(&self, email: &Email) -> Result<Option<User>, Error> {
        Ok(self
            .users
            .borrow()
            .iter()
            .find(|u| u.email == *email)
            .cloned())
    }

    fn user_by_id(&self, id: &UserId) -> Result<Option<User>, Error> {
        Ok(self.users.borrow().iter().find(|u| u.id == *id).cloned())
    }

    fn create_user(&self, user: &User) -> Result<(), Error> {
        let mut users = self.users.borrow_mut();
        if users
            .iter()
            .any(|u| u.email == user.email || u.id == user.id)
        {
            return Err(EmailTaken {}.into());
        }
        users.push(user.clone());
        Ok(())
    }
}

impl SessionsState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.sessions.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<Session>, Error> {
        Ok(self.sessions.borrow().clone())
    }

    fn session_by_token(&self, token: &Token) -> Result<Option<Session>, Error> {
        Ok(self
            .sessions
            .borrow()
            .iter()
            .find(|s| s.token == *token)
            .cloned())
    }

    fn create_session(&self, session: &Session) -> Result<(), Error> {
        self.sessions.borrow_mut().push(session.clone());
        Ok(())
    }

    fn delete_session(&self, token: &Token) -> Result<(), Error> {
        self.sessions.borrow_mut().retain(|s| s.token != *token);
        Ok(())
    }
}

impl OrdersState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.orders.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<Order>, Error> {
        Ok(self.orders.borrow().clone())
    }

    fn orders_of_user(&self, user_id: &UserId) -> Result<Vec<Order>, Error> {
        Ok(self
            .orders
            .borrow()
            .iter()
            .filter(|o| o.user_id == *user_id)
            .cloned()
            .collect())
    }

    fn latest_order_of(&self, user_id: &UserId) -> Result<Option<Order>, Error> {
        let orders = self.orders.borrow();
        Ok(orders
            .iter()
            .filter(|o| o.user_id == *user_id)
            .max_by_key(|o| o.placed_at)
            .cloned())
    }

    fn create_order(&self, order: &Order) -> Result<(), Error> {
        self.orders.borrow_mut().push(order.clone());
        Ok(())
    }
}

impl NotificationsState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.notifications.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<Notification>, Error> {
        Ok(self.notifications.borrow().clone())
    }

    fn notify_user(&self, notification: &Notification) -> Result<(), Error> {
        self.notifications.borrow_mut().push(notification.clone());
        Ok(())
    }
}

/// 一つの `Memory` を、四つの状態の単位として渡して、store を組み立てる。
fn store() -> (Rc<Memory>, Impl) {
    let memory = Rc::new(Memory::default());
    let ops = Impl::new(
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
    );
    (memory, ops)
}

fn user(id: &str, email: &str) -> User {
    User {
        id: UserId(id.into()),
        email: Email(email.into()),
        name: id.to_uppercase(),
        hash: format!("hash-{id}"),
    }
}

fn order(id: &str, user_id: &str, placed_at: &str) -> Order {
    Order {
        id: OrderId(id.into()),
        user_id: UserId(user_id.into()),
        lines: vec![OrderLine {
            item: ItemId("i1".into()),
            quantity: 2,
        }],
        placed_at: DateTime::parse(placed_at).unwrap(),
        deliver_on: Date::new(2026, 11, 21),
        deliver_from: TimeOfDay::new(9, 30, 0, 0),
    }
}

#[test]
fn find_user_returns_the_added_user() {
    let (_, store) = store();
    let alice = user("u1", "alice@example.com");
    store.add_user(&alice).unwrap();
    assert_eq!(store.find_user(&alice.email).unwrap(), Some(alice.clone()));
    assert_eq!(store.find_user_by_id(&alice.id).unwrap(), Some(alice));
    assert_eq!(
        store
            .find_user(&Email("nobody@example.com".into()))
            .unwrap(),
        None
    );
}

#[test]
fn add_user_throws_email_taken_for_the_same_email() {
    let (memory, store) = store();
    store.add_user(&user("u1", "alice@example.com")).unwrap();
    let err = store
        .add_user(&user("u2", "alice@example.com"))
        .unwrap_err();
    assert!(err.downcast_ref::<EmailTaken>().is_some());
    assert_eq!(err.fqn(), Some("type.EmailTaken"));
    assert_eq!(err.to_string(), "type.EmailTaken");
    assert_eq!(UsersState::get(&*memory).unwrap().len(), 1);
}

#[test]
fn sessions_are_found_until_removed() {
    let (memory, store) = store();
    let session = Session {
        token: Token("t1".into()),
        user_id: UserId("u1".into()),
        expires_at: DateTime::parse("2026-11-21T09:30:00Z").unwrap(),
    };
    store.add_session(&session).unwrap();
    assert_eq!(
        store.find_session(&session.token).unwrap(),
        Some(session.clone())
    );
    store.remove_session(&session.token).unwrap();
    assert_eq!(store.find_session(&session.token).unwrap(), None);
    assert!(SessionsState::is_empty(&*memory).unwrap());
}

#[test]
fn place_order_adds_the_order_and_the_notice() {
    let (memory, store) = store();
    let first = order("o1", "u1", "2026-11-20T09:00:00Z");
    let second = order("o2", "u1", "2026-11-21T09:00:00Z");
    let other = order("o3", "u2", "2026-11-22T09:00:00Z");
    for o in [&first, &second, &other] {
        let notice = Notification {
            user_id: o.user_id.clone(),
            message: format!("注文 {} を受けた", o.id.0),
        };
        store.place_order(o, &notice).unwrap();
    }
    assert_eq!(
        store.list_orders(&first.user_id).unwrap(),
        vec![first.clone(), second.clone()]
    );
    assert_eq!(store.latest_order(&first.user_id).unwrap(), Some(second));
    assert_eq!(store.latest_order(&UserId("u9".into())).unwrap(), None);
    assert_eq!(NotificationsState::get(&*memory).unwrap().len(), 3);
}

#[test]
fn record_notice_adds_one_notice() {
    let (memory, store) = store();
    let notice = Notification {
        user_id: UserId("u1".into()),
        message: "お知らせ".into(),
    };
    store.record_notice(&notice).unwrap();
    assert_eq!(NotificationsState::get(&*memory).unwrap(), vec![notice]);
    assert!(OrdersState::is_empty(&*memory).unwrap());
}

#[test]
fn ops_can_be_used_as_a_trait_object() {
    let (_, store) = store();
    let ops: Rc<dyn Ops> = Rc::new(store);
    ops.add_user(&user("u1", "alice@example.com")).unwrap();
    assert!(ops
        .find_user(&Email("alice@example.com".into()))
        .unwrap()
        .is_some());
}
