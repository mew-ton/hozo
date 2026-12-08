//! 入力 constraints の出力を動かすテスト（plugins/rust-valid の要求のテスト（requirements_test.go の behave）が、基底 rust の出力と rust-valid の
//! 出力を組んだクレートの tests/ に置く）。人が書く。確かめること（plugins/rust-valid/spec/rust-valid.hozo）:
//!
//! - Requirement.RUSTVALID_REQ5 の表の各行の条件（min / max / length / pattern / format）と、違反の名前。
//! - 違反がなければ Ok(())、あれば ValidationError。違反は、確かめた順にすべて集める（最初の一つで止めない）。
//! - Requirement.RUSTVALID_REQ3: 元の scalar の検証が先、次に自分の制約。path は ""。
//! - Requirement.RUSTVALID_REQ4: フィールドの順に、型の検証（1）、フィールドの制約（2）。path はフィールド名を . でつないだもの。省略可能
//!   （値がなければ確かめない）、配列（path に添字）、インデックスの model（キーの順。path にキー）、union（当たっているアーム）、型の輪の Box。
//! - Requirement.RUSTVALID_REQ1: Validate を持たない型には、impl がない。

use std::collections::BTreeMap;
use std::marker::PhantomData;

use hozo_runtime::{Validate, ValidationError};
use rusttest_crate::app::*;
use rusttest_crate::shared::{Address, Email, Slug};

/// v.validate() の違反を "<path>: <constraint>" の列にする（path が空なら constraint だけ）。Ok(()) なら空。
fn violations<T: Validate + ?Sized>(v: &T) -> Vec<String> {
    match v.validate() {
        Ok(()) => Vec::new(),
        Err(ValidationError { violations }) => {
            assert!(!violations.is_empty(), "違反のない ValidationError");
            violations.iter().map(ToString::to_string).collect()
        }
    }
}

macro_rules! expect {
    ($v:expr $(, $want:expr)* $(,)?) => {{
        let v = $v;
        let want: Vec<String> = vec![$($want.to_string()),*];
        assert_eq!(violations(&v), want, "{v:?}");
    }};
}

fn s(v: &str) -> String {
    v.to_string()
}

fn address(city: &str) -> Address {
    Address { city: s(city) }
}

fn item() -> Item {
    Item {
        sku: Sku(s("AB-1")),
        name: s("pen"),
        price: 10.0,
        count: PlainCount(1),
        color: s("#00ff00"),
        image: Plain(s("https://example.com/pen.png")),
        note: String::new(),
        plain: Plain(String::new()),
        code: Code(s("abc")),
        seller: Email(s("s@example.com")),
        from: address("Tokyo"),
        type_: s("t"),
    }
}

/// どのフィールドも空の Item（違反は、下の EMPTY_ITEM）。
fn empty_item() -> Item {
    Item {
        sku: Sku(String::new()),
        name: String::new(),
        price: 0.0,
        count: PlainCount(0),
        color: String::new(),
        image: Plain(String::new()),
        note: String::new(),
        plain: Plain(String::new()),
        code: Code(String::new()),
        seller: Email(String::new()),
        from: address(""),
        type_: String::new(),
    }
}

const EMPTY_ITEM: [&str; 8] =
    ["sku: pattern", "name: length", "color: pattern", "image: format", "code: length", "seller: format", "from.city: length", "type: length"];

/// 前に prefix を付けた EMPTY_ITEM。
fn empty_item_at(prefix: &str) -> Vec<String> {
    EMPTY_ITEM.iter().map(|v| format!("{prefix}.{v}")).collect()
}

fn check(v: &impl Validate, want: &[String]) {
    assert_eq!(violations(v), want);
}

