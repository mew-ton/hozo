//! 名前の段（葉 `linked`）: 仕様のファイルと、語彙のファイルの、宣言の表と、名前空間のブロックと、宣言の木から、名前を確かめ、
//! 木に書いた名前を解決する。名前の決まりの持ち主は `main/spec/resolve.hozo`。

use crate::generated::{Declared, Linked, Named, Reference};
use crate::headed::Entry;
use crate::message::named;
use crate::resolve::{uses, Index, Lookup};
use crate::rivals::clashing;
use crate::table::{claimed, core_named, duplicates, similar, Space};
use crate::wired::Wired;

/// 読んだファイルの並びの、宣言の表。ファイルの順、その中は、書いた順。
fn entries(read: &Wired) -> Vec<&Entry> {
    read.headed
        .files
        .iter()
        .flat_map(|file| &file.entries)
        .collect()
}

/// 読んだファイルの並びの、名前空間のブロック。ファイルの順、その中は、始まりの順。
fn spaces(read: &Wired) -> Vec<Space<'_>> {
    read.headed
        .scoped
        .files
        .iter()
        .flat_map(|file| {
            file.headings.iter().map(|heading| Space {
                file: &file.path,
                heading,
            })
        })
        .collect()
}

/// 宣言の表の行 `chosen` を、名前の誤りにする。メッセージは、`say` が、名前の字句の表示から作る。
fn each(chosen: Vec<&Entry>, say: fn(&str) -> String) -> Vec<Named> {
    chosen
        .into_iter()
        .map(|entry| named(&entry.file, &entry.name, say))
        .collect()
}

/// 葉 `linked`。
pub(crate) fn linked(spec: &Wired, vocabulary: &Wired) -> Linked {
    let own = entries(spec);
    let supplied = entries(vocabulary);
    let own_spaces = spaces(spec);
    let supplied_spaces = spaces(vocabulary);

    let duplicates_found = each(duplicates(&own, &supplied), |name| {
        format!("同じスコープに、同じ名前の宣言が、前にある: {name}")
    });
    let vocabulary_duplicates = each(duplicates(&supplied, &[]), |name| {
        format!("語彙の、同じスコープに、同じ名前の宣言が、前にある: {name}")
    });
    let core_name =
        |name: &str| format!("核の型と形の名前は、型と分類の宣言の名前にできない: {name}");
    let mut core = each(core_named(&own), core_name);
    core.extend(each(core_named(&supplied), core_name));
    let alike = |name: &str| {
        format!("同じスコープに、大文字と小文字と `_` だけが違う名前の宣言が、前にある: {name}")
    };
    let mut similar_found = each(similar(&own, &supplied), alike);
    similar_found.extend(each(similar(&supplied, &[]), alike));
    let claimed_found = claimed(&own_spaces, &supplied_spaces)
        .into_iter()
        .map(|space| Named {
            file: space.file.to_string(),
            name: space.heading.label.clone(),
            message: format!(
                "語彙の名前空間か、その下に、仕様の名前空間のブロックを書いている: {}",
                space.heading.name
            ),
        })
        .collect();

    let mut clashing_found = Vec::new();
    let mut missing = Vec::new();
    let mut ambiguous = Vec::new();
    let mut references = Vec::new();
    let index = Index::new(
        own.iter().chain(&supplied).copied(),
        own_spaces
            .iter()
            .chain(&supplied_spaces)
            .map(|space| space.heading.name.as_str()),
    );
    for file in spec.files.iter().chain(vocabulary.files.iter()) {
        for placed in &file.trees {
            for name in clashing(&placed.tree) {
                clashing_found.push(named(&file.path, name, |name| {
                    format!(
                        "同じ宣言の中に、同じか、大文字と小文字と `_` だけが違う名前が、前にある: {name}"
                    )
                }));
            }
        }
    }
    for file in spec.files.iter().chain(vocabulary.files.iter()) {
        for placed in &file.trees {
            for name in uses(&placed.tree) {
                match index.lookup(&name, &placed.namespace) {
                    Lookup::Found(entry) => references.push(Reference {
                        file: file.path.clone(),
                        name,
                        target: Declared {
                            file: entry.file.clone(),
                            namespace: entry.namespace.clone(),
                            name: entry.name.clone(),
                        },
                    }),
                    Lookup::Missing => missing.push(named(&file.path, &name, |name| {
                        format!("{name} が見つからない")
                    })),
                    Lookup::Ambiguous => ambiguous.push(named(&file.path, &name, |name| {
                        format!("{name} は、名前空間の名前でも、宣言でもある所を通り、曖昧")
                    })),
                    Lookup::Namespace | Lookup::Member => {}
                }
            }
        }
    }
    Linked {
        duplicates: duplicates_found,
        vocabulary_duplicates,
        core_named: core,
        claimed: claimed_found,
        similar: similar_found,
        clashing: clashing_found,
        missing,
        ambiguous,
        references,
    }
}
