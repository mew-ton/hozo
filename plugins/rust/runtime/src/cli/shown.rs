use super::*;

/// JSON 出力と元の型へのダウンキャストが可能な表示対象。
pub trait Shown: Any {
    /// 空白 2 つ字下げの JSON 文字列へ変換する。
    fn to_json(&self) -> Result<String, serde_json::Error>;
    fn as_any(&self) -> &dyn Any;
}

impl<T: Json + Any> Shown for T {
    fn to_json(&self) -> Result<String, serde_json::Error> {
        json::to_string_pretty(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// JSON 形式で出力する既定の [`Presenter`]。
pub struct JsonPresenter;

impl Presenter for JsonPresenter {
    fn present(&self, w: &mut dyn Write, _: &str, _: Option<&dyn Shown>, result: Option<&dyn Shown>) -> std::io::Result<()> {
        let Some(result) = result else {
            return Ok(());
        };
        let text = result.to_json().map_err(std::io::Error::other)?;
        writeln!(w, "{text}")
    }

    fn present_error(&self, w: &mut dyn Write, _: &str, _: Option<&dyn Shown>, failure: &Failure<'_>) -> std::io::Result<()> {
        let mut b = String::from("{\n  \"error\": ");
        match failure.name {
            Some(name) => {
                b.push_str(&quote(name));
                if let Some(value) = &failure.value {
                    b.push_str(",\n  \"value\": ");
                    b.push_str(&indent(value));
                }
            }
            None => b.push_str(&quote(&failure.error.to_string())),
        }
        b.push_str("\n}");
        writeln!(w, "{b}")
    }
}

#[derive(Debug)]
pub(super) struct Problem(pub(super) String);

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Problem {}

impl de::Error for Problem {
    fn custom<M: fmt::Display>(message: M) -> Problem {
        Problem(message.to_string())
    }
}

// `T::read` に渡して要求する型と `Vec` の有無を判定するプローブ用 Deserializer。
pub(super) struct Probe<'a> {
    pub(super) kind: &'a Cell<Option<Kind>>,
    pub(super) rest: &'a Cell<bool>,
    pub(super) element: bool,
}

impl Probe<'_> {
    pub(super) fn found<V>(&self, kind: Kind) -> Result<V, Problem> {
        if self.kind.get().is_none() {
            self.kind.set(Some(kind));
        }
        Err(Problem("probe".to_string()))
    }
}

impl<'de> Deserializer<'de> for Probe<'_> {
    type Error = Problem;

    // `Vec` か `i64` かを判別するためシーケンスとして渡し、要素要求があれば `Vec`、なければ `i64` とみなす。
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        let asked = Cell::new(false);
        if !self.element {
            let _ = v.visit_seq(ProbeItems {
                probe: &self,
                asked: &asked,
            });
        }
        if asked.get() {
            self.rest.set(true);
            return Err(Problem("probe".to_string()));
        }
        self.found(Kind::Int)
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Problem> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Bool)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Float)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Float)
    }

    fn deserialize_str<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Text)
    }

    fn deserialize_string<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Problem> {
        self.found(Kind::Text)
    }

    serde::forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 char bytes byte_buf unit unit_struct seq tuple tuple_struct map struct enum
        identifier ignored_any
    }
}

pub(super) struct ProbeItems<'p, 'a> {
    pub(super) probe: &'p Probe<'a>,
    pub(super) asked: &'p Cell<bool>,
}

impl<'de> SeqAccess<'de> for ProbeItems<'_, '_> {
    type Error = Problem;

    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, Problem> {
        self.asked.set(true);
        seed.deserialize(Probe {
            kind: self.probe.kind,
            rest: self.probe.rest,
            element: true,
        })
        .map(Some)
    }
}

pub(super) fn probe<T: Json>() -> (Kind, bool) {
    let kind = Cell::new(None);
    let rest = Cell::new(false);
    let _ = T::read(Probe {
        kind: &kind,
        rest: &rest,
        element: false,
    });
    (kind.get().unwrap_or(Kind::Text), rest.get())
}

pub(super) fn decode<T: Json + 'static>(values: Option<&[String]>, from: &str, rest: bool) -> Result<Box<dyn Any>, String> {
    T::read(Feed { values, from, rest })
        .map(|v| Box::new(v) as Box<dyn Any>)
        .map_err(|e| e.0)
}

pub(super) struct Feed<'a> {
    pub(super) values: Option<&'a [String]>,
    pub(super) from: &'a str,
    pub(super) rest: bool,
}

impl Feed<'_> {
    pub(super) fn text(&self) -> Option<&str> {
        self.values.and_then(|v| v.first()).map(String::as_str)
    }

    pub(super) fn parse<T: std::str::FromStr + Default>(&self, kind: Kind) -> Result<T, Problem> {
        match self.text() {
            None => Ok(T::default()),
            Some(text) => text
                .parse::<T>()
                .map_err(|_| Problem(format!("invalid value {text:?} for {}: want {}", self.from, kind.name()))),
        }
    }
}

impl<'de> Deserializer<'de> for Feed<'_> {
    type Error = Problem;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        if self.rest {
            return v.visit_seq(FeedItems {
                values: self.values.unwrap_or_default().iter(),
                from: self.from,
            });
        }
        v.visit_i64(self.parse::<i64>(Kind::Int)?)
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        if self.values.is_none() {
            return v.visit_none();
        }
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Problem> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_bool(self.parse::<bool>(Kind::Bool)?)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_f64(self.parse::<f64>(Kind::Float)?)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        self.deserialize_f64(v)
    }

    fn deserialize_str<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        v.visit_str(self.text().unwrap_or_default())
    }

    fn deserialize_string<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Problem> {
        self.deserialize_str(v)
    }

    serde::forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 char bytes byte_buf unit unit_struct seq tuple tuple_struct map struct enum
        identifier ignored_any
    }
}

pub(super) struct FeedItems<'a> {
    pub(super) values: std::slice::Iter<'a, String>,
    pub(super) from: &'a str,
}

impl<'de> SeqAccess<'de> for FeedItems<'_> {
    type Error = Problem;

    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, Problem> {
        let Some(value) = self.values.next() else {
            return Ok(None);
        };
        seed.deserialize(Feed {
            values: Some(std::slice::from_ref(value)),
            from: self.from,
            rest: false,
        })
        .map(Some)
    }
}
