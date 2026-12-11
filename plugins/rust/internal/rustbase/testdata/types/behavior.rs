//! 入力 types の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 確かめるのは、型が、約束 language.contracts.Base.JSON（plugins/language/spec/language.hozo）の形で、書け、読めることと、
//! 例外と、効果の定数。

use hozo_runtime::json::{from_str, to_string};
use hozo_runtime::{Date, DateTime, Duration, Error, TimeOfDay};
use rusttest_crate::generated::app::{
    AdminId, Clock, Day, HttpCode, Id, Invalid, LimitExceeded, Plain, Public, Ratio, Renamed, Same,
    Stamp, User, EFFECT_ADD_USER, EFFECT_DROP_HTTP_USER,
};
use rusttest_crate::generated::type_::Address;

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

/// 値がないことと、空の配列は、別の値（約束 Base.JSON の「値がないことと、空の値」）: 空の配列の `T[]?` は、キーと `[]` を書き、読んでも、空の配列
#[test]
fn an_empty_optional_list_is_not_an_absent_one() {
    let mut empty = user();
    empty.homes = Some(vec![]);
    let json = to_string(&empty).unwrap();
    assert!(json.contains(r#""homes":[]"#), "{json}");
    assert_eq!(from_str::<User>(&json).unwrap().homes, Some(vec![]));
    assert!(!to_string(&user()).unwrap().contains(r#""homes""#));
    assert_eq!(from_str::<User>(USER).unwrap().homes, None);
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

// 約束 Base.JSON の datetime の行。plugins/go の入力 json の behavior_test.go の TestDatetimeFraction と、同じ値
#[test]
fn datetime_fractions_have_at_most_nine_digits() {
    for (value, ok) in [
        (r#""2026-01-02T03:04:05.123456789Z""#, true),
        (r#""2026-01-02T03:04:05.1234567890Z""#, false),
        (r#""2026-01-02T03:04:05.1234567891+09:00""#, false),
    ] {
        let json = USER.replace(r#""born":"2026-11-20T18:00:00+09:00""#, &format!(r#""born":{value}"#));
        assert_eq!(from_str::<User>(&json).is_ok(), ok, "born = {value}");
        assert_eq!(from_str::<Stamp>(value).is_ok(), ok, "Stamp {value}");
    }
}

// 約束 Base.JSON の datetime の行（決定 LANG_ADR161）: RFC 3339 でない形と、小文字の t、z、秒の 60 は、読めない値。
// plugins/go の入力 json の behavior_test.go の TestDatetimeForm と、同じ値
#[test]
fn datetime_outside_the_form_is_unreadable() {
    for value in [
        r#""2024-01-02T03:04:05,5Z""#,
        r#""2024-01-02T3:04:05Z""#,
        r#""2024-01-02T03:04:05+09:60""#,
        r#""2024-01-02T03:04:05+24:00""#,
        r#""2024-01-02t03:04:05z""#,
        r#""2024-01-02T03:04:60Z""#,
    ] {
        let json = USER.replace(r#""born":"2026-11-20T18:00:00+09:00""#, &format!(r#""born":{value}"#));
        assert!(from_str::<User>(&json).is_err(), "born = {value}");
        assert!(from_str::<Stamp>(value).is_err(), "Stamp {value}");
    }
}

// 約束 Base.JSON の float の行（決定 LANG_ADR159）。plugins/go の入力 json の behavior_test.go の TestNonFiniteFloats と、同じ値
#[test]
fn non_finite_floats_cannot_be_written() {
    for f in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut with = user();
        with.score = f;
        assert!(to_string(&with).is_err(), "score = {f}");
        assert!(to_string(&Ratio(f)).is_err(), "Ratio({f})");
    }
    for value in ["1e400", "-1e400"] {
        let json = USER.replace(r#""score":1.5"#, &format!(r#""score":{value}"#));
        assert!(from_str::<User>(&json).is_err(), "score = {value}");
    }
}

// 約束 Base.JSON の int と duration の行（決定 LANG_ADR157）。plugins/go の入力 json の behavior_test.go の TestIntegers と、同じ値
#[test]
fn integers_read_only_the_integer_form() {
    let with = |value: &str| {
        USER.replace(r#""HTTPStatus":200"#, &format!(r#""HTTPStatus":{value}"#))
            .replace(r#""name":"A","#, &format!(r#""name":"A","wait":{value},"#))
    };
    for (value, want) in [
        ("-0", 0),
        ("0", 0),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
    ] {
        let user = from_str::<User>(&with(value)).unwrap_or_else(|e| panic!("{value}: {e}"));
        assert_eq!(user.http_status, Some(HttpCode(want)), "{value}");
        assert_eq!(user.wait, Some(Duration(want)), "{value}");
    }
    for value in [
        "-0.0",
        "0.0",
        "1.0",
        "1e2",
        "-0e0",
        "9223372036854775808",
        "-9223372036854775809",
        r#""1""#,
    ] {
        assert!(from_str::<User>(&with(value)).is_err(), "{value}");
        assert!(from_str::<User>(&with("1").replace(r#""wait":1"#, &format!(r#""wait":{value}"#))).is_err(), "wait {value}");
    }
}

// unknown の中の数は、読んで書いても、字の並びが変わらない。変わってよいのは、指数の書き方（E と e、指数の前の +）だけ
// （決定 LANG_ADR157）。plugins/go の入力 json の behavior_test.go の TestUnknownNumbers と、同じ値
#[test]
fn unknown_numbers_keep_their_digits() {
    let exponent = |s: &str| s.replace('E', "e").replace("e+", "e");
    for value in [
        "123456789012345678901234567890",
        "-9223372036854775809",
        "9007199254740993",
        "1e400",
        "1E+2",
        "1e-400",
        "0.10",
        "-0",
        "-0.0",
        r#"[2.50,{"n":1.0}]"#,
    ] {
        let json = USER.replace(r#""extra":{"k":[1,2]}"#, &format!(r#""extra":{value}"#));
        let back = from_str::<User>(&json).unwrap_or_else(|e| panic!("extra = {value}: {e}"));
        let got = to_string(&back).unwrap();
        assert_eq!(exponent(&got), exponent(&json), "extra = {value}");
    }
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