#[test]
fn test_scalar_constraints() {
    // min / max（int）: 境界は含む
    expect!(Percent(1));
    expect!(Percent(100));
    expect!(Percent(0), "min");
    expect!(Percent(101), "max");
    // min / max（float）。書かれた順（max、min）に確かめる
    expect!(Ratio(0.5));
    expect!(Ratio(10.0));
    expect!(Ratio(0.49), "min");
    expect!(Ratio(10.01), "max");
    // length: 文字（符号位置）の数で数える。片方だけなら、その比較だけ。負の min は、どの長さも通す
    expect!(Code(s("abc")));
    expect!(Code(s("ab")), "length");
    expect!(Code(s("あいう")));
    expect!(Short(s("あいうえお")));
    expect!(Short(s("あいうえおか")), "length");
    expect!(Short(String::new()));
    expect!(Loose(String::new()));
    expect!(Loose(s("abcd")), "length");
    // pattern: 値のどこかに当たれば通す（この正規表現は ^ と $ で全体に当てる）
    expect!(Sku(s("AB-12")));
    expect!(Sku(s("ab-12")), "pattern");
    expect!(Sku(s("XAB-12")), "pattern");
    // format
    expect!(Link(s("https://example.com/a")));
    expect!(Link(s("/relative")), "format");
    expect!(Uid(s("123e4567-e89b-12d3-a456-426614174000")));
    expect!(Uid(s("123")), "format");
    expect!(Stamp(s("2024-01-02T03:04:05Z")));
    expect!(Stamp(s("2024-01-02")), "format");
    expect!(Email(s("a@example.com")));
    expect!(Email(s("nobody")), "format");
    expect!(Slug(s("abc")));
    expect!(Slug(s("a-b")), "pattern");
    // 名前付きデコレータを通した制約
    expect!(Count(1));
    expect!(Count(0), "min");
}

#[test]
fn test_scalar_base() {
    // 元の scalar の制約だけ
    expect!(Tiny(Short(s("ok"))));
    expect!(Tiny(Short(s("toolong"))), "length");
    // 元の scalar が先、次に自分の制約
    expect!(TinyCode(Short(s("abc"))));
    expect!(TinyCode(Short(s("a"))), "length");
    expect!(TinyCode(Short(s("toolong"))), "length");
    // 別の名前空間の scalar。その先
    expect!(WorkEmail(Email(s("a@example.com"))));
    expect!(WorkEmail(Email(s("x"))), "format");
    expect!(BossEmail(WorkEmail(Email(s("x")))), "format");
    expect!(ShortSlug(Slug(s("abc"))));
    expect!(ShortSlug(Slug(s("ABC"))), "pattern");
    expect!(ShortSlug(Slug(s("abcdefghij"))), "length");
    expect!(ShortSlug(Slug(s("ABCDEFGHIJ"))), "pattern", "length");
    // pattern の変数の名前が当たっても、それぞれの正規表現で確かめる
    expect!(ItemColor(s("red")));
    expect!(ItemColor(s("#00ff00")), "pattern");
}

#[test]
fn test_model() {
    expect!(item());
    // すべての違反を、フィールドの順に集める。型の検証（1）が、フィールドの制約（2）より先。予約語のフィールドの path は、仕様の名前
    let mut bad = empty_item();
    bad.price = -1.0;
    bad.count = PlainCount(11);
    bad.code = Code(s("toolong"));
    expect!(
        bad,
        "sku: pattern",
        "name: length",
        "price: min",
        "count: max",
        "color: pattern",
        "image: format",
        "code: length",
        "seller: format",
        "from.city: length",
        "type: length",
    );
    let mut bad = item();
    bad.price = 10000.0;
    bad.code = Code(s("ab"));
    expect!(bad, "price: max", "code: length");
    // 継承した model は、受け継いだ制約と、足したフィールドの制約を確かめる
    let i = item();
    let public = PublicItem {
        sku: i.sku,
        name: i.name,
        price: i.price,
        count: i.count,
        color: i.color,
        image: i.image,
        code: i.code,
        seller: i.seller,
        from: i.from,
        type_: i.type_,
        stock: 0,
    };
    expect!(public, "stock: min");
    expect!(Paging {
        page: Percent(1),
        size: 20,
        sort: s("id"),
        link: Link(s("https://example.com/")),
    });
    expect!(
        Paging {
            page: Percent(0),
            size: 0,
            sort: String::new(),
            link: Link(String::new()),
        },
        "page: min",
        "size: min",
        "sort: length",
        "link: format",
    );
    expect!(
        Drawing {
            shape: Shape::Label(String::new()),
            layer: 0,
        },
        "layer: min"
    );
    // その場で書いた model（union のアーム）は、普通の model: フィールドの制約と、フィールドの型の検証
    expect!(OutcomeFailed {
        code: 404,
        reason: s("gone"),
        item: None,
    });
    let mut failed = item();
    failed.name = String::new();
    expect!(
        OutcomeFailed {
            code: 200,
            reason: String::new(),
            item: Some(failed),
        },
        "code: min",
        "reason: length",
        "item.name: length",
    );
}

