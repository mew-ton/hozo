use super::*;

pub(super) const LINE: &str = r#"{"kind":"line","id":7}"#;

// 同じキーを二度持つオブジェクトは、後の値を読む（RUST_REQ5）: 前の値を消した JSON と、同じ値に読む。型に照らして読むオブジェクトの、どれでも。plugins/go/runtime の
// json_test.go の TestUnmarshalJSONDuplicateKeys と、同じ場合（入力は、読む型に合わせて違う。前の値が型に合わない場合は、
// 基底によって違い、このテストの終わりで、別に確かめる）
#[test]
fn duplicate_keys_read_the_later_value() {
    fn later<T: Json + PartialEq + fmt::Debug>(text: &str, same: &str) {
        let want = from_str::<T>(same).unwrap_or_else(|e| panic!("前の値を消した JSON が読めない: {e}（入力 {same}）"));
        match from_str::<T>(text) {
            Ok(got) => assert_eq!(got, want, "{text}"),
            Err(e) => panic!("{e}（入力 {text}）"),
        }
    }
    // model（使うキー、省略可能なキー、リテラルの型のキー、逃がした字、知らないキー）
    for (text, same) in [
        (r#"{"kind":"line","id":1,"id":7}"#, r#"{"kind":"line","id":7}"#),
        (
            r#"{"kind":"line","id":7,"note":"a","note":null}"#,
            r#"{"kind":"line","id":7,"note":null}"#,
        ),
        (r#"{"kind":"line","kind":"line","id":7}"#, r#"{"kind":"line","id":7}"#),
        (r#"{"kind":"line","id":1,"\u0069d":7}"#, r#"{"kind":"line","id":7}"#),
        (r#"{"kind":"line","id":7,"future":1,"future":2}"#, r#"{"kind":"line","id":7}"#),
    ] {
        later::<Line>(text, same);
    }
    // 入れ子の model、配列の要素、省略可能な値、インデックスの model とその値
    later::<Doc>(
        &doc(r#"{"kind":"line","id":1,"id":7}"#, "0", "{}", "null"),
        &doc(LINE, "0", "{}", "null"),
    );
    later::<Vec<Point>>(r#"[{"x":1},{"x":2,"x":3}]"#, r#"[{"x":1},{"x":3}]"#);
    later::<Option<Point>>(r#"{"x":2,"x":3}"#, r#"{"x":3}"#);
    later::<BTreeMap<String, String>>(r#"{"k":"v","k":"w"}"#, r#"{"k":"w"}"#);
    later::<BTreeMap<String, String>>(r#"{"k":"v","\u006b":"w"}"#, r#"{"k":"w"}"#);
    later::<BTreeMap<i64, i64>>(r#"{"1":1,"1":2}"#, r#"{"1":2}"#);
    later::<BTreeMap<String, Point>>(r#"{"a":{"x":1,"x":2}}"#, r#"{"a":{"x":2}}"#);
    later::<Doc>(
        &doc(LINE, "0", r#"{"k":"v","k":"w"}"#, "null"),
        &doc(LINE, "0", r#"{"k":"w"}"#, "null"),
    );
    // unknown の値の中のオブジェクト（入れ子の中も）
    for (text, same) in [
        (r#"{"n":1,"n":2}"#, r#"{"n":2}"#),
        (r#"[1,{"a":[{"n":1,"n":2}]}]"#, r#"[1,{"a":[{"n":2}]}]"#),
        (r#"{"a":{"b":{"n":1,"\u006e":2}}}"#, r#"{"a":{"b":{"n":2}}}"#),
    ] {
        later::<serde_json::Value>(text, same);
        later::<Vec<serde_json::Value>>(&format!("[1,{text}]"), &format!("[1,{same}]"));
        later::<Doc>(&doc(LINE, text, "{}", "null"), &doc(LINE, same, "{}", "null"));
    }
    // union のアーム（決め手のキー、決め手でないキー、知らないキー）と、アームの中
    for (text, same) in [
        (r#"{"x":1,"x":2}"#, r#"{"x":2}"#),
        (r#"{"x":1,"z":1,"z":2}"#, r#"{"x":1}"#),
        (
            r#"{"kind":"line","id":7,"note":"a","note":"b"}"#,
            r#"{"kind":"line","id":7,"note":"b"}"#,
        ),
    ] {
        later::<Shape>(text, same);
        later::<Vec<Shape>>(&format!("[{text}]"), &format!("[{same}]"));
        later::<Doc>(&doc(LINE, "0", "{}", text), &doc(LINE, "0", "{}", same));
    }
    // 印のキー: アームは、後の値で決める（後の値が、どのアームの印でもなければ、読めない値）
    later::<Tagged>(r#"{"kind":"line","id":7,"id":8}"#, r#"{"kind":"line","id":8}"#);
    // 前の値で決めたのではないことは、誤りの文で分かる: 後の値がアームの印でなければ、アームが決まらず、後の値がアームの印
    // なら、アームは決まり、そのアームの型で、前の値を読めない
    for (text, want) in [
        (r#"{"kind":"line","kind":"other","id":7}"#, "アームが決まらない"),
        (r#"{"kind":"other","kind":"line","id":7}"#, "キー kind の値が"),
    ] {
        let e = from_str::<Tagged>(text).unwrap_err().to_string();
        assert!(e.contains(want), "{text}: {e}");
    }
    // 前の値も、その位置の型で読む: 型に合わなければ（リテラルの型のフィールドなら、値が違えば）、読めない値。基底 go は、
    // 前の値を読まずに捨てるので、ここは、基底によって違う
    for text in [r#"{"kind":"line","id":"x","id":7}"#, r#"{"kind":"other","kind":"line","id":7}"#] {
        assert!(from_str::<Line>(text).is_err(), "{text}");
        assert!(from_str::<Tagged>(text).is_err(), "{text}");
    }
    assert!(from_str::<BTreeMap<String, i64>>(r#"{"k":"x","k":1}"#).is_err());
    // 預かった値（union のアーム）の中の model も、後の値
    later::<Either>(
        &format!(r#"{{"line":{LINE},"data":0,"tags":{{}},"data":1}}"#),
        &format!(r#"{{"line":{LINE},"tags":{{}},"data":1}}"#),
    );
}

// 無視するキーの値の中は、見ない。大文字と小文字の違うキー、別のオブジェクトの同じ名前のキーは、別のキー。
#[test]
fn duplicate_keys_inside_ignored_values_are_not_looked_at() {
    let line = Line { id: 7, note: None };
    let ignored = r#"{"a":1,"a":2,"b":[{"c":1,"c":2}]}"#;
    assert_eq!(
        from_str::<Line>(&format!(
            r#"{{"future":{ignored},"kind":"line","id":7,"Id":1,"ID":{{"id":1,"id":2}}}}"#
        ))
        .unwrap(),
        line
    );
    // union のアームでも、アームの中の model でも、同じ
    assert_eq!(
        from_str::<Shape>(&format!(r#"{{"x":1,"z":{ignored}}}"#)).unwrap(),
        Shape::Point(Box::new(Point { x: 1 }))
    );
    let want = Doc {
        line: line.clone(),
        data: json!({"a": {"n": 1}, "b": {"n": 2}, "c": [{"n": 3}, {"n": 4}], "n": "{\"n\":1,\"n\":2}", "N": 5}),
        tags: BTreeMap::from([(String::from("k"), String::from("v")), (String::from("K"), String::from("v"))]),
        shape: Some(Shape::Point(Box::new(Point { x: 1 }))),
    };
    let text = format!(
        r#"{{"line":{{"kind":"line","id":7,"future":{ignored}}},"data":{data},"tags":{{"k":"v","K":"v"}},"shape":{{"x":1,"z":{ignored}}},"future":{ignored}}}"#,
        data = r#"{"a":{"n":1},"b":{"n":2},"c":[{"n":3},{"n":4}],"n":"{\"n\":1,\"n\":2}","N":5}"#,
    );
    assert_eq!(from_str::<Doc>(&text).unwrap(), want);
    assert_eq!(from_str::<Either>(&text).unwrap(), Either::Doc(Box::new(want.clone())));
    // 預かった値（union のアーム）から読んでも、JSON の文字列から読んだときと、同じ値
    assert_eq!(
        from_str::<Vec<Either>>(&format!("[{text}]")).unwrap(),
        vec![Either::Doc(Box::new(want))]
    );
    assert_eq!(
        from_str::<Tagged>(r#"{"id":7,"note":null,"kind":"line"}"#).unwrap(),
        Tagged::Line(line)
    );
}

// 預かった値（union のアーム）の中の、どの型も、JSON の文字列から読むときと、同じに読める。
#[test]
fn buffered_values_read_like_text() {
    fn both<T: Json + PartialEq + fmt::Debug>(text: &str) -> Option<T> {
        let direct = from_str::<T>(text).ok();
        let mut d = serde_json::Deserializer::from_str(text);
        let buffered = buffer(&mut d).ok().and_then(|v| v.read::<T, serde_json::Error>().ok());
        assert_eq!(direct, buffered, "{text}");
        direct
    }
    assert_eq!(both::<i64>("-9007199254740993"), Some(-9_007_199_254_740_993));
    assert_eq!(both::<i64>("1.5"), None);
    assert_eq!(both::<f64>("2"), Some(2.0));
    assert_eq!(both::<String>(r#""a\"b""#), Some(String::from("a\"b")));
    assert_eq!(both::<bool>("true"), Some(true));
    assert_eq!(both::<Option<i64>>("null"), Some(None));
    assert_eq!(both::<i64>("null"), None);
    assert_eq!(both::<Vec<Vec<i64>>>("[null,[1]]"), Some(vec![vec![], vec![1]]));
    assert_eq!(
        both::<Vec<Option<String>>>(r#"["a",null]"#),
        Some(vec![Some(String::from("a")), None])
    );
    assert_eq!(both::<serde_json::Value>("null"), None);
    assert_eq!(
        both::<serde_json::Value>(r#"{"a":[1,null,"x"]}"#),
        Some(json!({"a": [1, null, "x"]}))
    );
    assert_eq!(both::<Date>(r#""2026-11-21""#), Date::new(2026, 11, 21));
    assert_eq!(
        both::<BTreeMap<String, Vec<i64>>>(r#"{"a":null,"b":[1]}"#),
        Some(BTreeMap::from([(String::from("a"), vec![]), (String::from("b"), vec![1])]))
    );
    assert_eq!(
        both::<BTreeMap<i64, bool>>(r#"{"1":true,"-2":false}"#),
        Some(BTreeMap::from([(1, true), (-2, false)]))
    );
    assert_eq!(both::<BTreeMap<i64, bool>>(r#"{"01":true}"#), None);
    assert_eq!(both::<BTreeMap<i64, bool>>(r#"{"a":true}"#), None);
    assert_eq!(both::<Point>(r#"{"x":1,"y":{"x":1,"x":2}}"#), Some(Point { x: 1 }));
    assert_eq!(both::<Point>(r#"{"x":1,"x":2}"#), Some(Point { x: 2 }));
    assert_eq!(both::<Point>("[]"), None);
    assert_eq!(both::<Shape>(r#""any""#), Some(Shape::Any));
}

// serde の読み方を、そのまま使う型（人が、`Json` を手で書いて、中で、serde の型を読む形）。書く側は、ここでは、使わない。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Serde<T>(pub(super) T);

impl<T: for<'a> serde::Deserialize<'a>> Json for Serde<T> {
    fn write<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("書かない"))
    }

    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::deserialize(d).map(Serde)
    }
}

// serde の derive が出すのと同じ頼み方で読む enum: enum Plain { Unit, One(i64), Pair(i64, i64), Rec { x: i64 } }
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Plain {
    Unit,
    One(i64),
    Pair(i64, i64),
    Rec { x: i64 },
}

impl<'de> serde::Deserialize<'de> for Plain {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Pair;

        impl<'de> Visitor<'de> for Pair {
            type Value = Plain;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("二つの整数")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Plain, A::Error> {
                match (a.next_element()?, a.next_element()?) {
                    (Some(x), Some(y)) => Ok(Plain::Pair(x, y)),
                    _ => Err(de::Error::custom("二つない")),
                }
            }
        }

        struct Rec;

        impl<'de> Visitor<'de> for Rec {
            type Value = Plain;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("x を持つ表")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Plain, A::Error> {
                match a.next_entry::<String, i64>()? {
                    Some((key, x)) if key == "x" => Ok(Plain::Rec { x }),
                    _ => Err(de::Error::custom("x がない")),
                }
            }
        }

        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = Plain;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("enum Plain")
            }

            fn visit_enum<A: de::EnumAccess<'de>>(self, a: A) -> Result<Plain, A::Error> {
                use de::VariantAccess;
                let (name, variant) = a.variant::<String>()?;
                match name.as_str() {
                    "Unit" => variant.unit_variant().map(|()| Plain::Unit),
                    "One" => variant.newtype_variant().map(Plain::One),
                    "Pair" => variant.tuple_variant(2, Pair),
                    "Rec" => variant.struct_variant(&["x"], Rec),
                    _ => Err(de::Error::custom("知らないヴァリアント")),
                }
            }
        }

        d.deserialize_enum("Plain", &["Unit", "One", "Pair", "Rec"], V)
    }
}

// serde の derive が出すのと同じ頼み方で読む、一つの値を包む構造体: struct Wrap(i64);
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Wrap(pub(super) i64);

impl<'de> serde::Deserialize<'de> for Wrap {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = Wrap;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("struct Wrap")
            }

            fn visit_newtype_struct<D: serde::Deserializer<'de>>(self, d: D) -> Result<Wrap, D::Error> {
                serde::Deserialize::deserialize(d).map(Wrap)
            }
        }

        d.deserialize_newtype_struct("Wrap", V)
    }
}
