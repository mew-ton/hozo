//! 名前空間 type の型の、JSON の読み書きのテスト。人が書く。確かめるのは、`gen/rust/type_`（`rust` の期待する出力）の型が、
//! 約束 `language.contracts.Base.JSON`（plugins/language/spec/language.hozo）の形で、書け、読めること。

use hozo_runtime::json::{from_str, to_string};
use hozo_runtime::{Date, DateTime, TimeOfDay};
use shop_server::type_::{Email, ItemId, Order, OrderId, OrderLine, PublicUser, User, UserId};

fn order() -> Order {
    Order {
        id: OrderId("o1".into()),
        user_id: UserId("u1".into()),
        lines: vec![OrderLine {
            item: ItemId("i1".into()),
            quantity: 2,
        }],
        placed_at: DateTime::parse("2026-11-20T18:00:00.5+09:00").unwrap(),
        deliver_on: Date::new(2026, 11, 21),
        deliver_from: None,
    }
}

#[test]
fn a_scalar_is_the_json_of_its_base() {
    assert_eq!(
        to_string(&Email("alice@example.com".into())).unwrap(),
        r#""alice@example.com""#
    );
    assert_eq!(
        from_str::<Email>(r#""alice@example.com""#).unwrap(),
        Email("alice@example.com".into())
    );
    assert!(from_str::<Email>("1").is_err());
}

#[test]
fn a_model_is_an_object_in_the_order_of_its_fields() {
    let json = r#"{"id":"o1","userId":"u1","lines":[{"item":"i1","quantity":2}],"placedAt":"2026-11-20T18:00:00.5+09:00","deliverOn":"2026-11-21"}"#;
    assert_eq!(to_string(&order()).unwrap(), json);
    assert_eq!(from_str::<Order>(json).unwrap(), order());
}

#[test]
fn optional_fields_read_a_missing_key_and_null_as_none() {
    let mut want = order();
    want.deliver_on = None;
    want.deliver_from = TimeOfDay::new(9, 30, 0, 0);
    let json = r#"{"deliverFrom":"09:30:00","deliverOn":null,"placedAt":"2026-11-20T18:00:00.5+09:00","lines":[{"item":"i1","quantity":2}],"userId":"u1","id":"o1"}"#;
    assert_eq!(from_str::<Order>(json).unwrap(), want);
}

#[test]
fn an_array_reads_null_as_empty_and_unknown_keys_are_ignored() {
    let json = r#"{"id":"o1","userId":"u1","lines":null,"placedAt":"2026-11-20T09:00:00Z","note":{"x":[1,2]}}"#;
    let got = from_str::<Order>(json).unwrap();
    assert!(got.lines.is_empty());
    assert_eq!(got.deliver_on, None);
}

#[test]
fn a_missing_required_key_is_unreadable() {
    assert!(from_str::<Order>(r#"{"id":"o1","userId":"u1","lines":[]}"#).is_err());
    assert!(from_str::<User>(r#"{"id":"u1","email":"a@example.com","name":"A"}"#).is_err());
    assert!(from_str::<Order>("[]").is_err());
}

#[test]
fn an_extended_model_has_its_own_fields() {
    let public = PublicUser {
        id: UserId("u1".into()),
        email: Email("a@example.com".into()),
        name: "A".into(),
    };
    let json = r#"{"id":"u1","email":"a@example.com","name":"A"}"#;
    assert_eq!(to_string(&public).unwrap(), json);
    // User の JSON を、PublicUser として読むと、hash は、知らないキーとして読み飛ばす
    assert_eq!(
        from_str::<PublicUser>(r#"{"id":"u1","email":"a@example.com","name":"A","hash":"h"}"#)
            .unwrap(),
        public
    );
}
