//! JSON の読み書き。形の約束は `plugins/language/spec/language.hozo` の `language.contracts.Base`、
//! 生成したコードの書き方は `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ5`。
//!
//! 基底は、model、scalar、union ごとに、[`Json`] の `impl` を出す。このモジュールは、基底が出さない型の `impl` と、
//! 生成した `impl` が呼ぶ関数と、読み書きの入口（[`to_string`]、[`to_vec`]、[`from_str`]、[`from_slice`]）を持つ。

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use crate::{Date, DateTime, Duration, TimeOfDay};

/// JSON に書け、JSON から読める型。
pub trait Json: Sized {
    /// 値を、JSON に書く。
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
    /// JSON から、値を読む。
    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error>;
}

/// serde の `Serialize`、`Deserialize` が要る所に、[`Json`] の型を置くための、包む型。`Of(<値>)` で包み、`.0` で取り出す。
#[derive(Debug, Clone, PartialEq)]
pub struct Of<T>(pub T);

impl<T: Json> serde::Serialize for Of<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.write(s)
    }
}

impl<'de, T: Json> serde::Deserialize<'de> for Of<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::read(d).map(Of)
    }
}

// 参照のまま、serde に渡す。
struct Ref<'a, T>(&'a T);

impl<T: Json> serde::Serialize for Ref<'_, T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.write(s)
    }
}

// serde が、要素やフィールドを読むときに、[`Json::read`] を呼ばせる。
struct Seed<T>(PhantomData<T>);

impl<'de, T: Json> de::DeserializeSeed<'de> for Seed<T> {
    type Value = T;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
        T::read(d)
    }
}

/// 値を、JSON の文字列にする。
pub fn to_string<T: Json>(v: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Ref(v))
}

/// 値を、JSON のバイト列にする。
pub fn to_vec<T: Json>(v: &T) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&Ref(v))
}

/// JSON の文字列から、値を読む。値の後ろに、空白でないものが続けば、誤り。
pub fn from_str<T: Json>(s: &str) -> Result<T, serde_json::Error> {
    let mut d = serde_json::Deserializer::from_str(s);
    let v = T::read(&mut d)?;
    d.end()?;
    Ok(v)
}

/// JSON のバイト列から、値を読む。値の後ろに、空白でないものが続けば、誤り。
pub fn from_slice<T: Json>(b: &[u8]) -> Result<T, serde_json::Error> {
    let mut d = serde_json::Deserializer::from_slice(b);
    let v = T::read(&mut d)?;
    d.end()?;
    Ok(v)
}

// ---- 基底が出さない型 ----

macro_rules! plain {
    ($($t:ty),*) => {$(
        impl Json for $t {
            fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                serde::Serialize::serialize(self, s)
            }

            fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                serde::Deserialize::deserialize(d)
            }
        }
    )*};
}

plain!(String, i64, f64, bool);

// 文字列の形を持つ型（日時）: 表示の形で書き、parse で読む。
macro_rules! text {
    ($($t:ty: $name:literal),*) => {$(
        impl Json for $t {
            fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }

            fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text: String = serde::Deserialize::deserialize(d)?;
                <$t>::parse(&text).ok_or_else(|| de::Error::custom(format!("{} の形でない: {:?}", $name, text)))
            }
        }
    )*};
}

text!(DateTime: "datetime", Date: "date", TimeOfDay: "time");

impl Json for Duration {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(self.0)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        serde::Deserialize::deserialize(d).map(Duration)
    }
}

/// `unknown` の値。`null` は、値がないことなので、読めない値（省略可能な `unknown` は、`Option` が、先に `None` と読む）。
impl Json for serde_json::Value {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(self, s)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
        if v.is_null() {
            return Err(de::Error::custom("null は、値がない"));
        }
        Ok(v)
    }
}

impl<T: Json> Json for Box<T> {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (**self).write(s)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::read(d).map(Box::new)
    }
}

/// `None` は、`null` と書く（フィールドの `None` は、[`write_optional`] が、キーごと省く）。`null` は、`None` と読む。
impl<T: Json> Json for Option<T> {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Some(v) => v.write(s),
            None => s.serialize_none(),
        }
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<T>(PhantomData<T>);

        impl<'de, T: Json> Visitor<'de> for V<T> {
            type Value = Option<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("値か null")
            }

            fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
                Ok(None)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
                Ok(None)
            }

            fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Option<T>, D::Error> {
                T::read(d).map(Some)
            }
        }

        d.deserialize_option(V(PhantomData))
    }
}

