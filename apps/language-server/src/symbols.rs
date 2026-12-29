//! 宣言の木。

use hozo_analyzer::generated::{Symbol, SymbolKind};

use crate::positions::counted;
use crate::types::{DocumentSymbol, PositionEncoding, Range};

/// `outline` を、同じ形の `DocumentSymbol` の木にする。`name` は同じ。`range` と `selectionRange` は、`range` と
/// `selection` の始まりと終わりを、`positions::counted` で LSP の位置にしたもの（行は、`content` を分けたもの）。
///
/// | `SymbolKind` | `kind`（LSP の `SymbolKind` の数） |
/// |---|---|
/// | `Namespace` | 3（`Namespace`） |
/// | `Exception` | 5（`Class`） |
/// | `Bind` | 7（`Property`） |
/// | `Field` | 8（`Field`） |
/// | `Union`、`Classify` | 10（`Enum`） |
/// | `Decorator` | 11（`Interface`） |
/// | `Op` | 12（`Function`） |
/// | `State` | 13（`Variable`） |
/// | `Read` | 20（`Key`） |
/// | `Arm`、`Case` | 22（`EnumMember`） |
/// | `Model` | 23（`Struct`） |
/// | `Effect` | 24（`Event`） |
/// | `Scalar` | 26（`TypeParameter`） |
pub fn symbols(
    encoding: &PositionEncoding,
    content: &str,
    outline: &[Symbol],
) -> Vec<DocumentSymbol> {
    let range = |range: &hozo_common::generated::Range| Range {
        start: counted(encoding, Some(content), &range.start),
        end: counted(encoding, Some(content), &range.end),
    };
    let symbol = |each: &Symbol| DocumentSymbol {
        name: each.name.clone(),
        kind: match each.kind {
            SymbolKind::Namespace => 3,
            SymbolKind::Exception => 5,
            SymbolKind::Bind => 7,
            SymbolKind::Field => 8,
            SymbolKind::Union | SymbolKind::Classify => 10,
            SymbolKind::Decorator => 11,
            SymbolKind::Op => 12,
            SymbolKind::State => 13,
            SymbolKind::Read => 20,
            SymbolKind::Arm | SymbolKind::Case => 22,
            SymbolKind::Model => 23,
            SymbolKind::Effect => 24,
            SymbolKind::Scalar => 26,
        },
        range: range(&each.range),
        selection_range: range(&each.selection),
        children: symbols(encoding, content, &each.children),
    };
    outline.iter().map(symbol).collect()
}
