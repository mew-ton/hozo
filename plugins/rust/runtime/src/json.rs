//! JSON の読み書き。形の約束は `plugins/language/spec/language.hozo` の `language.contracts.Base`、
//! 生成したコードの書き方は `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ5`。
//!
//! 基底は、model、scalar、union ごとに、[`Json`] の `impl` を出す。このモジュールは、基底が出さない型の `impl` と、
//! 生成した `impl` が呼ぶ関数と、読み書きの入口（[`to_string`]、[`to_vec`]、[`from_str`]、[`from_slice`]）を持つ。

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, Serializer};
use std::collections::{BTreeMap, HashSet};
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

/// 値を、二つの空白で字下げした JSON の文字列にする（モジュール `cli` の表示が使う）。
pub(crate) fn to_string_pretty<T: Json>(v: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&Ref(v))
}

/// JSON の文字列から、値を読む。値の後ろに、空白でないものが続けば、誤り。
pub fn from_str<T: Json>(s: &str) -> Result<T, serde_json::Error> {
    check_text(s.as_bytes())?;
    let mut d = serde_json::Deserializer::from_str(s);
    d.disable_recursion_limit();
    let v = T::read(&mut d)?;
    d.end()?;
    Ok(v)
}

/// JSON のバイト列から、値を読む。値の後ろに、空白でないものが続けば、誤り。
pub fn from_slice<T: Json>(b: &[u8]) -> Result<T, serde_json::Error> {
    check_text(b)?;
    let mut d = serde_json::Deserializer::from_slice(b);
    d.disable_recursion_limit();
    let v = T::read(&mut d)?;
    d.end()?;
    Ok(v)
}

// 読める入れ子（配列とオブジェクト）の深さの上限（約束 `Base.JSON`。決定 LANG_ADR167）。
const MAX_DEPTH: usize = 128;

// 読む前に、JSON の全体の字を見て、128 段を超える入れ子と、片方だけのサロゲート（対にせずに逃がした `\ud800`〜`\udfff`）を、
// 誤りにする（約束 `Base.JSON` の「読めない JSON の字」。決定 RUST_ADR84）。`serde_json` が読み飛ばす値（無視するキーの値）の
// 中も、ここで見る。JSON として正しいかは、見ない: 正しくない JSON は、ここか `serde_json` の、どちらかが誤りにする（`\u` の
// 後ろが 16 進の 4 字でなければ、ここで見るのをやめ、`serde_json` に任せる。誤りの文は、どちらが先に止まるかで違う）。
fn check_text(b: &[u8]) -> Result<(), serde_json::Error> {
    use serde::de::Error as _;
    let hex4 = |at: usize| -> Option<u32> {
        let digits = std::str::from_utf8(b.get(at..at + 4)?).ok()?;
        u32::from_str_radix(digits, 16).ok()
    };
    let mut depth = 0usize;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'[' | b'{' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(serde_json::Error::custom(format!("JSON nested deeper than {MAX_DEPTH} levels")));
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                        if b.get(i) == Some(&b'u') {
                            let Some(r) = hex4(i + 1) else { return Ok(()) };
                            i += 4;
                            if (0xD800..=0xDFFF).contains(&r) {
                                // 上のサロゲートの直後に、逃がした下のサロゲートが続くときだけ、対
                                let paired = r <= 0xDBFF
                                    && b.get(i + 1..i + 3) == Some(b"\\u")
                                    && hex4(i + 3).is_some_and(|low| (0xDC00..=0xDFFF).contains(&low));
                                if !paired {
                                    return Err(serde_json::Error::custom(format!("lone surrogate \\u{r:04x} in JSON string")));
                                }
                                i += 6;
                            }
                        }
                    }
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    Ok(())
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

plain!(String, bool);

/// `float`: 数でない値（`NaN`、無限）は、書けない（誤りを返す。約束 `Base.JSON`。決定 LANG_ADR159）。
impl Json for f64 {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if !self.is_finite() {
            return Err(serde::ser::Error::custom(format!("数でない float は、JSON に書けない: {self}")));
        }
        s.serialize_f64(*self)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        serde::Deserialize::deserialize(d)
    }
}

/// `int`: 整数の形の数（小数点も指数も持たない数）だけを、64 ビットの範囲で読む。`-0` は 0（約束 `Base.JSON`。決定 LANG_ADR158）。
impl Json for i64 {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(*self)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = i64;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("64 ビットの範囲の、整数の形の数")
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<i64, E> {
                Ok(v)
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<i64, E> {
                i64::try_from(v).map_err(|_| de::Error::invalid_value(de::Unexpected::Unsigned(v), &self))
            }

            // キー `$serde_json::private::Number` 一つのオブジェクト（値は数の字。以下、数の表。`serde_json` の feature
            // `arbitrary_precision`。決定 RUST_ADR68）: 64 ビットに入らない整数、`-0`、小数点か指数を持つ数が、この形で届く。
            // 整数の形の字だけを読む
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<i64, A::Error> {
                if a.next_key::<String>()?.as_deref() != Some(NUMBER_KEY) {
                    return Err(de::Error::invalid_type(de::Unexpected::Map, &self));
                }
                let text: String = a.next_value()?;
                text.parse::<i64>()
                    .map_err(|_| de::Error::custom(format!("64 ビットの範囲の、整数の形の数でない: {text}")))
            }
        }