/// `null` も、空の配列と読む。
impl<T: Json> Json for Vec<T> {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(self.len()))?;
        for v in self {
            seq.serialize_element(&Ref(v))?;
        }
        seq.end()
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<T>(PhantomData<T>);

        impl<'de, T: Json> Visitor<'de> for V<T> {
            type Value = Vec<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("配列か null")
            }

            fn visit_none<E: de::Error>(self) -> Result<Vec<T>, E> {
                Ok(Vec::new())
            }

            fn visit_unit<E: de::Error>(self) -> Result<Vec<T>, E> {
                Ok(Vec::new())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Vec<T>, A::Error> {
                let mut out = Vec::new();
                while let Some(v) = a.next_element_seed(Seed::<T>(PhantomData))? {
                    out.push(v);
                }
                Ok(out)
            }
        }

        d.deserialize_any(V(PhantomData))
    }
}

/// インデックスの model の表。キーは、キーの型の文字列。
impl<K: Json + Ord, T: Json> Json for BTreeMap<K, T> {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(self.len()))?;
        for (k, v) in self {
            m.serialize_entry(&Ref(k), &Ref(v))?;
        }
        m.end()
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<K, T>(PhantomData<(K, T)>);

        impl<'de, K: Json + Ord, T: Json> Visitor<'de> for V<K, T> {
            type Value = BTreeMap<K, T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("オブジェクト")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<BTreeMap<K, T>, A::Error> {
                let mut out = BTreeMap::new();
                while let Some(k) = a.next_key_seed(Seed::<K>(PhantomData))? {
                    out.insert(k, a.next_value_seed(Seed::<T>(PhantomData))?);
                }
                Ok(out)
            }
        }

        d.deserialize_map(V(PhantomData))
    }
}

// ---- リテラルの JSON ----

// 生成したコードが書いたリテラルの JSON（`"\"core\""`、`"2"`、`"true"`）を、値にする。
// JSON として読めなければ、`None`（生成したコードの誤り。どの値とも、同じにならない）。
fn literal(json: &str) -> Option<serde_json::Value> {
    serde_json::from_str(json).ok()
}

// 値が、リテラルと同じか。数は、数として比べる（`2` は、`2.0` とも同じ）。どちらも整数なら、整数で比べる（2^53 を
// 超える隣の値を、同じにしない）。
fn same(v: &serde_json::Value, json: &str) -> bool {
    let Some(want) = literal(json) else {
        return false;
    };
    if let (Some(a), Some(b)) = (v.as_i64(), want.as_i64()) {
        return a == b;
    }
    if let (Some(a), Some(b)) = (v.as_u64(), want.as_u64()) {
        return a == b;
    }
    match (v.as_f64(), want.as_f64()) {
        (Some(a), Some(b)) => a == b,
        _ => *v == want,
    }
}

// ---- model を書く ----

/// model のオブジェクトを、書き始める。
pub fn begin_object<S: Serializer>(s: S) -> Result<S::SerializeMap, S::Error> {
    s.serialize_map(None)
}

/// 省略可能でないフィールドを書く。
pub fn write_field<M: SerializeMap, T: Json>(m: &mut M, key: &'static str, v: &T) -> Result<(), M::Error> {
    m.serialize_entry(key, &Ref(v))
}

/// 省略可能なフィールドを書く。値がなければ、キーを書かない。
pub fn write_optional<M: SerializeMap, T: Json>(m: &mut M, key: &'static str, v: &Option<T>) -> Result<(), M::Error> {
    match v {
        Some(v) => m.serialize_entry(key, &Ref(v)),
        None => Ok(()),
    }
}

/// リテラルの型のフィールドを書く。`json` は、リテラルの JSON。
pub fn write_literal<M: SerializeMap>(m: &mut M, key: &'static str, json: &'static str) -> Result<(), M::Error> {
    match literal(json) {
        Some(v) => m.serialize_entry(key, &v),
        None => Err(serde::ser::Error::custom(format!("リテラルの JSON が、読めない: {json}"))),
    }
}

/// model のオブジェクトを、書き終える。
pub fn end_object<M: SerializeMap>(m: M) -> Result<M::Ok, M::Error> {
    m.end()
}