#[test]
fn test_optional() {
    // 値がなければ、確かめない
    let none = Optionals {
        link: None,
        limit: None,
        nick: None,
        item: None,
        code: None,
        address: None,
        plain: None,
    };
    expect!(none.clone());
    expect!(Optionals {
        link: Some(Link(s("https://example.com/"))),
        limit: Some(1),
        nick: Some(s("ab")),
        item: Some(item()),
        code: Some(Code(s("abc"))),
        address: Some(address("Kyoto")),
        plain: Some(Plain(String::new())),
    });
    let bad = Optionals {
        link: Some(Link(s("x"))),
        limit: Some(0),
        nick: Some(s("a")),
        item: Some(empty_item()),
        code: Some(Code(s("toolong"))),
        address: Some(address("")),
        plain: None,
    };
    let mut want = vec![s("link: format"), s("limit: min"), s("nick: length")];
    want.extend(empty_item_at("item"));
    want.extend([s("code: length"), s("address.city: length")]);
    check(&bad, &want);
    // 型の検証と、フィールドの制約の両方
    expect!(
        Optionals {
            code: Some(Code(s("ab"))),
            ..none
        },
        "code: length"
    );
}

#[test]
fn test_array() {
    expect!(Lists {
        items: vec![],
        grid: vec![],
        maybe: vec![],
        later: None,
        names: vec![],
        plains: vec![],
    });
    let mut unnamed = item();
    unnamed.name = String::new();
    let mut unsku = item();
    unsku.sku = Sku(String::new());
    expect!(
        Lists {
            items: vec![item(), unnamed],
            grid: vec![vec![Percent(1), Percent(0)], vec![], vec![Percent(101)]],
            maybe: vec![None, Some(item()), Some(unsku)],
            later: Some(vec![Uid(s("123e4567-e89b-12d3-a456-426614174000")), Uid(s("no"))]),
            names: vec![String::new()],
            plains: vec![vec![Plain(String::new())]],
        },
        "items[1].name: length",
        "grid[0][1]: min",
        "grid[2][0]: max",
        "maybe[2].sku: pattern",
        "later[1]: format",
    );
    // 互いを参照する model（省略可能なフィールドが Box に入る）: 入れ子の path
    let leaf = |weight, parent| Some(Box::new(Leaf { weight, parent }));
    let tree = |children, leaf| Tree { children, leaf };
    expect!(
        tree(vec![tree(vec![], None), tree(vec![], leaf(-1, Some(Box::new(tree(vec![], leaf(-2, None))))))], None),
        "children[1].leaf.weight: min",
        "children[1].leaf.parent.leaf.weight: min",
    );
}