        d.deserialize_any(V)
    }
}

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
        i64::read(d).map(Duration)
    }
}

/// `unknown` の値。`null` は、値がないことなので、読めない値（省略可能な `unknown` は、`Option` が、先に `None` と読む）。
/// 中のオブジェクト（入れ子の中も）が、同じキーを二度持てば、読めない値。
impl Json for serde_json::Value {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(self, s)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Tree::read(d)?.unknown()?;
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

/// インデックスの model の表。キーは、キーの型の文字列。同じキーが二度あれば、読めない値。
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
                // キーは、字の並びで受けてから、キーの型で読む（JSON の文字列から読んでも、預かった値から読んでも、同じ読み方）
                while let Some(key) = a.next_key::<String>()? {
                    let k = K::read(TreeKey(&key)).map_err(de::Error::custom)?;
                    if out.contains_key(&k) {
                        return Err(de::Error::custom("同じキーが、二度ある"));
                    }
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

// 値が、リテラルと同じか。数は、10 進の数の値として、丸めずに比べる（[`number_key`]。約束 `Base.JSON` の、リテラルの型の行。
// 決定 LANG_ADR160）: `2` は、`2.0` とも `2e0` とも同じで、`2.0000000000000001` とは違う。
fn same(v: &serde_json::Value, json: &str) -> bool {
    let Some(want) = literal(json) else {
        return false;
    };
    match (v, &want) {
        (serde_json::Value::Number(a), serde_json::Value::Number(b)) => {
            matches!((number_key(&a.to_string()), number_key(&b.to_string())), (Some(a), Some(b)) if a == b)
        }
        _ => *v == want,
    }
}

// JSON の数の字 `n` を、値で比べるための形にする: 符号、頭と末尾の 0 を落とした数字の並び、10 の指数。同じ値の数は、同じ形に
// なる（`2`、`2.0`、`20e-1` は、どれも `+2e0`）。0 は、符号によらず `0`。指数が 64 ビットの整数に入らず、数字が残れば、`None`
// （どの値とも、同じにしない）。plugins/go/runtime の json.go の jsonNumberKey と、同じ計算。
fn number_key(n: &str) -> Option<String> {
    let (sign, n) = match n.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("+", n),
    };
    let lower = n.to_ascii_lowercase();
    let (mantissa, exp) = lower.split_once('e').unwrap_or((&lower, ""));
    let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let joined = format!("{whole}{frac}");
    let digits = joined.trim_start_matches('0');
    if digits.is_empty() {
        return Some(String::from("0"));
    }
    let e: i64 = if exp.is_empty() {
        0
    } else {
        exp.strip_prefix('+').unwrap_or(exp).parse().ok()?
    };
    let trimmed = digits.trim_end_matches('0');
    // 指数を、小数部の桁の分だけ下げ、落とした末尾の 0 の分だけ上げる（64 ビットを超えたら、None）
    let shift = (digits.len() - trimmed.len()) as i64 - frac.len() as i64;
    Some(format!("{sign}{trimmed}e{}", e.checked_add(shift)?))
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

/// model を読む。JSON が、オブジェクトでなければ、読めない値。同じキーが二度あれば（読み飛ばすキーでも）、読めない値:
/// `read_fields` に渡す `MapAccess` が、[`next_key`] のたびに、確かめる。
pub fn read_object<'de, T: Object, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    struct V<T>(PhantomData<T>);

    impl<'de, T: Object> Visitor<'de> for V<T> {
        type Value = T;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} のオブジェクト", T::NAME)
        }

        fn visit_map<A: MapAccess<'de>>(self, a: A) -> Result<T, A::Error> {
            T::read_fields(Unique {
                inner: a,
                seen: HashSet::new(),
            })
        }
    }

    d.deserialize_map(V(PhantomData))
}

// 読んだキーを覚えて、同じキーが二度あれば、読めない値にする `MapAccess`。比べるのは、JSON の文字列を読んだ後のキー。
// 値の中は、見ない。
struct Unique<A> {
    inner: A,
    seen: HashSet<String>,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Unique<A> {
    type Error = A::Error;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        let Some(key) = self.inner.next_key::<String>()? else {
            return Ok(None);
        };
        if self.seen.contains(&key) {
            return Err(de::Error::custom(format!("キー {key} が、二度ある")));
        }
        let v = seed.deserialize(de::value::StrDeserializer::new(&key))?;
        self.seen.insert(key);
        Ok(Some(v))
    }