/// リテラルの型のアームの値を書く。`json` は、リテラルの JSON。
pub fn write_literal_value<S: Serializer>(s: S, json: &'static str) -> Result<S::Ok, S::Error> {
    match literal(json) {
        Some(v) => serde::Serialize::serialize(&v, s),
        None => Err(serde::ser::Error::custom(format!("リテラルの JSON が、読めない: {json}"))),
    }
}

// ---- model を読む ----

/// model が実装する: キーごとの読み方。基底が、model ごとに `impl` を出す。
pub trait Object: Sized {
    /// model の FQN。読めない値の誤りの文に出る。
    const NAME: &'static str;

    /// オブジェクトのキーを、順に読んで、値を作る。
    fn read_fields<'de, A: MapAccess<'de>>(a: A) -> Result<Self, A::Error>;
}

/// model を読む。JSON が、オブジェクトでなければ、読めない値。
pub fn read_object<'de, T: Object, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    struct V<T>(PhantomData<T>);

    impl<'de, T: Object> Visitor<'de> for V<T> {
        type Value = T;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} のオブジェクト", T::NAME)
        }

        fn visit_map<A: MapAccess<'de>>(self, a: A) -> Result<T, A::Error> {
            T::read_fields(a)
        }
    }

    d.deserialize_map(V(PhantomData))
}

/// 次のキーを読む。もうなければ `None`。
pub fn next_key<'de, A: MapAccess<'de>>(a: &mut A) -> Result<Option<String>, A::Error> {
    a.next_key::<String>()
}

/// いま読んだキーの値を、フィールドの型で読む。
pub fn read_field<'de, A: MapAccess<'de>, T: Json>(a: &mut A) -> Result<T, A::Error> {
    a.next_value_seed(Seed::<T>(PhantomData))
}

/// いま読んだキーの値が、リテラル `json` と同じことを確かめる。違えば、読めない値。
pub fn read_literal<'de, A: MapAccess<'de>>(a: &mut A, key: &'static str, json: &'static str) -> Result<bool, A::Error> {
    let v: serde_json::Value = a.next_value()?;
    if same(&v, json) {
        Ok(true)
    } else {
        Err(de::Error::custom(format!("キー {key} の値が、{json} でない")))
    }
}

/// いま読んだキーの値を、読み飛ばす。
pub fn skip<'de, A: MapAccess<'de>>(a: &mut A) -> Result<(), A::Error> {
    a.next_value::<de::IgnoredAny>().map(|_| ())
}

/// 省略可能でないフィールドの値を取り出す。キーがなかったなら、読めない値。
pub fn required<T, E: de::Error>(v: Option<T>, key: &'static str) -> Result<T, E> {
    v.ok_or_else(|| de::Error::custom(format!("キー {key} がない")))
}

/// リテラルの型のフィールドのキーが、あったことを確かめる。なかったなら、読めない値。
pub fn required_literal<E: de::Error>(seen: bool, key: &'static str) -> Result<(), E> {
    if seen {
        Ok(())
    } else {
        Err(de::Error::custom(format!("キー {key} がない")))
    }
}

// ---- union を読む ----

/// union のアームの見分け方（`language.contracts.Base.UnionJSON`）。
#[derive(Debug, Clone, Copy)]
pub enum Arm {
    /// リテラルの型のアーム: JSON が、このリテラルと同じ値。
    Literal(&'static str),
    /// 印を持つ union の、model のアーム: 印のキーの値が、このリテラルと同じ。
    Tag(&'static str, &'static str),
    /// 印を持たない union の、model のアーム: 決め手のキーが、一つでもある。
    Keys(&'static [&'static str]),
}

/// 一度、預かった JSON の値。アームを決めてから、そのアームの型で読む。
pub struct Buffered(serde_json::Value);

/// JSON の値を、預かる。
pub fn buffer<'de, D: Deserializer<'de>>(d: D) -> Result<Buffered, D::Error> {
    serde::Deserialize::deserialize(d).map(Buffered)
}

