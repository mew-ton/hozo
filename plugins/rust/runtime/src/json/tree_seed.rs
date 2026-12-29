use super::*;

impl<'de> de::DeserializeSeed<'de> for TreeSeed {
    type Value = Tree;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Tree, D::Error> {
        Tree::read(d)
    }
}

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

// 重複キーを保持したまま `Tree` を再デシリアライズする。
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

    // `number_any` は数値を `visit_map` として渡すため、マップ要求には数値を渡さない。
    fn deserialize_map<V: Visitor<'de>>(self, v: V) -> Result<V::Value, serde_json::Error> {
        match self {
            Tree::Leaf(serde_json::Value::Number(_)) => Err(de::Error::invalid_type(de::Unexpected::Other("数"), &v)),
            _ => self.deserialize_any(v),
        }
    }

    serde::forward_to_deserialize_any! {
        unit_struct seq tuple tuple_struct struct identifier ignored_any
    }
}

// i64 範囲の通常整数（`-0` 除く）は整数として、それ以外は数値マップとして渡し字並びを保つ。
pub(super) fn number_any<'de, V: Visitor<'de>>(n: &serde_json::Number, v: V) -> Result<V::Value, serde_json::Error> {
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

pub(super) struct TreeEnum<'de> {
    pub(super) variant: &'de str,
    pub(super) value: &'de Tree,
}

impl<'de> de::EnumAccess<'de> for TreeEnum<'de> {
    type Error = serde_json::Error;
    type Variant = TreeVariant<'de>;

    fn variant_seed<V: de::DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, TreeVariant<'de>), serde_json::Error> {
        let name = seed.deserialize(de::value::BorrowedStrDeserializer::new(self.variant))?;
        Ok((name, TreeVariant(self.value)))
    }
}

pub(super) struct TreeVariant<'de>(pub(super) &'de Tree);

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

pub(super) struct TreeItems<'de>(pub(super) std::slice::Iter<'de, Tree>);

impl<'de> SeqAccess<'de> for TreeItems<'de> {
    type Error = serde_json::Error;

    fn next_element_seed<T: de::DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, serde_json::Error> {
        self.0.next().map(|item| seed.deserialize(item)).transpose()
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

pub(super) struct TreeEntries<'de> {
    pub(super) rest: std::slice::Iter<'de, (String, Tree)>,
    pub(super) value: Option<&'de Tree>,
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

// キー文字列を JSON 数値として厳密に読む（前後に余分な文字があれば誤り）。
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

// 預かったオブジェクトのキーを `serde_json::Value` 互換で各種型へ読み替える。
pub(super) struct TreeKey<'de>(pub(super) &'de str);

impl<'de> Deserializer<'de> for TreeKey<'de> {
    type Error = serde_json::Error;

    // 数値形式のキーは JSON 数値として渡し（`i64` キー向け）、それ以外は文字列とする。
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

    // キーに `null` は来ない。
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

/// union 判別のため一時保持した JSON 値（重複キーもそのまま保持）。
pub struct Buffered(pub(super) Tree);

pub fn buffer<'de, D: Deserializer<'de>>(d: D) -> Result<Buffered, D::Error> {
    Tree::read(d).map(Buffered)
}
