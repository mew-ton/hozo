//! トランスパイラ `rust` が出したコードが使うもの。
//!
//! 生成したコードが書く名前（`hozo_runtime::…`）の形の持ち主は、`plugins/rust/spec/rust.hozo` の要求
//! （`Requirement.RUST_REQ4`〜`RUST_REQ8`）。このクレートは、その形を、実装する。
//!
//! - 失敗: [`Error`]、[`Exception`]、[`ClassificationError`]、[`CaseError`]
//! - 核の型: [`DateTime`]、[`Date`]、[`TimeOfDay`]、[`Duration`]
//! - 効果の名前: [`Effect`]
//! - 述語で決まる分類の判定: [`classify`]
//! - JSON の読み書き: [`Json`] と、モジュール [`json`]

mod error;
pub mod json;
mod time;

pub use error::{classify, CaseError, ClassificationError, Error, Exception};
pub use json::Json;
pub use time::{Date, DateTime, Duration, TimeOfDay};

/// 効果の名前。値は、効果の FQN（`store.createUser`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effect(pub &'static str);
