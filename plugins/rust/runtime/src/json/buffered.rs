use super::*;

impl Buffered {
    /// 宣言順のアーム番号を返す（重複キーは後勝ちで判別）。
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

    pub fn read<T: Json, E: de::Error>(&self) -> Result<T, E> {
        T::read(&self.0).map_err(de::Error::custom)
    }

    pub fn unreadable<E: de::Error>(&self, name: &'static str) -> E {
        de::Error::custom(format!("{name}: アームが決まらない"))
    }
}

/// JSON から読めない union 用に常にエラーを返す。
pub fn unreadable<'de, T, D: Deserializer<'de>>(d: D, name: &'static str) -> Result<T, D::Error> {
    let _ = d;
    Err(de::Error::custom(format!("{name}: JSON から読めない union")))
}
