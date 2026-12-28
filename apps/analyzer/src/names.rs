//! 名前の段: 宣言の表、名前空間のブロック、宣言の木から作る索引（`Names`）と、それを読む判定の葉。
//!
//! どの判定の葉も、仕様のファイル、語彙のファイル、別のプロジェクトのファイルの順で、その中は、ファイルの順と宣言の並び
//! （ANALYZER_REQ8）の順に返す。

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

/// 別のプロジェクトと、そのファイル。
#[derive(Default)]
struct Owners {
    /// プロジェクトごとの `dir` と `direct`（渡した順）。
    projects: Vec<(String, bool)>,
    /// ファイルのパスから、プロジェクトの添字へ。
    by_file: HashMap<String, usize>,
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

fn assembled(spec: &Wired, vocabulary: &Wired, foreign: Option<&Wired>, owners: Owners) -> Names {
    let read = || {
        [Some(spec), Some(vocabulary), foreign]
            .into_iter()
            .flatten()
    };
    let all_spaces: Vec<Space<'_>> = read().flat_map(spaces).collect();
    let mut index = Index::new(
        read().flat_map(entries),
        all_spaces.iter().map(|space| space.heading.name.as_str()),
    );
    // 対象が state かは、対象の名前の引き当てで決まるので、索引を作った後に分ける
    let stated: Vec<(&str, &str)> = read()
        .flat_map(|read| read.files.iter())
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
    let trees = read().flat_map(|read| read.files.iter());
    let placed = trees.flat_map(|file| &file.trees);
    let decorations =
        Decorations::new(placed.map(|placed| (placed.namespace.as_str(), &placed.tree)));
    Names {
        spec: spec.clone(),
        vocabulary: vocabulary.clone(),
        foreign: foreign.cloned(),
        owners: Rc::new(owners),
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

    /// 読んだもの: 仕様、語彙、別のプロジェクトの順。
    fn read(&self) -> impl Iterator<Item = &Wired> {
        [&self.spec, &self.vocabulary]
            .into_iter()
            .chain(&self.foreign)
    }

    fn files(&self) -> impl Iterator<Item = &WiredFile> {
        self.read().flat_map(|read| read.files.iter())
    }

    /// 別のプロジェクトの宣言の表（渡した順）。
    fn foreign_entries(&self) -> Vec<&Entry> {
        self.foreign.iter().flat_map(entries).collect()
    }

    /// ファイル `path` が、別のプロジェクトのものなら、そのプロジェクトの添字。
    pub(crate) fn project_of(&self, path: &str) -> Option<usize> {
        self.owners.by_file.get(path).copied()
    }

    /// 別のプロジェクトの `dir` と `direct`（渡した順）。
    pub(crate) fn projects(&self) -> &[(String, bool)] {
        &self.owners.projects
    }

    /// ファイル `path` に書いた名前から、宣言 `entry` が見えないか（ANALYZER_REQ102）。
    pub(crate) fn hidden_from(&self, path: &str, entry: &Entry) -> bool {
        let shown = |at: usize| entry.exported && self.owners.projects[at].1;
        self.project_of(path).is_none() && self.project_of(&entry.file).is_some_and(|at| !shown(at))
    }

    /// 頭に誤りのない名前空間のブロック（仕様、語彙、別のプロジェクトの順で、書いた順）。
    pub(crate) fn headings(&self) -> impl Iterator<Item = &Heading> {
        self.headings_in().map(|(_, heading)| heading)
    }

    /// `headings` と同じブロックと、それを書いたファイルのパス。
    pub(crate) fn headings_in(&self) -> impl Iterator<Item = (&str, &Heading)> {
        let files = self.read().flat_map(|read| read.headed.scoped.files.iter());
        files.flat_map(|file| {
            file.headings
                .iter()
                .map(move |heading| (file.path.as_str(), heading))
        })
    }

    /// ファイルごとの木（仕様、語彙、別のプロジェクトの順）。
    pub(crate) fn trees(&self) -> impl Iterator<Item = (&str, &Placed)> {
        self.files().flat_map(|file| {
            file.trees
                .iter()
                .map(move |placed| (file.path.as_str(), placed))
        })
    }

    /// 木に書いた名前と位置と、書いた所の名前空間と、その引き当て（書いた順）。
    fn spaced_lookups(&self) -> impl Iterator<Item = (&str, &str, Use, Lookup<'_>)> {
        self.trees().flat_map(move |(path, placed)| {
            uses(&placed.tree).into_iter().map(move |used| {
                let found = self.index.lookup(&used.name, &placed.namespace);
                (path, placed.namespace.as_str(), used, found)
            })
        })
    }

    /// 木に書いた名前と位置と、その引き当て（書いた順）。
    fn placed_lookups(&self) -> impl Iterator<Item = (&str, Use, Lookup<'_>)> {
        self.spaced_lookups()
            .map(|(path, _, used, found)| (path, used, found))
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

/// 宣言 `entry` の先の、最初の要素 `first` が、辿れるか。
fn stepped(names: &Names, entry: &Entry, first: &str) -> bool {
    if entry.sort == Some(Sort::State) {
        return matches!(first, "post" | "put" | "delete");
    }
    let mut trees = names.trees().filter(|(path, _)| *path == entry.file);
    trees.any(|(_, placed)| match &placed.tree {
        Tree::Union(decl) if decl.name == entry.name => {
            let mut arms = decl.members.iter().filter(|member| member.type_.is_some());
            arms.any(|arm| arm.name.text == first)
        }
        Tree::Classify(decl) if decl.name == entry.name => {
            decl.cases.iter().any(|case| case.name.text == first)
        }
        _ => false,
    })
}

/// 宣言の先を辿る名前 `used` の診断: 規則、位置、文。
fn reached(
    names: &Names,
    used: &Use,
    entry: &Entry,
    taken: usize,
    namespace: &str,
) -> Option<(Rule, Token, String)> {
    let sort = entry.sort?;
    if used.place == Place::Unjudged {
        return None;
    }
    let name = &used.name;
    let count = name.text.split('.').count();
    let classified = matches!(sort, Sort::Classify | Sort::Raised | Sort::States);
    if used.place == Place::Row && classified && count == taken + 1 {
        return None;
    }
    let first = piece(name, taken, taken + 1);
    let lost = if !stepped(names, entry, &first.text) {
        Some(taken)
    } else {
        (count > taken + 1).then_some(taken + 1)
    };
    if let Some(lost) = lost {
        let element = piece(name, lost, lost + 1);
        let message = format!(
            "{} の先に、要素 {} は、辿れない",
            piece(name, 0, lost).text,
            element.text
        );
        return Some((Rule::ResReq3, element, message));
    }
    let foreign = entry.namespace != namespace;
    let stated = |at: Token| {
        let message = format!("別の名前空間の state {} は、書けない", entry.name.text);
        foreign.then_some((Rule::ResReq5, at, message))
    };
    match (used.place, sort) {
        (Place::Case, Sort::Classify) => None,
        (Place::Target, Sort::State) => stated(piece(name, 0, taken)),
        (Place::Effect, Sort::State) => None,
        (Place::Called, Sort::State) => stated(name.clone()),
        _ => {
            let message = format!("この位置に、{} は、書けない", name.text);
            Some((Rule::ResReq4, name.clone(), message))
        }
    }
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
