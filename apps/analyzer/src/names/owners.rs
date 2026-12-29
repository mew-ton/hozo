use super::*;

/// 別のプロジェクトと、そのファイル。
#[derive(Default)]
pub(super) struct Owners {
    /// プロジェクトごとの `dir` と `direct`（渡した順）。
    pub(super) projects: Vec<(String, bool)>,
    /// ファイルのパスから、プロジェクトの添字へ。
    pub(super) by_file: HashMap<String, usize>,
}

pub(super) fn entries(read: &Wired) -> Vec<&Entry> {
    read.headed
        .files
        .iter()
        .flat_map(|file| &file.entries)
        .collect()
}

pub(super) fn spaces(read: &Wired) -> Vec<Space<'_>> {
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

pub(super) fn assembled(
    spec: &Wired,
    vocabulary: &Wired,
    foreign: Option<&Wired>,
    owners: Owners,
) -> Names {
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
    pub(super) fn read(&self) -> impl Iterator<Item = &Wired> {
        [&self.spec, &self.vocabulary]
            .into_iter()
            .chain(&self.foreign)
    }

    pub(super) fn files(&self) -> impl Iterator<Item = &WiredFile> {
        self.read().flat_map(|read| read.files.iter())
    }

    /// 別のプロジェクトの宣言の表（渡した順）。
    pub(super) fn foreign_entries(&self) -> Vec<&Entry> {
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
    pub(super) fn spaced_lookups(&self) -> impl Iterator<Item = (&str, &str, Use, Lookup<'_>)> {
        self.trees().flat_map(move |(path, placed)| {
            uses(&placed.tree).into_iter().map(move |used| {
                let found = self.index.lookup(&used.name, &placed.namespace);
                (path, placed.namespace.as_str(), used, found)
            })
        })
    }

    /// 木に書いた名前と位置と、その引き当て（書いた順）。
    pub(super) fn placed_lookups(&self) -> impl Iterator<Item = (&str, Use, Lookup<'_>)> {
        self.spaced_lookups()
            .map(|(path, _, used, found)| (path, used, found))
    }

    /// 木に書いた名前と、その引き当て（書いた順）。
    pub(super) fn lookups(&self) -> impl Iterator<Item = (&str, Token, Lookup<'_>)> {
        self.placed_lookups()
            .map(|(path, used, found)| (path, used.name, found))
    }
}

pub(super) fn each(rule: Rule, chosen: Vec<&Entry>, say: fn(&str) -> String) -> Vec<ParseError> {
    chosen
        .into_iter()
        .map(|entry| named(rule, &entry.file, &entry.name, say))
        .collect()
}

/// 宣言 `entry` の先の、最初の要素 `first` が、辿れるか。
pub(super) fn stepped(names: &Names, entry: &Entry, first: &str) -> bool {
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
pub(super) fn reached(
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
