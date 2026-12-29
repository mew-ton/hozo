use super::*;

#[test]
pub(super) fn core_types_round_trip() {
    assert_eq!(to_string(&String::from("a\"b")).unwrap(), r#""a\"b""#);
    assert_eq!(from_str::<String>(r#""x""#).unwrap(), "x");
    assert_eq!(to_string(&3_i64).unwrap(), "3");
    assert_eq!(from_str::<i64>("-9007199254740993").unwrap(), -9_007_199_254_740_993);
    assert!(from_str::<i64>("1.5").is_err());
    assert_eq!(from_str::<f64>("2").unwrap(), 2.0);
    assert!(to_string(&f64::NAN).is_err());
    assert!(from_str::<bool>("true").unwrap());
    assert_eq!(to_vec(&true).unwrap(), b"true");
    assert_eq!(from_slice::<i64>(b" 7 ").unwrap(), 7);
    assert!(from_str::<i64>("7 8").is_err());
}

// 約束 `Base.JSON` の `datetime` の行。plugins/go/runtime の json_test.go の TestUnmarshalJSONDatetimeFraction と、同じ値
#[test]
pub(super) fn datetime_fractions_have_at_most_nine_digits() {
    for (text, nanos) in [
        (r#""2026-01-02T03:04:05Z""#, 0),
        (r#""2026-01-02T03:04:05.123456789Z""#, 123_456_789),
        (r#""2026-01-02T03:04:05.100+09:00""#, 100_000_000),
    ] {
        let at = from_str::<DateTime>(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(at.nanosecond(), nanos, "{text}");
    }
    for text in [
        r#""2026-01-02T03:04:05.1234567890Z""#,
        r#""2026-01-02T03:04:05.1234567891+09:00""#,
        r#""2026-01-02T03:04:05.Z""#,
    ] {
        assert!(from_str::<DateTime>(text).is_err(), "{text}");
    }
}

// 約束 `Base.JSON` の `datetime` の行: RFC 3339 でない形と、小文字の `t`、`z`、秒の `60` は、読めない値。
// plugins/go/runtime の json_test.go の TestUnmarshalJSONDatetimeForm と、同じ値
#[test]
pub(super) fn datetime_outside_the_form_is_unreadable() {
    for text in [
        r#""2024-01-02T03:04:05,5Z""#,
        r#""2024-01-02T3:04:05Z""#,
        r#""2024-01-02T03:04:05+09:60""#,
        r#""2024-01-02T03:04:05+24:00""#,
        r#""2024-01-02t03:04:05z""#,
        r#""2024-01-02T03:04:60Z""#,
    ] {
        assert!(from_str::<DateTime>(text).is_err(), "{text}");
    }
}

// 約束 `Base.JSON` の `float` の行。plugins/go/runtime の json_test.go の TestJSONNonFiniteFloats と、同じ値
#[test]
pub(super) fn non_finite_floats_cannot_be_written() {
    for f in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(to_string(&f).is_err(), "{f}");
        assert!(to_string(&vec![1.0, f]).is_err(), "{f}");
    }
    for text in ["1e400", "-1e400"] {
        assert!(from_str::<f64>(text).is_err(), "{text}");
    }
    assert_eq!(from_str::<f64>("1e-400").unwrap(), 0.0);
}

#[test]
pub(super) fn time_types_use_their_text_forms() {
    let t = DateTime::parse("2026-11-21T18:30:00.5+09:00").unwrap();
    assert_eq!(to_string(&t).unwrap(), r#""2026-11-21T18:30:00.5+09:00""#);
    assert_eq!(from_str::<DateTime>(r#""2026-11-21T18:30:00.5+09:00""#).unwrap(), t);
    assert_eq!(to_string(&Date::new(2026, 11, 21).unwrap()).unwrap(), r#""2026-11-21""#);
    assert_eq!(
        from_str::<TimeOfDay>(r#""09:30:00""#).unwrap(),
        TimeOfDay::new(9, 30, 0, 0).unwrap()
    );
    assert!(from_str::<Date>(r#""2026-02-30""#).is_err());
    assert!(from_str::<Date>("20261121").is_err());
    assert_eq!(to_string(&Duration(1_500_000_000)).unwrap(), "1500000000");
    assert_eq!(from_str::<Duration>("42").unwrap(), Duration(42));
}

#[test]
fn unknown_rejects_null_and_optional_reads_it_as_none() {
    assert_eq!(from_str::<serde_json::Value>(r#"{"a":[1]}"#).unwrap(), json!({"a": [1]}));
    assert!(from_str::<serde_json::Value>("null").is_err());
    assert_eq!(from_str::<Option<serde_json::Value>>("null").unwrap(), None);
    assert_eq!(from_str::<Option<i64>>("3").unwrap(), Some(3));
    assert_eq!(to_string(&None::<i64>).unwrap(), "null");
}

#[test]
pub(super) fn arrays_read_null_as_empty_everywhere() {
    assert_eq!(from_str::<Vec<i64>>("null").unwrap(), Vec::<i64>::new());
    assert_eq!(from_str::<Vec<Vec<i64>>>("[null,[1]]").unwrap(), vec![vec![], vec![1]]);
    assert_eq!(to_string(&vec![Some(1_i64), None]).unwrap(), "[1,null]");
    assert!(from_str::<Vec<i64>>("3").is_err());
    assert_eq!(from_str::<Box<i64>>("3").unwrap(), Box::new(3));
}

#[test]
pub(super) fn index_tables_use_text_keys() {
    let mut table = BTreeMap::new();
    table.insert(2_i64, vec![String::from("b")]);
    table.insert(1_i64, Vec::new());
    assert_eq!(to_string(&table).unwrap(), r#"{"1":[],"2":["b"]}"#);
    assert_eq!(from_str::<BTreeMap<i64, Vec<String>>>(r#"{"2":["b"],"1":null}"#).unwrap(), table);
}

// 生成したコードと同じ書き方の model: model Line { kind: "line"; id: int; note: string?; }
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    pub(super) id: i64,
    pub(super) note: Option<String>,
}

impl Json for Line {
    fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = begin_object(s)?;
        write_literal(&mut m, "kind", "\"line\"")?;
        write_field(&mut m, "id", &self.id)?;
        write_optional(&mut m, "note", &self.note)?;
        end_object(m)
    }

    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        read_object(d)
    }
}

impl Object for Line {
    const NAME: &'static str = "test.Line";

    fn read_fields<'de, A: serde::de::MapAccess<'de>>(mut a: A) -> Result<Self, A::Error> {
        let mut f0 = false;
        let mut f1 = None;
        let mut f2 = None;
        while let Some(key) = next_key(&mut a)? {
            match key.as_str() {
                "kind" => f0 = read_literal(&mut a, "kind", "\"line\"")?,
                "id" => f1 = Some(read_field(&mut a)?),
                "note" => f2 = read_field(&mut a)?,
                _ => skip(&mut a)?,
            }
        }
        required_literal(f0, "kind")?;
        Ok(Self {
            id: required(f1, "id")?,
            note: f2,
        })
    }
}

// model Point { x: int; }
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Point {
    pub(super) x: i64,
}

impl Json for Point {
    fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = begin_object(s)?;
        write_field(&mut m, "x", &self.x)?;
        end_object(m)
    }

    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        read_object(d)
    }
}

impl Object for Point {
    const NAME: &'static str = "test.Point";

    fn read_fields<'de, A: serde::de::MapAccess<'de>>(mut a: A) -> Result<Self, A::Error> {
        let mut f0 = None;
        while let Some(key) = next_key(&mut a)? {
            match key.as_str() {
                "x" => f0 = Some(read_field(&mut a)?),
                _ => skip(&mut a)?,
            }
        }
        Ok(Self { x: required(f0, "x")? })
    }
}

#[test]
pub(super) fn models_follow_the_contract() {
    let line = Line { id: 7, note: None };
    assert_eq!(to_string(&line).unwrap(), r#"{"kind":"line","id":7}"#);
    let full = Line {
        id: 7,
        note: Some(String::from("n")),
    };
    assert_eq!(to_string(&full).unwrap(), r#"{"kind":"line","id":7,"note":"n"}"#);
    // 知らないキーは読み飛ばし、null の省略可能は None
    assert_eq!(
        from_str::<Line>(r#"{"extra":{"a":[1]},"note":null,"kind":"line","id":7}"#).unwrap(),
        line
    );
    assert_eq!(from_str::<Line>(r#"{"kind":"line","id":7,"note":"n"}"#).unwrap(), full);
    for bad in [
        r#"{"id":7}"#,
        r#"{"kind":"other","id":7}"#,
        r#"{"kind":"line"}"#,
        r#"{"kind":"line","id":null}"#,
        "[]",
        "null",
    ] {
        assert!(from_str::<Line>(bad).is_err(), "{bad}");
    }
}

#[test]
pub(super) fn literal_comparison() {
    // 読めないリテラルは、null とも、同じにならない。
    assert!(!same(&serde_json::Value::Null, "oops"));
    // 数は、数として比べる。大きい整数は、隣の値と、同じにならない。
    assert!(same(&serde_json::json!(2.0), "2"));
    assert!(same(&serde_json::json!(9007199254740992i64), "9007199254740992"));
    assert!(!same(&serde_json::json!(9007199254740993i64), "9007199254740992"));
}
