//! 宣言の表（[`Entry`]）と、名前空間のブロック（[`Space`]）から、名前の誤りになるものを選ぶ: 同じ名前の宣言
//! （[`duplicates`]）、似た名前の宣言（[`similar`]）、核の型と形の名前の宣言（[`core_named`]）、語彙の名前空間に書いた
//! ブロック（[`claimed`]）。

use std::collections::{HashMap, HashSet};

use crate::headed::Entry;
use crate::ranges::Kind;
use crate::scoped::Heading;

/// 名前空間のブロック一つと、そのファイルのパス。
pub(crate) struct Space<'a> {
    pub(crate) file: &'a str,
    pub(crate) heading: &'a Heading,
}

/// 宣言の名前の組（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ19`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// 型の位置に書く名前
    Typed,
    /// 呼ぶ、付ける、読む名前
    Applied,
}

/// 核の型と形の名前（`main/spec/grammar.hozo`「予約語」の 14 語）。
pub(crate) const CORE_NAMES: &[&str] = &[
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

/// 二つの行の、付け先が重なるか: どちらかが付け先を持たなければ、重なる（`Entry.targets`）。
fn overlaps(one: &Entry, other: &Entry) -> bool {
    match (&one.targets, &other.targets) {
        (Some(one), Some(other)) => one.iter().any(|target| other.contains(target)),
        _ => true,
    }
}

/// 宣言の表 `table` のうち、同じスコープに、同じ名前の、前の行があるもの。付け先の重ならない、デコレータの宣言どうしは、比べない
/// （`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ5`）。`known` の行は、`table` のどの行よりも、前にあるものとして比べる。
pub(crate) fn duplicates<'a>(table: &[&'a Entry], known: &[&Entry]) -> Vec<&'a Entry> {
    let key = |entry: &Entry| (entry.namespace.clone(), entry.name.text.clone());
    let mut seen: HashMap<(String, String), Vec<&Entry>> = HashMap::new();
    for entry in known {
        seen.entry(key(entry)).or_default().push(entry);
    }
    let mut found = Vec::new();
    for entry in table {
        let before = seen.entry(key(entry)).or_default();
        if before.iter().any(|other| overlaps(entry, other)) {
            found.push(*entry);
        }
        before.push(entry);
    }
    found
}

/// 宣言の名前の組。どの組でもない宣言は、`None`。
fn group(entry: &Entry) -> Option<Group> {
    match entry.kind {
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

/// 畳んだ名前: 大文字を小文字にし、`_` を除いたもの。
pub(crate) fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// 宣言の表 `table` のうち、同じスコープの、同じ組に、畳んだ名前が同じで、名前の違う、前の行があるもの。同じ名前の、前の行が
/// ある行は、選ばない。`known` の行は、`table` のどの行よりも、前にあるものとして比べる。どの組でもない宣言は、比べない。
pub(crate) fn similar<'a>(table: &[&'a Entry], known: &[&'a Entry]) -> Vec<&'a Entry> {
    // スコープと、組（`Typed` か）と、畳んだ名前ごとの、前の行の名前
    let mut names: HashMap<(String, bool, String), HashSet<String>> = HashMap::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut found = Vec::new();
    for (entry, listed) in known
        .iter()
        .map(|entry| (*entry, false))
        .chain(table.iter().map(|entry| (*entry, true)))
    {
        let scope = &entry.namespace;
        let name = &entry.name.text;
        // [`duplicates`] が返す行: 同じスコープに、同じ名前の、前の行がある
        let twice = !seen.insert((scope.clone(), name.clone()));
        let Some(group) = group(entry) else {
            continue;
        };
        let before = names
            .entry((scope.clone(), group == Group::Typed, folded(name)))
            .or_default();
        if listed && !twice && before.iter().any(|other| other != name) {
            found.push(entry);
        }
        before.insert(name.clone());
    }
    found
}

/// 仕様のブロック `spaces` のうち、名前が、語彙の名前空間と同じか、その下にあり、外側のブロックが、そうでないもの。
pub(crate) fn claimed<'s, 'a>(
    spaces: &'s [Space<'a>],
    vocabulary: &[Space<'_>],
) -> Vec<&'s Space<'a>> {
    let within = |name: &str, outer: &str| {
        name.strip_prefix(outer)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    let inside: Vec<&Space<'a>> = spaces
        .iter()
        .filter(|space| {
            vocabulary
                .iter()
                .any(|known| within(&space.heading.name, &known.heading.name))
        })
        .collect();
    let names: HashSet<&str> = inside
        .iter()
        .map(|space| space.heading.name.as_str())
        .collect();
    inside
        .into_iter()
        .filter(|space| !names.contains(space.heading.outer.as_str()))
        .collect()
}

/// 宣言の表 `table` のうち、名前が、核の型と形の名前の、型と分類の宣言。
pub(crate) fn core_named<'a>(table: &[&'a Entry]) -> Vec<&'a Entry> {
    table
        .iter()
        .filter(|entry| {
            group(entry) == Some(Group::Typed) && CORE_NAMES.contains(&entry.name.text.as_str())
        })
        .copied()
        .collect()
}
