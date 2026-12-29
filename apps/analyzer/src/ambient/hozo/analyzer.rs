//! 名前空間 `hozo.analyzer` の `ambient` の型（RUST_REQ4）。
//!
//! 宣言一つの未解決構文木（`Tree`）と各段の結果型（`Scoped`・`Headed`・`Wired`）、判定単位（`Code`）、名前の段の材料（`Names`）を置く。
//! 各ノードの `range` は `ANALYZER_REQ8` に従う。
//! 和の型は読み取り時に一度構築して移動するだけなので、選択肢を `Box` で包まずに保持する。

#![allow(clippy::large_enum_variant)]

mod exception_decl;
mod for_loop;
mod type_expr;

use crate::generated::Token;

pub use crate::headed::Headed;
pub use crate::names::Names;
pub use crate::scoped::Scoped;
pub use crate::valid::Code;
pub use crate::wired::Wired;

pub use exception_decl::*;
pub use for_loop::*;
pub use type_expr::*;