impl Buffered {
    /// 預かった値のアームを、`arms`（union の宣言の順）の中の番号で返す。決まらなければ、読めない値。`name` は、union の FQN。
    pub fn arm<E: de::Error>(&self, name: &'static str, arms: &[Arm]) -> Result<usize, E> {
        let hit = match &self.0 {
            serde_json::Value::Object(o) => {
                let mut hits = arms.iter().enumerate().filter(|(_, arm)| match arm {
                    Arm::Tag(key, json) => o.get(*key).is_some_and(|v| same(v, json)),
                    Arm::Keys(keys) => keys.iter().any(|key| o.contains_key(*key)),
                    Arm::Literal(_) => false,
                });
                match (hits.next(), hits.next()) {
                    (Some((i, _)), None) => Some(i),
                    _ => None,
                }
            }
            serde_json::Value::Array(_) | serde_json::Value::Null => None,
            v => arms.iter().position(|arm| matches!(arm, Arm::Literal(json) if same(v, json))),
        };
        hit.ok_or_else(|| self.unreadable(name))
    }

    /// 預かった値を、型 `T` で読む。
    pub fn read<T: Json, E: de::Error>(&self) -> Result<T, E> {
        T::read(&self.0).map_err(de::Error::custom)
    }

    /// 読めない値の誤り。`name` は、union の FQN。
    pub fn unreadable<E: de::Error>(&self, name: &'static str) -> E {
        de::Error::custom(format!("{name}: アームが決まらない"))
    }
}

