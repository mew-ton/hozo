//! IR 生成。設計は `spec/analyzer.hozo`。

use std::rc::Rc;

#[rustfmt::skip]
pub mod generated;

/// 葉の実装。
pub struct Analyzer;

impl generated::Leaves for Analyzer {}

/// 名前空間 `hozo.analyzer` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Analyzer))
}
