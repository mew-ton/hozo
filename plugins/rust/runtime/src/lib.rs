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
//! - 制約の検証（[`Validate`] の `impl` は、基底が、どの型にも出す。中身を埋めるのは、トランスパイラ `rust-valid` などの相乗り。確かめる口の形の
//!   持ち主は `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ4` の「確かめる口」、`rust-valid` の出力だけが使う名前の形の持ち主は
//!   `plugins/rust-valid/spec/rust-valid.hozo` の `Requirement.RUSTVALID_REQ6`）: [`Validate`]、[`ValidationError`]、[`Violation`] と、モジュール [`valid`]
//! - コマンドラインの骨組み（トランスパイラ `rust-cli` が出したコードが使うもの。形の持ち主は `plugins/rust-cli/spec/rust-cli.hozo` の
//!   `Requirement.RUSTCLI_REQ6`）: モジュール [`cli`]
//! - テストのためのもの（基底のテストのモジュール `testkit` と、相乗り `rust-design` の出力と、人が書く要求の入れ物（`plugins/rust-design/spec/rust-design.hozo` の `Requirement.RUSTDESIGN_REQ3`）が使うもの。形の持ち主は `Requirement.RUST_REQ12`、`RUST_REQ13`）:
//!   モジュール [`testing`]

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

/// 効果の名前。値は、効果の FQN（`store.createUser`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effect(pub &'static str);
