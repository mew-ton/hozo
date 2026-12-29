//! 名前の段: 宣言の表、名前空間のブロック、宣言の木から作る索引（`Names`）と、それを読む判定の葉。
//!
//! どの判定の葉も、仕様のファイル、語彙のファイル、別のプロジェクトのファイルの順で、その中は、ファイルの順と宣言の並び
//! （ANALYZER_REQ8）の順に返す。

mod owners;

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};

use crate::ambient::hozo::analyzer::Tree;
use crate::applied::Decorations;
use crate::generated::{Declared, ParseError, ProjectFiles, Reference, Rule, Token};
use crate::headed::{Entry, Sort};
use crate::lexeme::piece;
use crate::message::{error, named};
use crate::resolve::{uses, Index, Lookup, Place, Use};
use crate::rivals::clashing;
use crate::scoped::Heading;
use crate::table::{claimed, core_named, duplicates, similar, Space};
use crate::wired::{Placed, Wired, WiredFile};

use owners::*;

/// 名前の段の材料（`Names`）。木と表は、段 3 の結果を写さずに共有し、索引は、宣言を写して持つ。
#[derive(Clone)]
pub struct Names {
    spec: Wired,
    vocabulary: Wired,
    /// 別のプロジェクトのファイルを読んだもの（ANALYZER_REQ102）。
    foreign: Option<Wired>,
    owners: Rc<Owners>,
    index: Rc<Index>,
    decorations: Rc<Decorations>,
}

pub(crate) fn indexed(spec: &Wired, vocabulary: &Wired) -> Names {
    assembled(spec, vocabulary, None, Owners::default())
}

/// ANALYZER_REQ102
pub(crate) fn foreign_files(projects: &[ProjectFiles]) -> Vec<SourceFile> {
    let files = projects.iter().flat_map(|project| &project.files);
    files.cloned().collect()
}

/// ANALYZER_REQ102
pub(crate) fn joined(names: &Names, foreign: &Wired, projects: &[ProjectFiles]) -> Names {
    let listed = projects.iter().enumerate();
    let owners = Owners {
        projects: projects
            .iter()
            .map(|project| (project.dir.clone(), project.direct))
            .collect(),
        by_file: listed
            .flat_map(|(at, project)| {
                project
                    .files
                    .iter()
                    .map(move |file| (file.path.clone(), at))
            })
            .collect(),
    };
    assembled(&names.spec, &names.vocabulary, Some(foreign), owners)
}

/// ANALYZER_REQ5、ANALYZER_REQ102
pub(crate) fn valid_unique(names: &Names) -> Vec<ParseError> {
    let say = |name: &str| format!("同じスコープに、同じ名前の宣言が、前にある: {name}");
    let supplied = entries(&names.vocabulary);
    let foreign = names.foreign_entries();
    let known: Vec<&Entry> = supplied.iter().chain(&foreign).copied().collect();
    let mut found = each(
        Rule::ResReq6,
        duplicates(&entries(&names.spec), &known),
        say,
    );
    found.extend(each(Rule::ResReq6, duplicates(&foreign, &supplied), say));
    found
}

/// ANALYZER_REQ102
pub(crate) fn valid_visible(names: &Names) -> Vec<ParseError> {
    names
        .placed_lookups()
        .filter(|(path, _, found)| match found {
            Lookup::Found(entry) | Lookup::Reached(entry, _) => names.hidden_from(path, entry),
            _ => false,
        })
        .map(|(path, used, _)| {
            named(Rule::ResReq1, path, &used.name, |name| {
                format!(
                    "{name} は、別のプロジェクトの、見えない宣言を指す（`export` を書いていないか、設定の `projects` に書いていないプロジェクトの宣言）"
                )
            })
        })
        .collect()
}