    fn next_value_seed<V: de::DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        self.inner.next_value_seed(seed)
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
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

// 読んだままの JSON の値。オブジェクトは、キーと値を、書いてあった順に、同じキーが二度あっても、そのまま持つ:
// 同じキーを確かめるのは、型に照らして読むとき（[`read_object`]、インデックスの model、`unknown`）で、無視するキーの値の
// 中は、確かめない。`serde_json::Value` は、同じキーの、前の値を捨てるので、預かる値には、使えない。
enum Tree {
    // オブジェクトでも配列でもない値（文字列、数、真偽、null）
    Leaf(serde_json::Value),
    Array(Vec<Tree>),
    Object(Vec<(String, Tree)>),
}

impl Tree {
    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Tree, D::Error> {
        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = Tree;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON の値")
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Tree, E> {
                Ok(Tree::Leaf(v.into()))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Tree, E> {
                Ok(Tree::Leaf(v.into()))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Tree, E> {
                Ok(Tree::Leaf(v.into()))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Tree, E> {
                Ok(Tree::Leaf(v.into()))
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Tree, E> {
                Ok(Tree::Leaf(v.into()))
            }

            fn visit_string<E: de::Error>(self, v: String) -> Result<Tree, E> {
                Ok(Tree::Leaf(v.into()))
            }

            fn visit_none<E: de::Error>(self) -> Result<Tree, E> {
                Ok(Tree::Leaf(serde_json::Value::Null))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Tree, E> {
                Ok(Tree::Leaf(serde_json::Value::Null))
            }

            fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Tree, D::Error> {
                Tree::read(d)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Tree, A::Error> {
                let mut items = Vec::new();
                while let Some(v) = a.next_element_seed(TreeSeed)? {
                    items.push(v);
                }
                Ok(Tree::Array(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Tree, A::Error> {
                let mut entries = Vec::new();
                while let Some(key) = a.next_key::<String>()? {
                    if entries.is_empty() && key == NUMBER_KEY {
                        // `serde_json` の feature `arbitrary_precision`（決定 RUST_ADR68）: 数が、このキー一つの表として届く。
                        // 数に戻す（`serde_json::Value` の読み方と、同じ。決定 RUST_ADR33）
                        let text: String = a.next_value()?;
                        return match text.parse::<serde_json::Number>() {
                            Ok(n) => Ok(Tree::Leaf(serde_json::Value::Number(n))),
                            Err(e) => Err(de::Error::custom(e)),
                        };
                    }
                    entries.push((key, a.next_value_seed(TreeSeed)?));
                }
                Ok(Tree::Object(entries))
            }
        }

        d.deserialize_any(V)
    }

    // `unknown` の値にする。中のオブジェクト（入れ子の中も）が、同じキーを二度持てば、読めない値。
    fn unknown<E: de::Error>(self) -> Result<serde_json::Value, E> {
        match self {
            Tree::Leaf(v) => Ok(v),
            Tree::Array(items) => {
                let items: Result<Vec<_>, E> = items.into_iter().map(Tree::unknown).collect();
                items.map(serde_json::Value::Array)
            }
            Tree::Object(entries) => {
                let mut out = serde_json::Map::new();
                for (key, v) in entries {
                    if out.contains_key(&key) {
                        return Err(de::Error::custom(format!("キー {key} が、二度ある")));
                    }
                    out.insert(key, v.unknown()?);
                }
                Ok(serde_json::Value::Object(out))
            }
        }
    }

    // オブジェクトの、キー `key` の、最初の値。
    fn get<'a>(entries: &'a [(String, Tree)], key: &str) -> Option<&'a Tree> {
        entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

// `serde_json` の feature `arbitrary_precision`（決定 RUST_ADR68）で、数が届く表の、キー。
const NUMBER_KEY: &str = "$serde_json::private::Number";

struct TreeSeed;

impl<'de> de::DeserializeSeed<'de> for TreeSeed {
    type Value = Tree;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Tree, D::Error> {
        Tree::read(d)
    }
}

// 葉（文字列、数、真偽、null）を、型を名指しして読む頼みは、`serde_json::Value` の、同じ頼みに渡す。
macro_rules! leaf_as_value {
    ($($method:ident)*) => {$(
        fn $method<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
            match self {
                Tree::Leaf(leaf) => leaf.$method(v),
                _ => self.deserialize_any(v),
            }
        }
    )*};
}

// 預かった値から、読む。`serde_json::Value` から読むときと、同じ値に読める（決定 RUST_ADR33）: 違うのは、オブジェクトが、
// 同じキーを二度持てること（[`TreeEntries`] が、書いてあった順に、すべて渡す）だけ。
impl<'de> Deserializer<'de> for &'de Tree {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        match self {
            Tree::Leaf(serde_json::Value::Number(n)) => number_any(n, v),
            Tree::Leaf(leaf) => leaf.deserialize_any(v),
            Tree::Array(items) => v.visit_seq(TreeItems(items.iter())),
            Tree::Object(entries) => v.visit_map(TreeEntries {
                rest: entries.iter(),
                value: None,
            }),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        match self {
            Tree::Leaf(serde_json::Value::Null) => v.visit_none(),
            _ => v.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, serde_json::Error> {
        v.visit_newtype_struct(self)
    }

    // enum は、ヴァリアントの名前の文字列か、ヴァリアントの名前をキーにした、キー一つのオブジェクト。
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, serde_json::Error> {
        match self {
            Tree::Leaf(leaf) => leaf.deserialize_enum(name, variants, v),
            Tree::Object(entries) => match entries.as_slice() {
                [(variant, value)] => v.visit_enum(TreeEnum { variant, value }),
                _ => Err(de::Error::invalid_value(de::Unexpected::Map, &"キー一つのオブジェクト")),
            },
            Tree::Array(_) => Err(de::Error::invalid_type(de::Unexpected::Seq, &"文字列かオブジェクト")),
        }
    }

    leaf_as_value! {
        deserialize_bool deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64 deserialize_i128
        deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64 deserialize_u128 deserialize_f32 deserialize_f64
        deserialize_char deserialize_str deserialize_string deserialize_bytes deserialize_byte_buf deserialize_unit
    }

    serde::forward_to_deserialize_any! {
        unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

// 預かった数を、`serde_json` が、JSON の文字列から読むときと、同じ頼み方で渡す: 64 ビットに入る整数の形（`-0` を除く）は、
// 整数として、ほかは、字の並びのまま、数の表として（決定 RUST_ADR68）。`serde_json::Number` の読み方に任せると、`-0` が `0` に、
// 範囲を超える整数が 128 ビットの整数になり、字の並びが変わる。
fn number_any<'de, V: Visitor<'de>>(n: &serde_json::Number, v: V) -> Result<V::Value, serde_json::Error> {
    let text = n.to_string();
    if let Ok(u) = text.parse::<u64>() {
        return v.visit_u64(u);
    }
    if text != "-0" {
        if let Ok(i) = text.parse::<i64>() {
            return v.visit_i64(i);
        }
    }
    v.visit_map(de::value::MapDeserializer::new(std::iter::once((NUMBER_KEY, text))))
}

// キー一つのオブジェクトで書いた enum の値: キーが、ヴァリアントの名前。
struct TreeEnum<'de> {
    variant: &'de str,
    value: &'de Tree,
}

impl<'de> de::EnumAccess<'de> for TreeEnum<'de> {
    type Error = serde_json::Error;
    type Variant = TreeVariant<'de>;

    fn variant_seed<V: de::DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, TreeVariant<'de>), serde_json::Error> {
        let name = seed.deserialize(de::value::BorrowedStrDeserializer::new(self.variant))?;
        Ok((name, TreeVariant(self.value)))
    }
}

struct TreeVariant<'de>(&'de Tree);

impl<'de> de::VariantAccess<'de> for TreeVariant<'de> {
    type Error = serde_json::Error;

    fn unit_variant(self) -> Result<(), serde_json::Error> {
        serde::Deserialize::deserialize(self.0)
    }

    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, serde_json::Error> {
        seed.deserialize(self.0)
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, v: V) -> Result<V::Value, serde_json::Error> {
        match self.0 {
            Tree::Array(items) if items.is_empty() => v.visit_unit(),
            Tree::Array(items) => v.visit_seq(TreeItems(items.iter())),
            _ => Err(de::Error::custom("組のヴァリアントの値が、配列でない")),
        }
    }

    fn struct_variant<V: Visitor<'de>>(self, _: &'static [&'static str], v: V) -> Result<V::Value, serde_json::Error> {
        match self.0 {
            Tree::Object(_) => self.0.deserialize_any(v),
            _ => Err(de::Error::custom("フィールドを持つヴァリアントの値が、オブジェクトでない")),
        }
    }
}

struct TreeItems<'de>(std::slice::Iter<'de, Tree>);

impl<'de> SeqAccess<'de> for TreeItems<'de> {
    type Error = serde_json::Error;

    fn next_element_seed<T: de::DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, serde_json::Error> {
        self.0.next().map(|item| seed.deserialize(item)).transpose()
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

struct TreeEntries<'de> {
    rest: std::slice::Iter<'de, (String, Tree)>,
    value: Option<&'de Tree>,
}

impl<'de> MapAccess<'de> for TreeEntries<'de> {
    type Error = serde_json::Error;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, serde_json::Error> {
        let Some((key, value)) = self.rest.next() else {
            return Ok(None);
        };
        self.value = Some(value);
        seed.deserialize(TreeKey(key)).map(Some)
    }

    fn next_value_seed<V: de::DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, serde_json::Error> {
        match self.value.take() {
            Some(value) => seed.deserialize(value),
            None => Err(de::Error::custom("キーより先に、値を読んだ")),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.rest.len())
    }
}

// キーを、数として読む頼み: キーの文字を、JSON の数として読んで渡す。数の前後に、ほかの字があれば、読めない値。
macro_rules! key_as_number {
    ($($method:ident)*) => {$(
        fn $method<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
            let starts = matches!(self.0.as_bytes().first(), Some(b'0'..=b'9' | b'-'));
            if !starts || self.0.ends_with([' ', '\t', '\n', '\r']) {
                return Err(de::Error::custom(format!("キー {:?} が、数でない", self.0)));
            }
            let mut d = serde_json::Deserializer::from_str(self.0);
            let out = (&mut d).$method(v)?;
            d.end()?;
            Ok(out)
        }
    )*};
}

// 預かったオブジェクトのキー。`serde_json::Value` のオブジェクトのキーと、同じに読める（決定 RUST_ADR33）: 文字列のほか、
// 数、真偽、省略可能、一つの値を包む構造体、enum（ヴァリアントの名前）として読む頼みに、答える。
struct TreeKey<'de>(&'de str);

impl<'de> Deserializer<'de> for TreeKey<'de> {
    type Error = serde_json::Error;

