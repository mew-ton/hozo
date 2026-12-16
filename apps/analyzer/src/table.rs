//! 宣言の表（`spec/analyzer.hozo` の `Entry`）から、診断にする行を選ぶ葉（`duplicates`、`similar`、`coreNamed`）と、
//! 名前空間のブロック（`Space`）を選ぶ葉（`claimed`、`outermost`）。

use std::collections::{HashMap, HashSet};

use crate::generated::{Entry, Group, Kind, Space};
use crate::ranges::kind;

/// 核の型と形の名前（`main/docs/grammar.md`「予約語」の 14 語）。
pub(crate) const CORE_NAMES: &[&str] = &[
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

/// 分類 `Group` の条件。どの組でもない宣言は、`None`。
pub(crate) fn group(entry: &Entry) -> Option<Group> {
    match kind(&entry.declaration) {
        Kind::Model
        | Kind::Scalar
        | Kind::AmbientScalar
        | Kind::Union
        | Kind::Exception
        | Kind::Classify => Some(Group::Typed),
        Kind::State | Kind::Ambient | Kind::Op | Kind::Read | Kind::Effect | Kind::Decorator => {
            Some(Group::Applied)
        }
        Kind::Bind | Kind::Unknown => None,
    }
}

/// 葉 `folded` の、文字の畳み方。
pub(crate) fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// 葉 `similar`。`known` の行は、`table` のどの行よりも、前にあるものとして比べる。どの組でもない宣言は、比べない。
pub(crate) fn similar(table: &[Entry], known: &[Entry]) -> Vec<Entry> {
    // スコープと、組（`Typed` か）と、畳んだ名前ごとの、前の行の名前
    let mut names: HashMap<(String, bool, String), HashSet<String>> = HashMap::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut found = Vec::new();
    for (entry, listed) in known
        .iter()
        .map(|entry| (entry, false))
        .chain(table.iter().map(|entry| (entry, true)))
    {
        let scope = &entry.declaration.namespace;
        let name = &entry.name.text;
        // 葉 `duplicates` が返す行: 同じスコープに、同じ名前の、前の行がある
        let twice = !seen.insert((scope.clone(), name.clone()));
        let Some(group) = group(entry) else {
            continue;
        };
        let before = names
            .entry((scope.clone(), group == Group::Typed, folded(name)))
            .or_default();
        if listed && !twice && before.iter().any(|other| other != name) {
            found.push(entry.clone());
        }
        before.insert(name.clone());
    }
    found
}

/// 葉 `claimed`。
pub(crate) fn claimed(spaces: &[Space], vocabulary: &[Space]) -> Vec<Space> {
    let within = |name: &str, outer: &str| {
        name.strip_prefix(outer)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    spaces
        .iter()
        .filter(|space| {
            vocabulary
                .iter()
                .any(|known| within(&space.heading.name, &known.heading.name))
        })
        .cloned()
        .collect()
}

/// 葉 `outermost`。
pub(crate) fn outermost(spaces: &[Space]) -> Vec<Space> {
    let names: HashSet<&str> = spaces
        .iter()
        .map(|space| space.heading.name.as_str())
        .collect();
    spaces
        .iter()
        .filter(|space| !names.contains(space.heading.outer.as_str()))
        .cloned()
        .collect()
}

/// 葉 `coreNamed`。
pub(crate) fn core_named(table: &[Entry]) -> Vec<Entry> {
    table
        .iter()
        .filter(|entry| {
            group(entry) == Some(Group::Typed) && CORE_NAMES.contains(&entry.name.text.as_str())
        })
        .cloned()
        .collect()
}
