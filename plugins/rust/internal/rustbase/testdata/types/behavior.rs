//! 入力 types の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 確かめるのは、型が、約束 language.contracts.Base.JSON（plugins/language/spec/language.hozo）の形で、書け、読めることと、
//! 例外と、効果の定数。

use hozo_runtime::json::{from_str, to_string};
use hozo_runtime::{Date, DateTime, Duration, Error, TimeOfDay};
use rustbase_fixture::generated::app::{
    AdminId, Clock, Day, HttpCode, Id, Invalid, LimitExceeded, Plain, Public, Ratio, Renamed, Same,
    User, EFFECT_ADD_USER, EFFECT_DROP_HTTP_USER,
};
use rustbase_fixture::generated::type_::Address;

fn address() -> Address {
    Address {
        city: "京都".into(),
    }
}

fn user() -> User {
    User {
        id: Id("u1".into()),
        name: "A".into(),
        nick: None,
        tags: vec!["x".into()],
        born: DateTime::parse("2026-11-20T18:00:00+09:00").unwrap(),
        wait: None,
        birthday: Date::new(2000, 1, 2).unwrap(),
        wakes: TimeOfDay::new(7, 0, 0, 0),
        holidays: vec![Day(Date::new(2026, 12, 31).unwrap())],
        alarm: Clock(TimeOfDay::new(6, 30, 0, 0).unwrap()),
        score: 1.5,
        active: true,
        twice: None,
        extra: serde_json::json!({"k": [1, 2]}),
        home: address(),
        homes: None,
        home_town: "奈良".into(),
        type_: "guest".into(),
        http_status: Some(HttpCode(200)),
    }
}

const USER: &str = r#"{"id":"u1","name":"A","tags":["x"],"born":"2026-11-20T18:00:00+09:00","birthday":"2000-01-02","wakes":"07:00:00","holidays":["2026-12-31"],"alarm":"06:30:00","score":1.5,"active":true,"extra":{"k":[1,2]},"home":{"city":"京都"},"homeTown":"奈良","type":"guest","HTTPStatus":200}"#;

#[test]
fn a_model_writes_its_fields_in_order_with_the_names_of_the_spec() {
    assert_eq!(to_string(&user()).unwrap(), USER);
    assert_eq!(from_str::<User>(USER).unwrap(), user());
}

#[test]
fn optional_fields_are_left_out_when_none_and_read_null_as_none() {
    let mut with = user();
    with.nick = Some("a".into());
    with.wait = Some(Duration(1_500_000_000));
    with.homes = Some(vec![address()]);
    let json = to_string(&with).unwrap();
    assert!(json.contains(r#""nick":"a""#));
    assert!(json.contains(r#""homes":[{"city":"京都"}]"#));
    assert_eq!(from_str::<User>(&json).unwrap(), with);
    let nulls = USER.replace(r#""name":"A","#, r#""name":"A","nick":null,"homes":null,"#);
    assert_eq!(from_str::<User>(&nulls).unwrap(), user());
}

#[test]
fn a_missing_required_key_is_unreadable() {
    assert!(from_str::<User>(&USER.replace(r#""type":"guest","#, "")).is_err());
    assert!(from_str::<Address>("{}").is_err());
}

#[test]
fn a_scalar_is_the_json_of_its_base() {
    assert_eq!(to_string(&AdminId(Id("a".into()))).unwrap(), r#""a""#);
    assert_eq!(
        from_str::<AdminId>(r#""a""#).unwrap(),
        AdminId(Id("a".into()))
    );
    assert_eq!(to_string(&Ratio(0.5)).unwrap(), "0.5");
    assert!(from_str::<Id>("1").is_err());
    // 元が float でない scalar は、順序と、ハッシュを持つ
    assert!(Id("a".into()) < Id("b".into()));
}

#[test]
fn an_extended_model_is_its_own_struct() {
    let same = Same {
        city: "京都".into(),
    };
    assert_eq!(to_string(&same).unwrap(), r#"{"city":"京都"}"#);
    // User の JSON を、Public として読む: なくしたフィールド nick は、知らないキー。足したフィールド more は、要る
    let json = USER.replace(r#""name":"A","#, r#""name":"A","nick":"a","more":3,"#);
    let public = from_str::<Public>(&json).unwrap();
    assert_eq!(public.id, AdminId(Id("u1".into())));
    assert_eq!(public.more, 3);
    assert!(from_str::<Public>(USER).is_err());
    let renamed = from_str::<Renamed>(USER).unwrap();
    assert_eq!(renamed.home_town, "奈良");
}

#[test]
fn an_exception_becomes_an_error_and_keeps_its_arguments() {
    let plain: Error = Plain {}.into();
    assert_eq!(plain.fqn(), Some("app.Plain"));
    let invalid: Error = Invalid {
        reason: "bad".into(),
        at: Some(3),
    }
    .into();
    assert_eq!(invalid.fqn(), Some("app.Invalid"));
    assert_eq!(invalid.downcast_ref::<Invalid>().unwrap().at, Some(3));
    assert!(invalid.downcast_ref::<Plain>().is_none());
    let limit = LimitExceeded {
        retry_after: Duration(1),
        home: address(),
        user_ids: vec![Id("u1".into())],
    };
    assert_eq!(limit.clone(), limit);
}

#[test]
fn an_effect_constant_holds_the_fqn_of_the_effect() {
    assert_eq!(EFFECT_ADD_USER.0, "app.addUser");
    assert_eq!(EFFECT_DROP_HTTP_USER.0, "app.dropHTTPUser");
}

/// 約束 language.contracts.Base.ExceptionDisplay: 例外の表示は、FQN だけで、引数の値を入れない。
#[test]
fn the_display_of_an_exception_is_its_fqn_without_its_arguments() {
    let invalid: Error = Invalid {
        reason: "secret".into(),
        at: Some(3),
    }
    .into();
    assert_eq!(invalid.to_string(), "app.Invalid");
    assert!(!format!("{invalid:?}").contains("secret"));
    assert!(format!("{invalid:?}").contains("app.Invalid"));
}