    // 数の字のキーは、JSON の数として渡す（整数のキーを、`i64` の `Json::read` が読む）。ほかは、文字列
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        let starts = matches!(self.0.as_bytes().first(), Some(b'0'..=b'9' | b'-'));
        if starts && !self.0.ends_with([' ', '\t', '\n', '\r']) && self.0.parse::<serde_json::Number>().is_ok() {
            let mut d = serde_json::Deserializer::from_str(self.0);
            let out = (&mut d).deserialize_any(v)?;
            d.end()?;
            return Ok(out);
        }
        v.visit_borrowed_str(self.0)
    }

    fn deserialize_str<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        v.visit_borrowed_str(self.0)
    }

    fn deserialize_string<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        v.visit_borrowed_str(self.0)
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        v.visit_borrowed_str(self.0)
    }

    key_as_number! {
        deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64 deserialize_i128
        deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64 deserialize_u128 deserialize_f32 deserialize_f64
    }

    fn deserialize_bool<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        match self.0 {
            "true" => v.visit_bool(true),
            "false" => v.visit_bool(false),
            _ => Err(de::Error::invalid_type(de::Unexpected::Str(self.0), &v)),
        }
    }

    // キーに、null は、ない。
    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, serde_json::Error> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, serde_json::Error> {
        de::value::BorrowedStrDeserializer::new(self.0).deserialize_enum(name, variants, v)
    }

    serde::forward_to_deserialize_any! {
        char bytes byte_buf unit unit_struct seq tuple tuple_struct map struct ignored_any
    }
}

