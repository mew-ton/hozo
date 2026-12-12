//! IR 生成。設計は `spec/analyzer.hozo`。

use std::rc::Rc;

#[rustfmt::skip]
pub mod generated;

/// 葉と、分類の述語の実装。
pub struct Analyzer;

impl generated::Leaves for Analyzer {}

impl generated::BlockCases for Analyzer {}

impl generated::BoundaryCases for Analyzer {}

impl generated::KindCases for Analyzer {}

impl generated::ModelMemberCases for Analyzer {}

impl generated::RoleCases for Analyzer {}

impl generated::WordCases for Analyzer {}

/// 名前空間 `hozo.analyzer` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    let analyzer = Rc::new(Analyzer);
    generated::Impl::new(
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer,
    )
}
