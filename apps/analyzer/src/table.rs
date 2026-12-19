//! 宣言表と名前空間ブロックからの名前誤り検出。

use std::collections::{HashMap, HashSet};

use crate::headed::Entry;
use crate::ranges::Kind;
use crate::scoped::Heading;

pub(crate) struct Space<'a> {
    pub(crate) file: &'a str,
    pub(crate) heading: &'a Heading,
}

/// 宣言の名前の組（ANALYZER_REQ19）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Typed,
    Applied,
}

/// 核の型と形の名前。
pub(crate) const CORE_NAMES: &[&str] = &[
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

/// 付け先が重なるか（いずれかがデコレータ宣言でなければ重なる）。
fn overlaps(one: &Entry, other: &Entry) -> bool {
    match (&one.targets, &other.targets) {
        (Some(one), Some(other)) => one.iter().any(|target| other.contains(target)),
        _ => true,
    }
}

/// 同一スコープ内の重複宣言（付け先が重ならないデコレータ同士は除外。ANALYZER_REQ5）。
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

/// 小文字化＋ `_` 除去した比較用の名前。
pub(crate) fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// 同一スコープ・同一組で畳んだ名前が一致し表記が異なる宣言（完全一致は重複側で扱う）。
pub(crate) fn similar<'a>(table: &[&'a Entry], known: &[&'a Entry]) -> Vec<&'a Entry> {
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

/// 語彙の名前空間またはその配下にあり、外側ブロックがそうでない仕様ブロック。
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

/// 名前が核の型・形と衝突する型・分類宣言。
pub(crate) fn core_named<'a>(table: &[&'a Entry]) -> Vec<&'a Entry> {
    table
        .iter()
        .filter(|entry| {
            group(entry) == Some(Group::Typed) && CORE_NAMES.contains(&entry.name.text.as_str())
        })
        .copied()
        .collect()
}