/// インデックスの model を型に持つフィールド（Requirement.RUSTVALID_REQ4 の表）。
#[test]
fn test_record() {
    let empty = Maps {
        by_name: ItemsByName(BTreeMap::new()),
        by_sku: PercentBySku(BTreeMap::new()),
        groups: ItemGroups(BTreeMap::new()),
        pages: vec![],
        opt: None,
        labels: Labels(BTreeMap::new()),
        counts: CountsBySku(BTreeMap::new()),
        nested: ItemsByGroup(BTreeMap::new()),
    };
    expect!(empty);
    let mut unnamed = item();
    unnamed.name = String::new();
    let mut bad_seller = item();
    bad_seller.seller = Email(s("x"));
    let sku = |v: &str| Sku(s(v));
    let m = Maps {
        by_name: ItemsByName(BTreeMap::from([(s("z"), empty_item()), (s("a"), item()), (s("m"), unnamed.clone())])),
        by_sku: PercentBySku(BTreeMap::from([(sku("ZZ-1"), Percent(0)), (sku("AA-1"), Percent(101)), (sku("MM-1"), Percent(50))])),
        groups: ItemGroups(BTreeMap::from([(s("g"), vec![item(), bad_seller])])),
        pages: vec![RatiosByName(BTreeMap::from([(s("b"), Ratio(11.0)), (s("a"), Ratio(0.0))])), RatiosByName(BTreeMap::new())],
        opt: Some(LinksByName(BTreeMap::from([
            (s("none"), None),
            (s("bad"), Some(Link(s("x")))),
            (s("ok"), Some(Link(s("https://example.com/")))),
        ]))),
        labels: Labels(BTreeMap::from([(String::new(), String::new())])),
        // キーは確かめない（Sku の形でないキーがあっても、違反にならない）
        counts: CountsBySku(BTreeMap::from([(sku("not a sku"), 1)])),
        // 値が、別のインデックスの model（入れ子）: 外のキー、内のキーの順
        nested: ItemsByGroup(BTreeMap::from([
            (s("g2"), ItemsByName(BTreeMap::from([(s("b"), empty_item())]))),
            (s("g1"), ItemsByName(BTreeMap::from([(s("ok"), item()), (s("a"), unnamed)]))),
        ])),
    };
    let mut want = vec![s("byName[m].name: length")];
    want.extend(empty_item_at("byName[z]"));
    want.extend(
        [
            "bySku[AA-1]: max",
            "bySku[ZZ-1]: min",
            "groups[g][1].seller: format",
            "pages[0][a]: min",
            "pages[0][b]: max",
            "opt[bad]: format",
            "nested[g1][a].name: length",
        ]
        .map(s),
    );
    want.extend(empty_item_at("nested[g2][b]"));
    check(&m, &want);
}

/// 型 T が、トレイト Validate を実装しているか（autoref の順で、実装していれば Has、していなければ HasNot のメソッドが選ばれる）。
struct Probe<T>(PhantomData<T>);

trait Has {
    fn has(&self) -> bool {
        true
    }
}
impl<T: Validate> Has for Probe<T> {}

trait HasNot {
    fn has(&self) -> bool {
        false
    }
}
impl<T> HasNot for &Probe<T> {}

macro_rules! has_validate {
    ($t:ty) => {
        (&Probe::<$t>(PhantomData)).has()
    };
}

#[test]
fn test_no_validate() {
    // 探り（Probe）が、Validate を持つ型を見分けること
    assert!(has_validate!(Item));
    assert!(has_validate!(Percent));
    assert!(has_validate!(Outcome));
    assert!(!has_validate!(String));
    // 制約のない scalar と model、制約をすべてなくした継承、アームに Validate を持つ型のない union、インデックスの model
    assert!(!has_validate!(Plain));
    assert!(!has_validate!(PlainCount));
    assert!(!has_validate!(Free));
    assert!(!has_validate!(Bare));
    assert!(!has_validate!(Shape));
    assert!(!has_validate!(ItemsByName));
    assert!(!has_validate!(PartiesByName));
    // 例外は、引数の型が Validate を持つ型でも、Validate を持たない（引数のない例外も）
    assert!(!has_validate!(Rejected));
    assert!(!has_validate!(Plainly));
    // その場で書いた model も、制約がなければ持たない
    assert!(!has_validate!(OutcomeSkipped));
    assert!(!has_validate!(PartyAnon));
    // 例外の引数の値は、それぞれの型の検証で、呼ぶ人が確かめられる（例外の値を確かめる者は、いない）
    expect!(Percent(0), "min");
}