/// 一度、預かった JSON の値。アームを決めてから、そのアームの型で読む。同じキーを二度持つオブジェクトも、そのまま預かり、
/// アームの型で読むときに、読めない値になる。
pub struct Buffered(Tree);

/// JSON の値を、預かる。
pub fn buffer<'de, D: Deserializer<'de>>(d: D) -> Result<Buffered, D::Error> {
    Tree::read(d).map(Buffered)
}

impl Buffered {
    /// 預かった値のアームを、`arms`（union の宣言の順）の中の番号で返す。決まらなければ、読めない値。`name` は、union の FQN。
    /// 同じキーが二度あれば、最初の値で決める（その値は、アームの型で読むときに、読めない値になる）。
    pub fn arm<E: de::Error>(&self, name: &'static str, arms: &[Arm]) -> Result<usize, E> {
        let hit = match &self.0 {
            Tree::Object(o) => {
                let mut hits = arms.iter().enumerate().filter(|(_, arm)| match arm {
                    Arm::Tag(key, json) => matches!(Tree::get(o, key), Some(Tree::Leaf(v)) if same(v, json)),
                    Arm::Keys(keys) => keys.iter().any(|key| Tree::get(o, key).is_some()),
                    Arm::Literal(_) => false,
                });
                match (hits.next(), hits.next()) {
                    (Some((i, _)), None) => Some(i),
                    _ => None,
                }
            }
            Tree::Array(_) | Tree::Leaf(serde_json::Value::Null) => None,
            Tree::Leaf(v) => arms.iter().position(|arm| matches!(arm, Arm::Literal(json) if same(v, json))),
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
        assert!(to_string(&f64::NAN).is_err());
        assert!(from_str::<bool>("true").unwrap());
        assert_eq!(to_vec(&true).unwrap(), b"true");
        assert_eq!(from_slice::<i64>(b" 7 ").unwrap(), 7);
        assert!(from_str::<i64>("7 8").is_err());
    }

    // 約束 `Base.JSON` の `datetime` の行。plugins/go/runtime の json_test.go の TestUnmarshalJSONDatetimeFraction と、同じ値
    #[test]
    fn datetime_fractions_have_at_most_nine_digits() {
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

    // 約束 `Base.JSON` の `datetime` の行（決定 LANG_ADR161）: RFC 3339 でない形と、小文字の `t`、`z`、秒の `60` は、読めない値。
    // plugins/go/runtime の json_test.go の TestUnmarshalJSONDatetimeForm と、同じ値
    #[test]
    fn datetime_outside_the_form_is_unreadable() {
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

    // 約束 `Base.JSON` の `float` の行（決定 LANG_ADR159）。plugins/go/runtime の json_test.go の TestJSONNonFiniteFloats と、同じ値
    #[test]
    fn non_finite_floats_cannot_be_written() {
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
    fn literal_comparison() {
        // 読めないリテラルは、null とも、同じにならない。
        assert!(!same(&serde_json::Value::Null, "oops"));
        // 数は、数として比べる。大きい整数は、隣の値と、同じにならない。
        assert!(same(&serde_json::json!(2.0), "2"));
        assert!(same(&serde_json::json!(9007199254740992i64), "9007199254740992"));
        assert!(!same(&serde_json::json!(9007199254740993i64), "9007199254740992"));
    }

    // 約束 `Base.JSON` の、リテラルの型の行（決定 LANG_ADR160）。plugins/go/runtime の json_test.go の
    // TestJSONSameComparesNumbersExactly と、同じ値
    #[test]
    fn literal_numbers_are_compared_exactly() {
        let read = |text: &str| from_str::<serde_json::Value>(text).unwrap();
        for (text, literal) in [
            (r#"2"#, "2"),
            (r#"2.0"#, "2"),
            (r#"2e0"#, "2"),
            (r#"20e-1"#, "2"),
            (r#"0.50"#, "0.5"),
            (r#"5E-1"#, "0.5"),
            (r#"-0"#, "0"),
            (r#"0e99999999999999999999"#, "0"),
            (r#"9007199254740993"#, "9007199254740993"),
            (r#"123456789012345678901234567890"#, "123456789012345678901234567890"),
        ] {
            assert!(same(&read(text), literal), "{text} と {literal}");
        }
        for (text, literal) in [
            (r#"9007199254740993"#, "9007199254740992"),
            (r#"9007199254740993.0"#, "9007199254740992"),
            (r#"2.0000000000000001"#, "2"),
            (r#"0.50000000000000001"#, "0.5"),
            (r#"123456789012345678901234567891"#, "123456789012345678901234567890"),
            (r#"-2"#, "2"),
            (r#"1e99999999999999999999"#, "1"),
            (r#""2""#, "2"),
            (r#"true"#, "1"),
        ] {
            assert!(!same(&read(text), literal), "{text} と {literal}");
        }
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

    // 生成したコードと同じ書き方の model: model Doc { line: Line; data: unknown; tags: Tags; shape: Shape?; }
    // （Tags は、インデックスの model { [name: string]: string; }）
    #[derive(Debug, Clone, PartialEq)]
    struct Doc {
        line: Line,
        data: serde_json::Value,
        tags: BTreeMap<String, String>,
        shape: Option<Shape>,
    }

    impl Json for Doc {
        fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let mut m = begin_object(s)?;
            write_field(&mut m, "line", &self.line)?;
            write_field(&mut m, "data", &self.data)?;
            write_field(&mut m, "tags", &self.tags)?;
            write_optional(&mut m, "shape", &self.shape)?;
            end_object(m)
        }

        fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            read_object(d)
        }
    }

    impl Object for Doc {
        const NAME: &'static str = "test.Doc";

        fn read_fields<'de, A: serde::de::MapAccess<'de>>(mut a: A) -> Result<Self, A::Error> {
            let mut f0 = None;
            let mut f1 = None;
            let mut f2 = None;
            let mut f3 = None;
            while let Some(key) = next_key(&mut a)? {
                match key.as_str() {
                    "line" => f0 = Some(read_field(&mut a)?),
                    "data" => f1 = Some(read_field(&mut a)?),
                    "tags" => f2 = Some(read_field(&mut a)?),
                    "shape" => f3 = read_field(&mut a)?,
                    _ => skip(&mut a)?,
                }
            }
            Ok(Self {
                line: required(f0, "line")?,
                data: required(f1, "data")?,
                tags: required(f2, "tags")?,
                shape: f3,
            })
        }
    }

    // union Either { Doc: Doc; Point: Point; }（印を持たない: Doc の決め手は line、data、tags、Point の決め手は x）
    #[derive(Debug, Clone, PartialEq)]
    enum Either {
        Doc(Box<Doc>),
        Point(Point),
    }

    impl Json for Either {
        fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Self::Doc(v) => Json::write(v, s),
                Self::Point(v) => Json::write(v, s),
            }
        }

        fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            let v = buffer(d)?;
            let arm = v.arm("test.Either", &[Arm::Keys(&["line", "data", "tags"]), Arm::Keys(&["x"])])?;
            match arm {
                0 => Ok(Self::Doc(v.read()?)),
                1 => Ok(Self::Point(v.read()?)),
                _ => Err(v.unreadable("test.Either")),
            }
        }
    }

    // union Tagged { Line: Line; Other: { kind: "other"; id: int; }; }（印 kind で見分ける。Other は、ここでは、読まない）
    #[derive(Debug, Clone, PartialEq)]
    enum Tagged {
        Line(Line),
    }

    impl Json for Tagged {
        fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Self::Line(v) => Json::write(v, s),
            }
        }

        fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            let v = buffer(d)?;
            let arm = v.arm("test.Tagged", &[Arm::Tag("kind", "\"line\""), Arm::Tag("kind", "\"other\"")])?;
            match arm {
                0 => Ok(Self::Line(v.read()?)),
                _ => Err(v.unreadable("test.Tagged")),
            }
        }
    }

    // Doc の JSON。line、data、tags、shape の値の JSON を、差し替える。
    fn doc(line: &str, data: &str, tags: &str, shape: &str) -> String {
        format!(r#"{{"line":{line},"data":{data},"tags":{tags},"shape":{shape}}}"#)
    }

    const LINE: &str = r#"{"kind":"line","id":7}"#;

    // 同じキーを二度持つオブジェクトは、読めない値（Base.JSON。決定 LANG_ADR143）: 型に照らして読むオブジェクトの、どれでも。
    #[test]
    fn duplicate_keys_are_unreadable() {
        // model（使うキー、省略可能なキー、リテラルの型のキー、値が同じ、前の値が型に合わない、逃がした字、知らないキー）
        for bad in [
            r#"{"kind":"line","id":1,"id":7}"#,
            r#"{"kind":"line","id":7,"id":7}"#,
            r#"{"kind":"line","id":"x","id":7}"#,
            r#"{"kind":"line","id":7,"note":"a","note":null}"#,
            r#"{"kind":"line","kind":"line","id":7}"#,
            r#"{"kind":"line","id":1,"\u0069d":7}"#,
            r#"{"kind":"line","id":7,"n\u006fte":"a","\u006eote":"b"}"#,
            r#"{"kind":"line","id":7,"future":1,"future":2}"#,
            r#"{"kind":"line","id":7,"a\"b":1,"a\u0022b":2}"#,
        ] {
            assert!(from_str::<Line>(bad).is_err(), "{bad}");
        }
        // 入れ子の model、配列の要素、省略可能な値、インデックスの model とその値
        assert!(from_str::<Doc>(&doc(r#"{"kind":"line","id":7,"id":7}"#, "0", "{}", "null")).is_err());
        assert!(from_str::<Vec<Point>>(r#"[{"x":1},{"x":2,"x":3}]"#).is_err());
        assert!(from_str::<Option<Point>>(r#"{"x":2,"x":3}"#).is_err());
        assert!(from_str::<Box<Point>>(r#"{"x":2,"x":3}"#).is_err());
        assert!(from_str::<BTreeMap<String, String>>(r#"{"k":"v","k":"w"}"#).is_err());
        assert!(from_str::<BTreeMap<String, String>>(r#"{"k":"v","k":"v"}"#).is_err());
        assert!(from_str::<BTreeMap<String, String>>(r#"{"k":"v","\u006b":"w"}"#).is_err());
        assert!(from_str::<BTreeMap<i64, i64>>(r#"{"1":1,"1":2}"#).is_err());
        assert!(from_str::<BTreeMap<String, Point>>(r#"{"a":{"x":1,"x":2}}"#).is_err());
        assert!(from_str::<Doc>(&doc(LINE, "0", r#"{"k":"v","k":"v"}"#, "null")).is_err());
        // unknown の値の中のオブジェクト（入れ子の中も）
        for bad in [
            r#"{"n":1,"n":2}"#,
            r#"{"n":1,"n":1}"#,
            r#"[1,{"a":[{"n":1,"n":2}]}]"#,
            r#"{"a":{"b":{"n":1,"\u006e":2}}}"#,
        ] {
            assert!(from_str::<serde_json::Value>(bad).is_err(), "{bad}");
            assert!(from_str::<Option<serde_json::Value>>(bad).is_err(), "{bad}");
            assert!(from_str::<Vec<serde_json::Value>>(&format!("[1,{bad}]")).is_err(), "{bad}");
            assert!(from_str::<Doc>(&doc(LINE, bad, "{}", "null")).is_err(), "{bad}");
        }
        // union のアーム（決め手のキー、決め手でないキー、知らないキー、印のキー）と、アームの中
        for bad in [
            r#"{"x":1,"x":2}"#,
            r#"{"x":1,"x":1}"#,
            r#"{"x":1,"z":1,"z":2}"#,
            r#"{"kind":"line","id":7,"note":"a","note":"b"}"#,
            r#"{"kind":"line","id":7,"\u006bind":"line"}"#,
        ] {
            assert!(from_str::<Shape>(bad).is_err(), "{bad}");
            assert!(from_str::<Vec<Shape>>(&format!("[{bad}]")).is_err(), "{bad}");
            assert!(from_str::<Doc>(&doc(LINE, "0", "{}", bad)).is_err(), "{bad}");
        }
        for bad in [
            r#"{"kind":"line","kind":"line","id":7}"#,
            r#"{"kind":"line","kind":"other","id":7}"#,
            r#"{"kind":"other","kind":"line","id":7}"#,
            r#"{"kind":"line","id":7,"id":7}"#,
        ] {
            assert!(from_str::<Tagged>(bad).is_err(), "{bad}");
        }
        for bad in [
            doc(r#"{"kind":"line","id":7,"id":7}"#, "0", "{}", "null"),
            doc(LINE, r#"[{"n":1,"n":2}]"#, "{}", "null"),
            doc(LINE, "0", r#"{"k":"v","k":"w"}"#, "null"),
            doc(LINE, "0", "{}", r#"{"x":1,"x":2}"#),
            format!(r#"{{"line":{LINE},"data":0,"tags":{{}},"data":0}}"#),
            format!(r#"{{"line":{LINE},"data":0,"tags":{{}},"future":0,"future":0}}"#),
        ] {
            assert!(from_str::<Either>(&bad).is_err(), "{bad}");
            assert!(from_str::<Vec<Either>>(&format!("[{bad}]")).is_err(), "{bad}");
        }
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
        assert_eq!(both::<Point>(r#"{"x":1,"x":1}"#), None);
        assert_eq!(both::<Point>("[]"), None);
        assert_eq!(both::<Shape>(r#""any""#), Some(Shape::Any));
    }

    // serde の読み方を、そのまま使う型（人が、`Json` を手で書いて、中で、serde の型を読む形）。書く側は、ここでは、使わない。
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
    struct Serde<T>(T);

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
    enum Plain {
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
    struct Wrap(i64);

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

    // 預かった値（union のアーム）から読む値は、`serde_json::Value` から読む値と、同じ（預かる値が `serde_json::Value`
    // だったときと、同じに読める）: serde の読み方の enum、一つの値を包む構造体、インデックスの表の、文字列でないキー。
    #[test]
    fn buffered_values_read_like_serde_json_values() {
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

    // 数は、どこから読んでも、数（`serde_json` の feature `arbitrary_precision` で、数の表として届いても。決定 RUST_ADR68）:
    // `unknown` に読んだ値は、`serde_json` が、じかに読んだ値と、同じ。
    #[test]
    fn numbers_stay_numbers() {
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

    // 約束 `Base.JSON` の `int` と `duration` の行（決定 LANG_ADR158）。union が預かった値からも、確かめる。plugins/go/runtime の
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

    // 約束 `Base.JSON` の `unknown` の行（決定 LANG_ADR157）。union が預かった値の中でも、確かめる
    #[test]
    fn unknown_numbers_keep_their_digits() {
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

    // 配列を n 段に入れ子にした JSON（`[]` が 1 段）。
    fn deep(n: usize) -> String {
        format!("{}{}", "[".repeat(n), "]".repeat(n))
    }

    // 約束 `Base.JSON` の「読めない JSON の字」（決定 LANG_ADR167。読み方は決定 RUST_ADR84）: 片方だけのサロゲートと、
    // 128 段を超える入れ子は、JSON の全体のどこにあっても、読めない値。plugins/go/runtime の json_test.go の
    // TestUnmarshalJSONUnreadableText と、同じ場合（入力は、読む型に合わせて違う）
    #[test]
    fn unreadable_text_is_unreadable_anywhere() {
        for bad in [
            r#""\ud800""#,
            r#""\udfff""#,
            r#""\ud800a""#,
            r#""\ud800\u0041""#,
            r#""\ud800\ud800""#,
            r#""\udc00\ud800""#,
            r#""\udc00\udc00""#,
            r#""\uD800""#,
        ] {
            assert!(from_str::<String>(bad).is_err(), "{bad}");
            assert!(from_slice::<String>(bad.as_bytes()).is_err(), "{bad}");
        }
        let objects = |n: usize| format!("{}1{}", r#"{"a":"#.repeat(n), "}".repeat(n));
        let unreadable = |bad: &str| from_str::<Line>(bad).is_err() && from_slice::<Line>(bad.as_bytes()).is_err();
        for bad in [
            r#"{"kind":"line","id":1,"note":"\ud800"}"#.to_string(),
            r#"{"kind":"line","id":1,"future":"\ud800"}"#.to_string(),
            r#"{"kind":"line","id":1,"future":"\udc00\udc00"}"#.to_string(),
            r#"{"kind":"line","id":1,"future":[{"a":"\udfff"}]}"#.to_string(),
            r#"{"kind":"line","id":1,"\ud800":1}"#.to_string(),
            format!(r#"{{"kind":"line","id":1,"future":{}}}"#, deep(128)),
        ] {
            assert!(unreadable(&bad), "{bad:.80}");
        }
        assert!(from_str::<BTreeMap<String, String>>(r#"{"\ud800":"v"}"#).is_err());
        for bad in [
            r#"[1,{"a":"\ud800"}]"#.to_string(),
            r#"{"\udc00":1}"#.to_string(),
            deep(129),
            objects(129),
        ] {
            assert!(from_str::<serde_json::Value>(&bad).is_err(), "{bad:.80}");
            assert!(from_slice::<serde_json::Value>(bad.as_bytes()).is_err(), "{bad:.80}");
        }
        assert!(from_str::<Vec<serde_json::Value>>(&deep(129)).is_err());
        // 対のサロゲート、逃がした \ の後の字、文字列の中の括弧は、読める
        for (text, want) in [
            (r#""\ud83d\ude00""#.to_string(), "😀".to_string()),
            (r#""\uD83D\uDE00""#.to_string(), "😀".to_string()),
            (r#""\\ud800""#.to_string(), r"\ud800".to_string()),
            ("\"😀\"".to_string(), "😀".to_string()),
            (format!("\"{}\"", "[".repeat(200)), "[".repeat(200)),
        ] {
            assert_eq!(from_str::<String>(&text).unwrap(), want, "{text:.80}");
        }
        // 128 段までは、読める
        assert!(from_str::<serde_json::Value>(&deep(128)).is_ok());
        assert!(from_slice::<serde_json::Value>(deep(128).as_bytes()).is_ok());
        assert!(from_str::<serde_json::Value>(&objects(128)).is_ok());
        let text = format!(r#"{{"kind":"line","id":7,"future":{}}}"#, deep(127));
        assert_eq!(from_str::<Line>(&text).unwrap(), Line { id: 7, note: None });
    }
}
