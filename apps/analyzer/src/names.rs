//! 名前の段: 宣言の表、名前空間のブロック、宣言の木から作る索引（`Names`）と、それを読む判定の葉。
//!
//! どの判定の葉も、仕様のファイル、語彙のファイルの順で、その中は、ファイルの順と宣言の並び（ANALYZER_REQ8）の順に返す。

use std::rc::Rc;

use crate::ambient::hozo::analyzer::Tree;
use crate::applied::Decorations;
use crate::generated::{Declared, ParseError, Reference, Rule, Token};
use crate::headed::Entry;
use crate::message::named;
use crate::resolve::{uses, Index, Lookup, Use};
use crate::rivals::clashing;
use crate::scoped::Heading;
use crate::table::{claimed, core_named, duplicates, similar, Space};
use crate::wired::{Placed, Wired};

/// 名前の段の材料（`Names`）。木と表は、段 3 の結果を写さずに共有し、索引は、宣言を写して持つ。
#[derive(Clone)]
pub struct Names {
    spec: Wired,
    vocabulary: Wired,
    index: Rc<Index>,
    decorations: Rc<Decorations>,
}

fn entries(read: &Wired) -> Vec<&Entry> {
    read.headed
        .files
        .iter()
        .flat_map(|file| &file.entries)
        .collect()
}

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

pub(crate) fn indexed(spec: &Wired, vocabulary: &Wired) -> Names {
    let own_spaces = spaces(spec);
    let supplied_spaces = spaces(vocabulary);
    let mut index = Index::new(
        entries(spec).into_iter().chain(entries(vocabulary)),
        own_spaces
            .iter()
            .chain(&supplied_spaces)
            .map(|space| space.heading.name.as_str()),
    );
    // 対象が state かは、対象の名前の引き当てで決まるので、索引を作った後に分ける
    let stated: Vec<(&str, &str)> = spec
        .files
        .iter()
        .chain(vocabulary.files.iter())
        .flat_map(|file| file.trees.iter().map(move |placed| (file, placed)))
        .filter_map(|(file, placed)| match &placed.tree {
            Tree::Classify(decl) if index.over_states(&file.path, &placed.namespace, decl) => {
                Some((placed.namespace.as_str(), decl.name.text.as_str()))
            }
            _ => None,
        })
        .collect();
    for (namespace, name) in stated {
        index.restate(namespace, name);
    }
    let trees = spec.files.iter().chain(vocabulary.files.iter());
    let placed = trees.flat_map(|file| &file.trees);
    let decorations =
        Decorations::new(placed.map(|placed| (placed.namespace.as_str(), &placed.tree)));
    Names {
        spec: spec.clone(),
        vocabulary: vocabulary.clone(),
        index: Rc::new(index),
        decorations: Rc::new(decorations),
    }
}

impl Names {
    pub(crate) fn index(&self) -> &Index {
        &self.index
    }

    pub(crate) fn decorations(&self) -> &Decorations {
        &self.decorations
    }

    /// 頭に誤りのない名前空間のブロック（仕様が先、書いた順）。
    pub(crate) fn headings(&self) -> impl Iterator<Item = &Heading> {
        self.spec
            .headed
            .scoped
            .files
            .iter()
            .chain(self.vocabulary.headed.scoped.files.iter())
            .flat_map(|file| file.headings.iter())
    }

    /// 仕様と語彙の、ファイルごとの木（仕様が先）。
    pub(crate) fn trees(&self) -> impl Iterator<Item = (&str, &Placed)> {
        self.spec
            .files
            .iter()
            .chain(self.vocabulary.files.iter())
            .flat_map(|file| {
                file.trees
                    .iter()
                    .map(move |placed| (file.path.as_str(), placed))
            })
    }

    /// 木に書いた名前と位置と、その引き当て（書いた順）。
    fn placed_lookups(&self) -> impl Iterator<Item = (&str, Use, Lookup<'_>)> {
        self.trees().flat_map(move |(path, placed)| {
            uses(&placed.tree).into_iter().map(move |used| {
                let found = self.index.lookup(&used.name, &placed.namespace);
                (path, used, found)
            })
        })
    }

    /// 木に書いた名前と、その引き当て（書いた順）。
    fn lookups(&self) -> impl Iterator<Item = (&str, Token, Lookup<'_>)> {
        self.placed_lookups()
            .map(|(path, used, found)| (path, used.name, found))
    }
}

fn each(rule: Rule, chosen: Vec<&Entry>, say: fn(&str) -> String) -> Vec<ParseError> {
    chosen
        .into_iter()
        .map(|entry| named(rule, &entry.file, &entry.name, say))
        .collect()
}