/// 配列のフィールドに付けた length: 要素の数に掛かり、違反の名前は count。要素の文字数の違反（要素の型 Tag の length）とは、名前も、path も、
/// 違う。要素（1）の後に、数（2）。
#[test]
fn test_array_count() {
    let tags = |v: &[&str]| v.iter().map(|t| Tag(s(t))).collect::<Vec<_>>();
    expect!(
        Tagged {
            tags: tags(&["ok", "", "toolong", "x"]),
            notes: vec![s("a"), s("b"), s("c")],
            later: Some(vec![1]),
        },
        "tags[1]: length",
        "tags[2]: length",
        "tags: count",
        "notes: count",
        "later: count",
    );
    expect!(Tagged {
        tags: tags(&["a"]),
        notes: vec![String::new(), String::new()],
        later: Some(vec![1, 2]),
    });
    // 空の配列は、要素の数が 0。値のない、省略可能な配列は、確かめない（決定 RUSTVALID_ADR5）
    expect!(
        Tagged {
            tags: vec![],
            notes: vec![],
            later: None,
        },
        "tags: count"
    );
}

/// 省略可能な配列のフィールドに付けた length（plugins/valid/spec/valid.hozo の Check.Order の optional(T) の行）: 値がなければ（None）
/// 確かめず、空の配列（Some(vec![])）は、要素の数 0 として確かめる。
#[test]
fn test_optional_array_count() {
    expect!(Tagged {
        tags: vec![Tag(s("a"))],
        notes: vec![],
        later: None,
    });
    expect!(
        Tagged {
            tags: vec![Tag(s("a"))],
            notes: vec![],
            later: Some(vec![]),
        },
        "later: count"
    );
}

/// union の検証: 値が当たっているアームの検証を呼ぶ（この名前空間の model、別の名前空間の model と scalar）。制約のないアームは、確かめない。
/// path に、アームの名前は入らない。型の輪の中の union（アームの値と、省略可能なフィールドが Box）。
#[test]
fn test_union_arms() {
    let bad = Deal {
        buyer: Party::Named(Named { name: String::new() }),
        seller: Some(Party::At(address(""))),
        others: vec![Party::Mail(Email(s("x"))), Party::Anon(PartyAnon { n: 0 }), Party::Raw(String::new())],
        by_name: PartiesByName(BTreeMap::from([
            (s("b"), Party::Named(Named { name: String::new() })),
            (s("a"), Party::Mail(Email(s("nope")))),
        ])),
    };
    expect!(bad, "buyer.name: length", "seller.city: length", "others[0]: format", "byName[a]: format", "byName[b].name: length");
    expect!(Deal {
        buyer: Party::Named(Named { name: s("n") }),
        seller: None,
        others: vec![Party::At(address("c"))],
        by_name: PartiesByName(BTreeMap::new()),
    });
    // union そのものも、Validate を持つ
    expect!(Party::Mail(Email(s("x"))), "format");
    expect!(Party::Raw(String::new()));
    expect!(Outcome::Done(String::new()));
    expect!(Outcome::Skipped(OutcomeSkipped { why: String::new() }));
    expect!(
        Outcome::Failed(OutcomeFailed {
            code: 0,
            reason: s("r"),
            item: None,
        }),
        "code: min"
    );
    // 型の輪: Node の Branch（Box<NodeBranch>）と、その next（Option<Box<Node>>）
    let branch = |next: Option<Node>, depth| Node::Branch(Box::new(NodeBranch { next: next.map(Box::new), depth }));
    expect!(branch(Some(branch(Some(Node::Leaf(Named { name: String::new() })), -1)), 0), "next.next.name: length", "next.depth: min");
    expect!(branch(None, 0));
}

/// 違反の形（Requirement.RUSTVALID_REQ6）: ValidationError の表示と、std::error::Error。
#[test]
fn test_error() {
    let err = Paging {
        page: Percent(0),
        size: 1,
        sort: s("id"),
        link: Link(s("x")),
    }
    .validate()
    .unwrap_err();
    assert_eq!(err.to_string(), "validation failed: page: min; link: format");
    let boxed: Box<dyn std::error::Error> = Box::new(err);
    assert_eq!(boxed.to_string(), "validation failed: page: min; link: format");
}
