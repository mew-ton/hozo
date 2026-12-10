//! 入力 unions の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 確かめるのは、union、インデックスの model、リテラルの型のフィールドを持つ model、型の輪の中の型が、約束
//! language.contracts.Base.JSON、Base.UnionJSON（plugins/language/spec/language.hozo）の形で、書け、読めること。

use std::collections::BTreeMap;

use hozo_runtime::json::{from_str, to_string};
use rusttest_crate::generated::app::{
    Amount, Attrs, Branch, Chain, CoreType, Count, Dot, Drawing, Expr, ExprAdd, ExprNeg, ExprNum,
    Empty, Figure, FigureText, FiguresByName, Folder, Key, ListType, Loose, Marker, Node, Tree, Type,
};
use rusttest_crate::generated::shape::{Circle, Rect};

fn round_trip<T: hozo_runtime::Json + PartialEq + std::fmt::Debug>(value: T, json: &str) {
    assert_eq!(to_string(&value).unwrap(), json);
    assert_eq!(from_str::<T>(json).unwrap(), value);
}

#[test]
fn a_union_without_a_tag_is_told_apart_by_the_keys_only_one_arm_has() {
    round_trip(Figure::Dot(Dot { x: 1, y: 2 }), r#"{"x":1,"y":2}"#);
    round_trip(
        Figure::Circle(Circle {
            radius: 1.5,
            label: None,
        }),
        r#"{"radius":1.5}"#,
    );
    round_trip(
        Figure::Rect(Rect {
            width: 1.0,
            height: 2.0,
            label: Some("r".into()),
        }),
        r#"{"width":1.0,"height":2.0,"label":"r"}"#,
    );
    round_trip(
        Figure::Text(FigureText {
            text: "t".into(),
            size: Some(3),
        }),
        r#"{"text":"t","size":3}"#,
    );
    // 決め手は、一つあれば足りる。どのアームの決め手もない値、二つのアームの決め手がある値、オブジェクトでない値は、読めない
    assert!(from_str::<Figure>(r#"{"x":1}"#).is_err());
    assert!(from_str::<Figure>(r#"{"label":"only"}"#).is_err());
    assert!(from_str::<Figure>(r#"{"x":1,"y":2,"radius":1.5}"#).is_err());
    assert!(from_str::<Figure>("1").is_err());
    assert!(from_str::<Figure>("null").is_err());
}

#[test]
fn a_union_with_a_tag_is_told_apart_by_the_value_of_the_tag() {
    let core = || CoreType { name: "int".into() };
    round_trip(Type::Core(core()), r#"{"kind":"core","name":"int"}"#);
    let list = Type::List(Box::new(ListType {
        of: Type::List(Box::new(ListType { of: Type::Any })),
    }));
    round_trip(list, r#"{"kind":"list","of":{"kind":"list","of":"any"}}"#);
    round_trip(Type::Any, r#""any""#);
    assert!(from_str::<Type>(r#"{"name":"int"}"#).is_err());
    assert!(from_str::<Type>(r#"{"kind":"map","name":"int"}"#).is_err());
    assert!(from_str::<Type>(r#""other""#).is_err());
}

#[test]
fn a_literal_arm_is_the_json_of_its_literal() {
    round_trip(Amount::Nothing, r#""none""#);
    round_trip(Amount::Half, "0.5");
    round_trip(Amount::All, "true");
    round_trip(Amount::Two, "2");
    round_trip(Amount::Count(Count { n: 3 }), r#"{"n":3}"#);
    // 数は、数として比べる
    assert_eq!(from_str::<Amount>("2.0").unwrap(), Amount::Two);
    assert!(from_str::<Amount>("false").is_err());
    assert!(from_str::<Amount>("3").is_err());
}

// 約束 Base.JSON の、リテラルの型の行（決定 LANG_ADR160）。plugins/go の入力 json の behavior_test.go の TestLiteralNumbers と、同じ値
#[test]
fn literal_numbers_are_compared_exactly() {
    for (value, ok) in [("0.5", true), ("0.50", true), ("5E-1", true), ("0.50000000000000001", false), ("0.6", false)] {
        match from_str::<Amount>(value) {
            Ok(a) => assert!(ok && a == Amount::Half, "Amount {value}: {a:?}"),
            Err(e) => assert!(!ok, "Amount {value}: {e}"),
        }
    }
    let json = r#"{"title":"t","version":2,"main":{"x":1,"y":2},"all":[],"named":{},"type":{"kind":"core","name":"int"},"amount":0.5,"sealed":true}"#;
    for (value, ok) in [("2", true), ("2.0", true), ("2e0", true), ("20e-1", true), ("2.0000000000000001", false), ("3", false)] {
        let text = json.replace(r#""version":2"#, &format!(r#""version":{value}"#));
        assert_eq!(from_str::<Drawing>(&text).is_ok(), ok, "version = {value}");
    }
}

#[test]
fn a_union_that_cannot_be_read_is_still_written() {
    assert_eq!(to_string(&Loose::Text("a".into())).unwrap(), r#""a""#);
    assert_eq!(to_string(&Loose::Number(1)).unwrap(), "1");
    assert_eq!(
        to_string(&Loose::Many(vec![Dot { x: 1, y: 2 }])).unwrap(),
        r#"[{"x":1,"y":2}]"#
    );
    assert!(from_str::<Loose>(r#""a""#).is_err());
    let chain = Chain::More(Box::new(Chain::End));
    assert_eq!(to_string(&chain).unwrap(), r#""end""#);
    assert!(from_str::<Chain>(r#""end""#).is_err());
}

#[test]
fn an_index_model_is_an_object_keyed_by_the_string_of_its_key() {
    let attrs = Attrs(BTreeMap::from([
        ("a".to_string(), vec!["x".to_string()]),
        ("b".to_string(), Vec::new()),
    ]));
    round_trip(attrs, r#"{"a":["x"],"b":[]}"#);
    let named = FiguresByName(BTreeMap::from([(
        Key("first".into()),
        Figure::Dot(Dot { x: 1, y: 2 }),
    )]));
    round_trip(named, r#"{"first":{"x":1,"y":2}}"#);
    assert!(from_str::<Attrs>("[]").is_err());
}

#[test]
fn a_model_without_fields_is_an_empty_object_and_ignores_every_key() {
    round_trip(Empty {}, "{}");
    // 読む側の型にないキーは、無視する（同じキーが二度あっても）。オブジェクトでなければ、読めない値
    assert_eq!(from_str::<Empty>(r#"{"a":1,"b":{"c":[true]}}"#).unwrap(), Empty {});
    assert_eq!(from_str::<Empty>(r#"{"a":1,"a":2}"#).unwrap(), Empty {});
    assert!(from_str::<Empty>("[]").is_err());
    assert!(from_str::<Empty>("null").is_err());
}

#[test]
fn a_literal_field_is_written_and_must_be_there_with_its_value() {
    round_trip(Marker {}, r#"{"tag":"marker","version":2}"#);
    assert!(from_str::<Marker>(r#"{"tag":"marker"}"#).is_err());
    assert!(from_str::<Marker>(r#"{"tag":"other","version":2}"#).is_err());
    let drawing = Drawing {
        title: "t".into(),
        main: Figure::Dot(Dot { x: 1, y: 2 }),
        extra: None,
        all: vec![Figure::Text(FigureText {
            text: "a".into(),
            size: None,
        })],
        named: FiguresByName(BTreeMap::new()),
        type_: Type::Core(CoreType { name: "int".into() }),
        amount: Amount::Half,
    };
    let json = r#"{"title":"t","version":2,"main":{"x":1,"y":2},"all":[{"text":"a"}],"named":{},"type":{"kind":"core","name":"int"},"amount":0.5,"sealed":true}"#;
    round_trip(drawing, json);
    assert!(from_str::<Drawing>(&json.replace(r#","sealed":true"#, "")).is_err());
    assert!(from_str::<Drawing>(&json.replace(r#""version":2"#, r#""version":3"#)).is_err());
}

#[test]
fn a_type_in_a_cycle_is_boxed_where_it_comes_back() {
    let node = Node {
        value: 1,
        next: Some(Box::new(Node {
            value: 2,
            next: None,
        })),
    };
    round_trip(node, r#"{"value":1,"next":{"value":2}}"#);
    let tree = Tree {
        branch: Some(Box::new(Branch {
            tree: Tree { branch: None },
        })),
    };
    round_trip(tree, r#"{"branch":{"tree":{}}}"#);
    let folder = Folder {
        children: vec![Folder {
            children: Vec::new(),
        }],
    };
    round_trip(folder, r#"{"children":[{"children":[]}]}"#);
    let expr = Expr::Add(Box::new(ExprAdd {
        left: Expr::Num(ExprNum { value: 1 }),
        right: Expr::Neg(Box::new(ExprNeg {
            of: Expr::Num(ExprNum { value: 2 }),
        })),
    }));
    round_trip(expr, r#"{"left":{"value":1},"right":{"of":{"value":2}}}"#);
}