/// JSON から読めない union（`Base.UnionJSON` の条件を満たさないもの）の `read` の本体。いつも、読めない値。
pub fn unreadable<'de, T, D: Deserializer<'de>>(d: D, name: &'static str) -> Result<T, D::Error> {
    let _ = d;
    Err(de::Error::custom(format!("{name}: JSON から読めない union")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn core_types_round_trip() {
        assert_eq!(to_string(&String::from("a\"b")).unwrap(), r#""a\"b""#);
        assert_eq!(from_str::<String>(r#""x""#).unwrap(), "x");
        assert_eq!(to_string(&3_i64).unwrap(), "3");
        assert_eq!(from_str::<i64>("-9007199254740993").unwrap(), -9_007_199_254_740_993);
        assert!(from_str::<i64>("1.5").is_err());
        assert_eq!(from_str::<f64>("2").unwrap(), 2.0);
        assert_eq!(to_string(&f64::NAN).unwrap(), "null");
        assert!(from_str::<bool>("true").unwrap());
        assert_eq!(to_vec(&true).unwrap(), b"true");
        assert_eq!(from_slice::<i64>(b" 7 ").unwrap(), 7);
        assert!(from_str::<i64>("7 8").is_err());
    }

    #[test]
    fn time_types_use_their_text_forms() {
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
    fn arrays_read_null_as_empty_everywhere() {
        assert_eq!(from_str::<Vec<i64>>("null").unwrap(), Vec::<i64>::new());
        assert_eq!(from_str::<Vec<Vec<i64>>>("[null,[1]]").unwrap(), vec![vec![], vec![1]]);
        assert_eq!(to_string(&vec![Some(1_i64), None]).unwrap(), "[1,null]");
        assert!(from_str::<Vec<i64>>("3").is_err());
        assert_eq!(from_str::<Box<i64>>("3").unwrap(), Box::new(3));
    }

    #[test]
    fn index_tables_use_text_keys() {
        let mut table = BTreeMap::new();
        table.insert(2_i64, vec![String::from("b")]);
        table.insert(1_i64, Vec::new());
        assert_eq!(to_string(&table).unwrap(), r#"{"1":[],"2":["b"]}"#);
        assert_eq!(from_str::<BTreeMap<i64, Vec<String>>>(r#"{"2":["b"],"1":null}"#).unwrap(), table);
    }

    // 生成したコードと同じ書き方の model: model Line { kind: "line"; id: int; note: string?; }
    #[derive(Debug, Clone, PartialEq)]
    struct Line {
        id: i64,
        note: Option<String>,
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
    struct Point {
        x: i64,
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
    fn models_follow_the_contract() {
        let line = Line { id: 7, note: None };
        assert_eq!(to_string(&line).unwrap(), r#"{"kind":"line","id":7}"#);
        let full = Line {
            id: 7,
            note: Some(String::from("n")),
        };
        assert_eq!(to_string(&full).unwrap(), r#"{"kind":"line","id":7,"note":"n"}"#);
        // 知らないキーは読み飛ばし、null の省略可能は None、同じキーが二度あれば後の値
        assert_eq!(
            from_str::<Line>(r#"{"extra":{"a":[1]},"note":null,"id":1,"kind":"line","id":7}"#).unwrap(),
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
    fn literal_comparison() {
        // 読めないリテラルは、null とも、同じにならない。
        assert!(!same(&serde_json::Value::Null, "oops"));
        // 数は、数として比べる。大きい整数は、隣の値と、同じにならない。
        assert!(same(&serde_json::json!(2.0), "2"));
        assert!(same(&serde_json::json!(9007199254740992i64), "9007199254740992"));
        assert!(!same(&serde_json::json!(9007199254740993i64), "9007199254740992"));
    }

    // union Shape { Line: Line; Point: Point; Any: "any"; Two: 2; }（印を持たない: Line の決め手は、省略できないフィールド kind、id、Point の決め手は x）
    #[derive(Debug, Clone, PartialEq)]
    enum Shape {
        Line(Line),
        Point(Box<Point>),
        Any,
        Two,
    }

    const SHAPE_ARMS: &[Arm] = &[
        Arm::Keys(&["kind", "id"]),
        Arm::Keys(&["x"]),
        Arm::Literal("\"any\""),
        Arm::Literal("2"),
    ];

    impl Json for Shape {
        fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Self::Line(v) => Json::write(v, s),
                Self::Point(v) => Json::write(v, s),
                Self::Any => write_literal_value(s, "\"any\""),
                Self::Two => write_literal_value(s, "2"),
            }
        }

        fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            let v = buffer(d)?;
            let arm = v.arm("test.Shape", SHAPE_ARMS)?;
            match arm {
                0 => Ok(Self::Line(v.read()?)),
                1 => Ok(Self::Point(v.read()?)),
                2 => Ok(Self::Any),
                3 => Ok(Self::Two),
                _ => Err(v.unreadable("test.Shape")),
            }
        }
    }

    #[test]
    fn unions_pick_the_arm_from_the_value() {
        assert_eq!(to_string(&Shape::Point(Box::new(Point { x: 1 }))).unwrap(), r#"{"x":1}"#);
        assert_eq!(to_string(&Shape::Any).unwrap(), r#""any""#);
        assert_eq!(to_string(&Shape::Two).unwrap(), "2");
        assert_eq!(from_str::<Shape>(r#"{"x":1}"#).unwrap(), Shape::Point(Box::new(Point { x: 1 })));
        assert_eq!(
            from_str::<Shape>(r#"{"kind":"line","id":7}"#).unwrap(),
            Shape::Line(Line { id: 7, note: None })
        );
        assert_eq!(from_str::<Shape>(r#""any""#).unwrap(), Shape::Any);
        assert_eq!(from_str::<Shape>("2.0").unwrap(), Shape::Two);
        // 決め手が、二つのアームにある。どのアームにもない。リテラルが違う。配列。null
        for bad in [r#"{"x":1,"id":7}"#, r#"{"y":1}"#, r#""other""#, "3", "[]", "null", "true"] {
            assert!(from_str::<Shape>(bad).is_err(), "{bad}");
        }
        assert_eq!(from_str::<Vec<Shape>>(r#"["any",2]"#).unwrap(), vec![Shape::Any, Shape::Two]);
    }

    #[test]
    fn tags_pick_the_arm_by_the_tag_value() {
        let v = buffer(&json!({"kind": "list", "of": 1})).unwrap();
        let arms = [Arm::Tag("kind", "\"core\""), Arm::Tag("kind", "\"list\"")];
        assert_eq!(v.arm::<serde_json::Error>("t.Type", &arms).unwrap(), 1);
        let missing = buffer(&json!({"of": 1})).unwrap();
        assert!(missing.arm::<serde_json::Error>("t.Type", &arms).is_err());
        assert!(unreadable::<Shape, _>(&json!(1), "t.Type").is_err());
    }

    #[test]
    fn of_bridges_to_serde() {
        #[allow(dead_code)]
        fn needs_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de>>() {}
        needs_serde::<Of<Point>>();
        assert_eq!(serde_json::to_string(&Of(Point { x: 1 })).unwrap(), r#"{"x":1}"#);
        assert_eq!(serde_json::from_str::<Of<Point>>(r#"{"x":1}"#).unwrap().0, Point { x: 1 });
    }
}
