//! 言語サーバー: LSP（3.17）の形と、hozoc の形を、写し合う。通信にも、ファイルにも、触れない。
//!
//! LSP の形の型（[`types`]）は、使う項目だけを持つ。項目の名前と意味のオーナーは、LSP の仕様。

mod diagnostics;
mod documents;
mod heads;
mod hover;
mod members;
mod messages;
mod pointing;
mod positions;
mod symbols;
pub mod types;
mod uris;
mod walk;

pub use diagnostics::{interrupted, published, unconfigured};
pub use documents::{changed, closed, open_at, opened, vocabulary};
pub use hover::hover;
pub use messages::{capabilities, encoding, received, root_of};
pub use pointing::definition;
pub use symbols::symbols;