/// ANALYZER_REQ5
pub(crate) fn valid_unique(names: &Names) -> Vec<ParseError> {
    each(
        Rule::ResReq6,
        duplicates(&entries(&names.spec), &entries(&names.vocabulary)),
        |name| format!("同じスコープに、同じ名前の宣言が、前にある: {name}"),
    )
}

/// ANALYZER_REQ16
pub(crate) fn valid_vocabulary_unique(names: &Names) -> Vec<ParseError> {
    each(
        Rule::NsReq3,
        duplicates(&entries(&names.vocabulary), &[]),
        |name| format!("語彙の、同じスコープに、同じ名前の宣言が、前にある: {name}"),
    )
}

/// ANALYZER_REQ6
pub(crate) fn valid_core_names(names: &Names) -> Vec<ParseError> {
    let say = |name: &str| format!("核の型と形の名前は、型と分類の宣言の名前にできない: {name}");
    let mut found = each(Rule::ResReq7, core_named(&entries(&names.spec)), say);
    found.extend(each(
        Rule::ResReq7,
        core_named(&entries(&names.vocabulary)),
        say,
    ));
    found
}

/// ANALYZER_REQ18
pub(crate) fn valid_blocks(names: &Names) -> Vec<ParseError> {
    claimed(&spaces(&names.spec), &spaces(&names.vocabulary))
        .into_iter()
        .map(|space| {
            named(Rule::ResReq8, space.file, &space.heading.label, |_| {
                format!(
                    "語彙の名前空間か、その下に、仕様の名前空間のブロックを書いている: {}",
                    space.heading.name
                )
            })
        })
        .collect()
}

/// ANALYZER_REQ19
pub(crate) fn valid_similar(names: &Names) -> Vec<ParseError> {
    let say = |name: &str| {
        format!("同じスコープに、大文字と小文字と `_` だけが違う名前の宣言が、前にある: {name}")
    };
    let own = entries(&names.spec);
    let supplied = entries(&names.vocabulary);
    let mut found = each(Rule::ResReq11, similar(&own, &supplied), say);
    found.extend(each(Rule::ResReq11, similar(&supplied, &[]), say));
    found
}

/// ANALYZER_REQ20
pub(crate) fn valid_members(names: &Names) -> Vec<ParseError> {
    names
        .trees()
        .flat_map(|(path, placed)| {
            clashing(&placed.tree).into_iter().map(move |name| {
                named(Rule::ResReq12, path, name, |name| {
                    format!(
                        "同じ宣言の中に、同じか、大文字と小文字と `_` だけが違う名前が、前にある: {name}"
                    )
                })
            })
        })
        .collect()
}

/// ANALYZER_REQ21
pub(crate) fn valid_found(names: &Names) -> Vec<ParseError> {
    names
        .lookups()
        .filter(|(_, _, found)| matches!(found, Lookup::Missing))
        .map(|(path, name, _)| {
            named(Rule::ResReq1, path, &name, |name| {
                format!("{name} が見つからない")
            })
        })
        .collect()
}

/// ANALYZER_REQ22
pub(crate) fn valid_unambiguous(names: &Names) -> Vec<ParseError> {
    names
        .lookups()
        .filter(|(_, _, found)| matches!(found, Lookup::Ambiguous))
        .map(|(path, name, _)| {
            named(Rule::ResReq2, path, &name, |name| {
                format!("{name} は、名前空間の名前でも、宣言でもある所を通り、曖昧")
            })
        })
        .collect()
}

/// ANALYZER_REQ25
pub(crate) fn valid_accepted(names: &Names) -> Vec<ParseError> {
    names
        .placed_lookups()
        .filter(|(_, used, found)| match found {
            Lookup::Found(entry) => entry.sort.is_some_and(|sort| !used.place.accepts(sort)),
            _ => false,
        })
        .map(|(path, used, _)| {
            named(Rule::ResReq4, path, &used.name, |name| {
                format!("{name} は、この位置で受け付けない種類の宣言を指す")
            })
        })
        .collect()
}

/// ANALYZER_REQ23
pub(crate) fn resolved(names: &Names) -> Vec<Reference> {
    names
        .lookups()
        .filter_map(|(path, name, found)| match found {
            Lookup::Found(entry) => Some(Reference {
                file: path.to_string(),
                name,
                target: Declared {
                    file: entry.file.clone(),
                    namespace: entry.namespace.clone(),
                    name: entry.name.clone(),
                },
            }),
            _ => None,
        })
        .collect()
}
