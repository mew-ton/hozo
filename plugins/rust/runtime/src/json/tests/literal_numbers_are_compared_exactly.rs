use super::*;

// 約束 `Base.JSON` の、リテラルの型の行。plugins/go/runtime の json_test.go の
// TestJSONSameComparesNumbersExactly と、同じ値
#[test]
pub(super) fn literal_numbers_are_compared_exactly() {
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
pub(super) enum Shape {
    Line(Line),
    Point(Box<Point>),
    Any,
    Two,
}

pub(super) const SHAPE_ARMS: &[Arm] = &[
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
pub(super) struct Doc {
    pub(super) line: Line,
    pub(super) data: serde_json::Value,
    pub(super) tags: BTreeMap<String, String>,
    pub(super) shape: Option<Shape>,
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
pub(super) enum Either {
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
pub(super) enum Tagged {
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
pub(super) fn doc(line: &str, data: &str, tags: &str, shape: &str) -> String {
    format!(r#"{{"line":{line},"data":{data},"tags":{tags},"shape":{shape}}}"#)
}
