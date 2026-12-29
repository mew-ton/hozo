//! JSON の読み書き（RUST_REQ5）。
//!
//! `serde_json`（`arbitrary_precision` 有効）上で実装する。重複キーは後勝ちで読み、
//! model・インデックス model では上書き前の値も型検証する。
//! `$serde_json::private::Number` で始まるオブジェクトは `arbitrary_precision` の数値表現として扱う。

mod buffered;
mod codec;
mod objects;
mod tree_seed;

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use crate::{Date, DateTime, Duration, TimeOfDay};

pub use buffered::*;
pub use codec::*;
pub use objects::*;
pub use tree_seed::*;

#[cfg(test)]
mod tests;
