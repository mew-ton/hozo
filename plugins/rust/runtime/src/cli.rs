//! コマンドライン引数の解釈・表示・終了コード処理（RUSTCLI_REQ6）。
//!
//! フィールドごとの読み方（真偽フラグか、残り位置引数の `Vec` か、文字列の解釈方法）は
//! 型の [`Json::read`] をプローブして実行時に判定する。

mod line;
mod shown;
mod usage;

use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::io::Write;
use std::marker::PhantomData;

use serde::de::{self, DeserializeSeed, Deserializer, SeqAccess, Visitor};

use crate::{json, Json};

pub use line::*;
pub use shown::*;
pub use usage::*;

#[cfg(test)]
mod tests;
