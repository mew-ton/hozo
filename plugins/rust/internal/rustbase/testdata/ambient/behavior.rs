//! 入力 ambient の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! ambient の型は、人の型（piggyback/src/lib.rs のモジュール ambient）を、名前空間のモジュールから指す。元の型の位置に渡す値は、
//! 人が書いた From で包まれる。

use rusttest_crate::html::{AnchorElement, Element, Impl, Ops};
use rusttest_crate::page::Link;

#[test]
fn names_the_human_types() {
    let element: Element = rusttest_crate::ambient::html::Element(String::from("div"));
    let link: Link = rusttest_crate::ambient::page::Link(String::from("/top"));
    assert_eq!(element.0, "div");
    assert_eq!(link.0, "/top");
}

#[test]
fn keep_returns_a_copy_of_the_value() {
    let ops = Impl::new();
    let element = Element(String::from("div"));
    assert_eq!(ops.keep(&element).unwrap(), Element(String::from("div")));
}

#[test]
fn widen_wraps_the_value_with_from() {
    let ops = Impl::new();
    let link = AnchorElement(String::from("/top"));
    assert_eq!(
        ops.widen(&link).unwrap(),
        Element(String::from("a href=/top"))
    );
}

#[test]
fn pass_wraps_the_argument_with_from() {
    let ops: &dyn Ops = &Impl::new();
    let link = AnchorElement(String::from("/top"));
    assert_eq!(
        ops.pass(&link).unwrap(),
        Element(String::from("a href=/top"))
    );
}
