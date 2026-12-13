//! 宣言の表（`spec/analyzer.hozo` の `Entry`）から、診断にする行を選ぶ葉: `duplicates` と `coreNamed`。

use std::collections::HashSet;

use crate::generated::{Entry, Kind};
use crate::ranges::kind;

/// 核の型と形の名前（`main/docs/grammar.md`「予約語」の 14 語）。
const CORE_NAMES: &[&str] = &[
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

/// 葉 `duplicates`。スコープは `Declaration.namespace`、名前は `Entry.name` の文字。`known` の行は、`table` のどの行よりも、
/// 前にあるものとして比べる。
pub(crate) fn duplicates(table: &[Entry], known: &[Entry]) -> Vec<Entry> {
    let key = |entry: &'_ Entry| (entry.declaration.namespace.clone(), entry.name.text.clone());
    let mut seen: HashSet<(String, String)> = known.iter().map(key).collect();
    table
        .iter()
        .filter(|entry| !seen.insert(key(entry)))
        .cloned()
        .collect()
}

/// 葉 `coreNamed`。
pub(crate) fn core_named(table: &[Entry]) -> Vec<Entry> {
    let typed = |entry: &Entry| {
        matches!(
            kind(&entry.declaration),
            Kind::Model | Kind::Scalar | Kind::Union | Kind::Exception | Kind::Classify
        )
    };
    table
        .iter()
        .filter(|entry| typed(entry) && CORE_NAMES.contains(&entry.name.text.as_str()))
        .cloned()
        .collect()
}
