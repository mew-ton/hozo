use super::*;

pub trait Json: Sized {
    fn write<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error>;
}

/// `serde` の `Serialize`・`Deserialize` が必要な箇所へ [`Json`] 型を渡すラッパー。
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

pub(super) struct Ref<'a, T>(pub(super) &'a T);

impl<T: Json> serde::Serialize for Ref<'_, T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.write(s)
    }
}

pub(super) struct Seed<T>(pub(super) PhantomData<T>);

impl<'de, T: Json> de::DeserializeSeed<'de> for Seed<T> {
    type Value = T;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
        T::read(d)
    }
}

pub fn to_string<T: Json>(v: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Ref(v))
}

pub fn to_vec<T: Json>(v: &T) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&Ref(v))
}

/// 空白 2 つ字下げの JSON 文字列へ変換する。
pub(crate) fn to_string_pretty<T: Json>(v: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&Ref(v))
}

/// JSON 文字列から読む（後続に非空白があれば誤り）。
pub fn from_str<T: Json>(s: &str) -> Result<T, serde_json::Error> {
    let mut d = serde_json::Deserializer::from_str(s);
    let v = T::read(&mut d)?;
    d.end()?;
    Ok(v)
}

/// JSON バイト列から読む（後続に非空白があれば誤り）。
pub fn from_slice<T: Json>(b: &[u8]) -> Result<T, serde_json::Error> {
    let mut d = serde_json::Deserializer::from_slice(b);
    let v = T::read(&mut d)?;
    d.end()?;
    Ok(v)
}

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

/// `NaN`・無限大は書き出しエラーとする。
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

/// 小数点・指数を含まない 64 ビット整数のみ受理する（`-0` は `0`）。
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

            // `arbitrary_precision` 経由で届く i64 範囲外の整数・`-0`・小数/指数付き数値から整数形のみ受理する。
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

// 文字列表現（日時など）を `Display` / `parse` で読み書きする。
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

/// `unknown` 値（`null` は不可。入れ子を含め重複キーは後勝ち）。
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

/// `None` は `null`（フィールドでは [`write_optional`] がキーごと省略）。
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

/// `null` も空配列として読む。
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
