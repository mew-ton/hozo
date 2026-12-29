use super::*;

// 預かった値（union のアーム）から読む値は、`serde_json::Value` から読む値と、同じ（預かる値が `serde_json::Value`
// だったときと、同じに読める）: serde の読み方の enum、一つの値を包む構造体、インデックスの表の、文字列でないキー。
#[test]
pub(super) fn buffered_values_read_like_serde_json_values() {
    fn both<T: for<'a> serde::Deserialize<'a> + PartialEq + fmt::Debug>(text: &str) -> Option<T> {
        let value: serde_json::Value = serde_json::from_str(text).unwrap();
        let want = T::deserialize(&value).ok();
        let mut d = serde_json::Deserializer::from_str(text);
        let got = buffer(&mut d).unwrap().read::<Serde<T>, serde_json::Error>().ok().map(|v| v.0);
        assert_eq!(got, want, "{text}");
        got
    }
    assert_eq!(both::<Plain>(r#""Unit""#), Some(Plain::Unit));
    assert_eq!(both::<Plain>(r#"{"Unit":null}"#), Some(Plain::Unit));
    assert_eq!(both::<Plain>(r#"{"One":7}"#), Some(Plain::One(7)));
    assert_eq!(both::<Plain>(r#"{"Pair":[1,2]}"#), Some(Plain::Pair(1, 2)));
    assert_eq!(both::<Plain>(r#"{"Rec":{"x":3}}"#), Some(Plain::Rec { x: 3 }));
    for bad in [
        r#""One""#,
        r#""Other""#,
        r#"{"Unit":1}"#,
        r#"{"One":"x"}"#,
        r#"{"Pair":{"x":1}}"#,
        r#"{"Pair":[1]}"#,
        r#"{"Rec":[3]}"#,
        r#"{"Rec":{"y":3}}"#,
        r#"{}"#,
        r#"{"One":7,"Unit":null}"#,
        "7",
        "[]",
        "null",
    ] {
        assert_eq!(both::<Plain>(bad), None, "{bad}");
    }
    assert_eq!(both::<Vec<Plain>>(r#"["Unit",{"One":1}]"#), Some(vec![Plain::Unit, Plain::One(1)]));
    assert_eq!(both::<Wrap>("7"), Some(Wrap(7)));
    assert_eq!(both::<Wrap>(r#""7""#), None);
    assert_eq!(both::<Option<Wrap>>("null"), Some(None));
    assert_eq!(both::<(i64, String)>(r#"[1,"a"]"#), Some((1, String::from("a"))));
    assert_eq!(both::<()>("null"), Some(()));
    assert_eq!(both::<()>("1"), None);
    assert_eq!(both::<char>(r#""a""#), Some('a'));
    assert_eq!(both::<u8>("300"), None);
    assert_eq!(both::<f32>("1.5"), Some(1.5));
    // インデックスの表のキー: 真偽、整数（幅ごと）、小数、enum、包む構造体、省略可能
    assert_eq!(
        both::<BTreeMap<bool, i64>>(r#"{"true":1,"false":2}"#),
        Some(BTreeMap::from([(true, 1), (false, 2)]))
    );
    assert_eq!(both::<BTreeMap<bool, i64>>(r#"{"yes":1}"#), None);
    assert_eq!(both::<BTreeMap<u8, i64>>(r#"{"7":1}"#), Some(BTreeMap::from([(7, 1)])));
    assert_eq!(both::<BTreeMap<u8, i64>>(r#"{"300":1}"#), None);
    assert_eq!(both::<BTreeMap<u8, i64>>(r#"{"-1":1}"#), None);
    assert_eq!(both::<BTreeMap<i32, i64>>(r#"{"-7":1}"#), Some(BTreeMap::from([(-7, 1)])));
    assert_eq!(both::<BTreeMap<i32, i64>>(r#"{"1.5":1}"#), None);
    assert_eq!(both::<BTreeMap<i32, i64>>(r#"{" 1":1}"#), None);
    assert_eq!(both::<BTreeMap<i32, i64>>(r#"{"1 ":1}"#), None);
    assert_eq!(both::<BTreeMap<i32, i64>>(r#"{"01":1}"#), None);
    assert_eq!(both::<BTreeMap<i32, i64>>(r#"{"":1}"#), None);
    assert_eq!(
        both::<BTreeMap<u64, i64>>(r#"{"18446744073709551615":1}"#),
        Some(BTreeMap::from([(u64::MAX, 1)]))
    );
    assert_eq!(
        both::<BTreeMap<i128, i64>>(r#"{"-170141183460469231731687303715884105728":1}"#),
        Some(BTreeMap::from([(i128::MIN, 1)]))
    );
    assert_eq!(both::<Vec<(f64, i64)>>("[[1.5,1]]"), Some(vec![(1.5, 1)]));
    assert_eq!(
        both::<BTreeMap<Plain, i64>>(r#"{"Unit":1}"#),
        Some(BTreeMap::from([(Plain::Unit, 1)]))
    );
    assert_eq!(both::<BTreeMap<Plain, i64>>(r#"{"One":1}"#), None);
    assert_eq!(both::<BTreeMap<Wrap, i64>>(r#"{"7":1}"#), Some(BTreeMap::from([(Wrap(7), 1)])));
    assert_eq!(
        both::<BTreeMap<Option<i64>, i64>>(r#"{"7":1}"#),
        Some(BTreeMap::from([(Some(7), 1)]))
    );
    assert_eq!(
        both::<BTreeMap<String, i64>>(r#"{"a\"b":1}"#),
        Some(BTreeMap::from([(String::from("a\"b"), 1)]))
    );
    // 小数のキー（順序を持たないので、表でなく、組の並びに読む）
    struct Floats;

    impl<'de> Visitor<'de> for Floats {
        type Value = Vec<(f64, i64)>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("小数のキーの表")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Vec<(f64, i64)>, A::Error> {
            let mut out = Vec::new();
            while let Some(entry) = a.next_entry()? {
                out.push(entry);
            }
            Ok(out)
        }
    }
    for text in [r#"{"-2e3":2,"1.5":1,"7":3}"#, r#"{"x":1}"#, r#"{"1.5x":1}"#] {
        let value: serde_json::Value = serde_json::from_str(text).unwrap();
        let want = serde::Deserializer::deserialize_map(&value, Floats).ok();
        let mut d = serde_json::Deserializer::from_str(text);
        let Buffered(tree) = buffer(&mut d).unwrap();
        let got = serde::Deserializer::deserialize_map(&tree, Floats).ok();
        assert_eq!(got, want, "{text}");
    }
}

// JSON の字に書いてある、キー `$serde_json::private::Number` で始まるオブジェクトは、`serde_json` の読み方のまま、数として
// 読む（RUST_REQ5）
#[test]
pub(super) fn an_object_starting_with_the_number_key_reads_as_a_number() {
    let one = r#"{"$serde_json::private::Number":"1.5"}"#;
    let seven = r#"{"$serde_json::private::Number":"7"}"#;
    // unknown: 値が数の字の文字列で、キーがそれ一つなら、その数。書くと、数
    let v = from_str::<serde_json::Value>(one).unwrap();
    assert_eq!(v, from_str::<serde_json::Value>("1.5").unwrap());
    assert_eq!(to_string(&v).unwrap(), "1.5");
    // unknown: 値が数の字でないか、後ろに別のキーが続けば、読めない値
    for text in [
        r#"{"$serde_json::private::Number":"abc"}"#,
        r#"{"$serde_json::private::Number":1}"#,
        r#"{"$serde_json::private::Number":"1.5","a":"b"}"#,
    ] {
        assert!(from_str::<serde_json::Value>(text).is_err(), "{text}");
    }
    // int: 値が、Rust の i64 の字（符号と数字だけ。頭の 0 も読む）で、キーがそれ一つなら、その整数
    assert_eq!(from_str::<i64>(seven).unwrap(), 7);
    for (value, want) in [("+7", 7), ("007", 7), ("-0", 0), ("-9223372036854775808", i64::MIN)] {
        let text = format!(r#"{{"$serde_json::private::Number":"{value}"}}"#);
        assert_eq!(from_str::<i64>(&text).unwrap(), want, "{text}");
    }
    for text in [
        one,
        r#"{"$serde_json::private::Number":"1e2"}"#,
        r#"{"$serde_json::private::Number":"9223372036854775808"}"#,
        r#"{"$serde_json::private::Number":"7","a":1}"#,
    ] {
        assert!(from_str::<i64>(text).is_err(), "{text}");
    }
    // そのほかの型は、その型の読み方のまま
    assert!(from_str::<f64>(one).is_err());
    assert!(from_str::<String>(one).is_err());
    assert!(from_str::<Point>(one).is_err());
    assert_eq!(
        from_str::<BTreeMap<String, String>>(one).unwrap(),
        BTreeMap::from([(String::from("$serde_json::private::Number"), String::from("1.5"))])
    );
    // union の値の中（預かった値）では、先に unknown として読む: 数になれば、その位置の型は、数が書いてあったときと同じに読む
    let buffered = |text: &str| buffer(&mut serde_json::Deserializer::from_str(text)).unwrap();
    assert_eq!(buffered(one).read::<f64, serde_json::Error>().unwrap(), 1.5);
    assert_eq!(buffered(seven).read::<i64, serde_json::Error>().unwrap(), 7);
    assert!(buffered(one).read::<String, serde_json::Error>().is_err());
    // 預かった数（書いてあった数でも、数として読んだオブジェクトでも）は、model と、インデックスの model の位置では、読めない値
    // （約束 language.contracts.Base.JSON: オブジェクトでなければ、読めない値）
    for text in ["1.5", "-0", "18446744073709551616", one] {
        assert!(
            buffered(text).read::<BTreeMap<String, String>, serde_json::Error>().is_err(),
            "{text}"
        );
        assert!(buffered(text).read::<Point, serde_json::Error>().is_err(), "{text}");
        assert!(
            buffered(text).read::<Vec<BTreeMap<String, String>>, serde_json::Error>().is_err(),
            "{text}"
        );
    }
    assert!(buffered("[1.5]")
        .read::<Vec<BTreeMap<String, String>>, serde_json::Error>()
        .is_err());
    // 最初のキーでなければ、ほかのオブジェクトと同じ
    assert_eq!(
        from_str::<serde_json::Value>(r#"{"a":"b","$serde_json::private::Number":"1.5"}"#).unwrap(),
        json!({"a": "b", "$serde_json::private::Number": "1.5"})
    );
}

// 数は、どこから読んでも、数（`serde_json` の feature `arbitrary_precision` で、数の表として届いても）:
// `unknown` に読んだ値は、`serde_json` が、じかに読んだ値と、同じ。
#[test]
pub(super) fn numbers_stay_numbers() {
    for text in [
        "1.5",
        "[1.5,2,-3,1e2,18446744073709551615,-9007199254740993]",
        r#"{"a":{"b":[0.1,{"c":2}]}}"#,
        r#"{"$serde_json::private::Number":"1.5"}"#,
        r#"[{"$serde_json::private::Number":"1.5","x":1}]"#,
        r#"[{"x":1,"$serde_json::private::Number":"1.5"}]"#,
    ] {
        // 数の表のキーで始まるオブジェクトは、`serde_json` も、読めないことがある: 読めるかどうかも、同じ
        let Ok(want) = serde_json::from_str::<serde_json::Value>(text) else {
            assert!(from_str::<serde_json::Value>(text).is_err(), "{text}");
            continue;
        };
        assert_eq!(from_str::<serde_json::Value>(text).unwrap(), want, "{text}");
        let mut d = serde_json::Deserializer::from_str(text);
        let buffered = buffer(&mut d).unwrap();
        assert_eq!(buffered.read::<serde_json::Value, serde_json::Error>().unwrap(), want, "{text}");
        // 預かった値を、もう一度、預かっても（union のアームの中の union）、同じ
        let Buffered(tree) = buffered;
        let again = buffer(&tree).unwrap();
        assert_eq!(again.read::<serde_json::Value, serde_json::Error>().unwrap(), want, "{text}");
    }
    assert_eq!(from_str::<Vec<f64>>("[1.5,2]").unwrap(), vec![1.5, 2.0]);
    assert_eq!(from_str::<Shape>("2.0").unwrap(), Shape::Two);
    assert_eq!(
        from_str::<Vec<Shape>>(r#"[2,{"x":1}]"#).unwrap(),
        vec![Shape::Two, Shape::Point(Box::new(Point { x: 1 }))]
    );
}

// 約束 `Base.JSON` の `int` と `duration` の行。union が預かった値からも、確かめる。plugins/go/runtime の
// json_test.go の TestUnmarshalJSONIntegers と、同じ値
#[test]
fn integers_read_only_the_integer_form() {
    fn both<T: Json>(text: &str) -> Option<T> {
        let direct = from_str::<T>(text).ok();
        let mut d = serde_json::Deserializer::from_str(text);
        let buffered = buffer(&mut d).ok().and_then(|v| v.read::<T, serde_json::Error>().ok());
        assert_eq!(direct.is_some(), buffered.is_some(), "{text}");
        direct
    }
    for (text, want) in [
        ("-0", 0),
        ("0", 0),
        ("7", 7),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
    ] {
        assert_eq!(both::<i64>(text), Some(want), "{text}");
        assert_eq!(both::<Duration>(text), Some(Duration(want)), "{text}");
    }
    for text in [
        "-0.0",
        "0.0",
        "1.0",
        "1e2",
        "-0e0",
        "9223372036854775808",
        "-9223372036854775809",
        r#""1""#,
        "01",
    ] {
        assert_eq!(both::<i64>(text), None, "{text}");
        assert_eq!(both::<Duration>(text), None, "{text}");
    }
}

// 約束 `Base.JSON` の `unknown` の行。union が預かった値の中でも、確かめる
#[test]
pub(super) fn unknown_numbers_keep_their_digits() {
    let exponent = |s: &str| s.replace('E', "e").replace("e+", "e");
    for text in [
        "123456789012345678901234567890",
        "-9223372036854775809",
        "9007199254740993",
        "1e400",
        "1E+2",
        "1e-400",
        "0.10",
        "-0",
        "-0.0",
        r#"{"a":[2.50,{"n":1.0}]}"#,
    ] {
        let direct = from_str::<serde_json::Value>(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(exponent(&to_string(&direct).unwrap()), exponent(text), "{text}");
        let mut d = serde_json::Deserializer::from_str(text);
        let buffered = buffer(&mut d).unwrap().read::<serde_json::Value, serde_json::Error>().unwrap();
        assert_eq!(exponent(&to_string(&buffered).unwrap()), exponent(text), "{text}");
    }
}

#[test]
fn of_bridges_to_serde() {
    #[allow(dead_code)]
    fn needs_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de>>() {}
    needs_serde::<Of<Point>>();
    assert_eq!(serde_json::to_string(&Of(Point { x: 1 })).unwrap(), r#"{"x":1}"#);
    assert_eq!(serde_json::from_str::<Of<Point>>(r#"{"x":1}"#).unwrap().0, Point { x: 1 });
}
