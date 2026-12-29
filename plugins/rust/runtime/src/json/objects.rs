use super::*;

/// インデックス model（キーは文字列表現、重複キーは後勝ち）。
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
                // 文字列として受けてからキー型で読む（入力元によらず同一の読み方に揃える）。
                while let Some(key) = a.next_key::<String>()? {
                    let k = K::read(TreeKey(&key)).map_err(de::Error::custom)?;
                    out.insert(k, a.next_value_seed(Seed::<T>(PhantomData))?);
                }
                Ok(out)
            }
        }

        d.deserialize_map(V(PhantomData))
    }
}

// リテラル JSON を値にする（不正 JSON は `None` でどの値とも不一致）。
pub(super) fn literal(json: &str) -> Option<serde_json::Value> {
    serde_json::from_str(json).ok()
}

// 数値は丸めず 10 進値として厳密比較する（`2` == `2.0` == `2e0`、`2` != `2.0000000000000001`）。
pub(super) fn same(v: &serde_json::Value, json: &str) -> bool {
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

// JSON 数値を正規形（符号＋有効数字＋10 進指数、`0` は `"0"`）へ変換する。指数が i64 範囲外なら `None`。
pub(super) fn number_key(n: &str) -> Option<String> {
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
    // 指数を小数部桁数だけ下げ、削った末尾 0 の分だけ上げる。
    let shift = (digits.len() - trimmed.len()) as i64 - frac.len() as i64;
    Some(format!("{sign}{trimmed}e{}", e.checked_add(shift)?))
}

pub fn begin_object<S: Serializer>(s: S) -> Result<S::SerializeMap, S::Error> {
    s.serialize_map(None)
}

pub fn write_field<M: SerializeMap, T: Json>(m: &mut M, key: &'static str, v: &T) -> Result<(), M::Error> {
    m.serialize_entry(key, &Ref(v))
}

/// 省略可能フィールドを書く（`None` はキーごと省略）。
pub fn write_optional<M: SerializeMap, T: Json>(m: &mut M, key: &'static str, v: &Option<T>) -> Result<(), M::Error> {
    match v {
        Some(v) => m.serialize_entry(key, &Ref(v)),
        None => Ok(()),
    }
}

pub fn write_literal<M: SerializeMap>(m: &mut M, key: &'static str, json: &'static str) -> Result<(), M::Error> {
    match literal(json) {
        Some(v) => m.serialize_entry(key, &v),
        None => Err(serde::ser::Error::custom(format!("リテラルの JSON が、読めない: {json}"))),
    }
}

pub fn end_object<M: SerializeMap>(m: M) -> Result<M::Ok, M::Error> {
    m.end()
}

pub fn write_literal_value<S: Serializer>(s: S, json: &'static str) -> Result<S::Ok, S::Error> {
    match literal(json) {
        Some(v) => serde::Serialize::serialize(&v, s),
        None => Err(serde::ser::Error::custom(format!("リテラルの JSON が、読めない: {json}"))),
    }
}

/// model のキーごとの読み取り。
pub trait Object: Sized {
    const NAME: &'static str;

    fn read_fields<'de, A: MapAccess<'de>>(a: A) -> Result<Self, A::Error>;
}

/// model を読む（重複キーは後勝ちで上書きし、上書き前の値も型検証する）。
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

pub fn next_key<'de, A: MapAccess<'de>>(a: &mut A) -> Result<Option<String>, A::Error> {
    a.next_key::<String>()
}

pub fn read_field<'de, A: MapAccess<'de>, T: Json>(a: &mut A) -> Result<T, A::Error> {
    a.next_value_seed(Seed::<T>(PhantomData))
}

/// 値がリテラル `json` と一致するか検証する。
pub fn read_literal<'de, A: MapAccess<'de>>(a: &mut A, key: &'static str, json: &'static str) -> Result<bool, A::Error> {
    let v: serde_json::Value = a.next_value()?;
    if same(&v, json) {
        Ok(true)
    } else {
        Err(de::Error::custom(format!("キー {key} の値が、{json} でない")))
    }
}

pub fn skip<'de, A: MapAccess<'de>>(a: &mut A) -> Result<(), A::Error> {
    a.next_value::<de::IgnoredAny>().map(|_| ())
}

pub fn required<T, E: de::Error>(v: Option<T>, key: &'static str) -> Result<T, E> {
    v.ok_or_else(|| de::Error::custom(format!("キー {key} がない")))
}

pub fn required_literal<E: de::Error>(seen: bool, key: &'static str) -> Result<(), E> {
    if seen {
        Ok(())
    } else {
        Err(de::Error::custom(format!("キー {key} がない")))
    }
}

/// union のアーム判別方法。
#[derive(Debug, Clone, Copy)]
pub enum Arm {
    Literal(&'static str),
    Tag(&'static str, &'static str),
    Keys(&'static [&'static str]),
}

// 重複キーを順序ごと保持する中間 JSON ツリー（型読み取り時に後勝ち解決するため）。
pub(super) enum Tree {
    Leaf(serde_json::Value),
    Array(Vec<Tree>),
    Object(Vec<(String, Tree)>),
}

impl Tree {
    pub(super) fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Tree, D::Error> {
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
                        // `arbitrary_precision` の数値表現を数値へ復元する。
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

    // 入れ子を含め重複キーを後勝ちで畳んで `unknown` 値にする。
    pub(super) fn unknown<E: de::Error>(self) -> Result<serde_json::Value, E> {
        match self {
            Tree::Leaf(v) => Ok(v),
            Tree::Array(items) => {
                let items: Result<Vec<_>, E> = items.into_iter().map(Tree::unknown).collect();
                items.map(serde_json::Value::Array)
            }
            Tree::Object(entries) => {
                let mut out = serde_json::Map::new();
                for (key, v) in entries {
                    out.insert(key, v.unknown()?);
                }
                Ok(serde_json::Value::Object(out))
            }
        }
    }

    // 重複キーは最後の値を返す。
    pub(super) fn get<'a>(entries: &'a [(String, Tree)], key: &str) -> Option<&'a Tree> {
        entries.iter().rfind(|(k, _)| k == key).map(|(_, v)| v)
    }
}

pub(super) const NUMBER_KEY: &str = "$serde_json::private::Number";

pub(super) struct TreeSeed;
