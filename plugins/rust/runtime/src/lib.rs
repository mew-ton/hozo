//! トランスパイラ `rust` 系の生成コードが使用するランタイム（RUST_REQ4〜RUST_REQ8・RUST_REQ12・RUST_REQ13）。

pub mod cli;
mod error;
pub mod json;
pub mod testing;
mod time;
pub mod valid;

pub use error::{classify, CaseError, ClassificationError, Error, Exception};
pub use json::Json;
pub use time::{Date, DateTime, Duration, TimeOfDay};
pub use valid::{Validate, ValidationError, Violation};

/// 効果の FQN。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effect(pub &'static str);