/// 診断のうち、別のプロジェクトのファイルを指さないもの（ANALYZER_REQ102）。
pub(crate) fn kept(diagnostics: &[Diagnostic], names: &Names) -> Vec<Diagnostic> {
    let own = |found: &&Diagnostic| {
        let file = found.file.as_deref();
        file.is_none_or(|path| names.project_of(path).is_none())
    };
    diagnostics.iter().filter(own).cloned().collect()
}

/// 構文の誤りか、error の診断のあった、別のプロジェクトの `dir`（ANALYZER_REQ102）。
pub(crate) fn unreadable(diagnostics: &[Diagnostic], names: &Names) -> Vec<String> {
    let errors = diagnostics
        .iter()
        .filter(|found| found.severity == Severity::Error)
        .filter_map(|found| found.file.as_deref());
    let headed = names.foreign.iter().map(|read| &read.headed);
    let scopes = headed.clone().flat_map(|headed| {
        let files = headed.scoped.files.iter();
        files.flat_map(|file| file.misplaced.iter())
    });
    let heads = headed.flat_map(|headed| headed.files.iter().flat_map(|file| &file.mistakes));
    let bodies = names.foreign.iter().flat_map(|read| {
        let files = read.files.iter();
        files.flat_map(|file| file.mistakes.iter())
    });
    let unread = scopes.chain(heads).chain(bodies);
    let broken: BTreeSet<usize> = errors
        .chain(unread.map(|mistake| mistake.file.as_str()))
        .filter_map(|path| names.project_of(path))
        .collect();
    let dirs = broken.into_iter().map(|at| names.projects()[at].0.clone());
    dirs.collect()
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
    found.extend(each(
        Rule::ResReq7,
        core_named(&names.foreign_entries()),
        say,
    ));
    found
}

/// ANALYZER_REQ18
pub(crate) fn valid_blocks(names: &Names) -> Vec<ParseError> {
    let written = [Some(&names.spec), names.foreign.as_ref()];
    let written: Vec<Space<'_>> = written.into_iter().flatten().flat_map(spaces).collect();
    claimed(&written, &spaces(&names.vocabulary))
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
    let foreign = names.foreign_entries();
    let known: Vec<&Entry> = supplied.iter().chain(&foreign).copied().collect();
    let mut found = each(Rule::ResReq11, similar(&own, &known), say);
    found.extend(each(Rule::ResReq11, similar(&supplied, &[]), say));
    found.extend(each(Rule::ResReq11, similar(&foreign, &supplied), say));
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
        .filter(|(path, used, found)| match found {
            Lookup::Found(entry) if names.hidden_from(path, entry) => false,
            Lookup::Found(entry) => entry
                .sort
                .is_some_and(|sort| !used.place.accepts(sort, entry.implicit)),
            _ => false,
        })
        .map(|(path, used, _)| {
            named(Rule::ResReq4, path, &used.name, |name| {
                format!("{name} は、この位置で受け付けない種類の宣言を指す")
            })
        })
        .collect()
}

/// ANALYZER_REQ82
pub(crate) fn valid_reached(names: &Names) -> Vec<ParseError> {
    names
        .spaced_lookups()
        .filter_map(|(path, namespace, used, found)| {
            let (rule, at, message) = match found {
                Lookup::Found(entry) | Lookup::Reached(entry, _)
                    if names.hidden_from(path, entry) =>
                {
                    return None
                }
                Lookup::Reached(entry, taken) => reached(names, &used, entry, taken, namespace)?,
                Lookup::Found(entry) if used.place == Place::Transition => {
                    let held = matches!(entry.sort, Some(Sort::State | Sort::States));
                    (held && entry.namespace != namespace).then(|| {
                        let message = format!(
                            "別の名前空間の状態 {} は、遷移の宛先に書けない",
                            used.name.text
                        );
                        (Rule::ResReq5, used.name.clone(), message)
                    })?
                }
                _ => return None,
            };
            Some(error(rule, path, at, message))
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
                local: false,
            }),
            _ => None,
        })
        .collect()
}
