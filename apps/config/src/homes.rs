//! 型の置き場: 使える単位が出力する名前空間と、出力が使う宣言のうち、置き場のないもの（CFG_REQ15）。

use crate::generated::{Abroad, Declared, Home, Homeless, Resolved, Scoped};

pub(crate) fn sole_base(found: &Resolved) -> Option<String> {
    match found.bases.as_slice() {
        [only] if !crate::units::unsettled(found) => Some(only.clone()),
        _ => None,
    }
}

/// `namespace` か、その祖先のうち、`scoped` のどれかの単位の `namespace` と同じ、最も深いもの。
fn covering<'s>(scoped: &[Scoped], namespace: &'s str) -> Option<&'s str> {
    let mut name = namespace;
    while !name.is_empty() {
        if scoped.iter().any(|each| each.target.unit.namespace == name) {
            return Some(name);
        }
        name = name.rsplit_once('.').map_or("", |(parent, _)| parent);
    }
    None
}

/// 単位 `unit` が出力する名前空間。`declared` に最初に出た順で、一度ずつ。
pub(crate) fn outputs<'d>(
    scoped: &[Scoped],
    unit: &Scoped,
    declared: &'d [Declared],
) -> Vec<&'d str> {
    let mut names: Vec<&str> = Vec::new();
    for each in declared {
        let covered = covering(scoped, &each.namespace) == Some(&unit.target.unit.namespace);
        if covered && unit.files.contains(&each.file) && !names.contains(&each.namespace.as_str()) {
            names.push(&each.namespace);
        }
    }
    names
}

pub(crate) fn homes(scoped: &[Scoped], declared: &[Declared]) -> Vec<Home> {
    let mut found: Vec<Home> = Vec::new();
    for unit in scoped {
        let Some(base) = &unit.target.base else {
            continue;
        };
        for namespace in outputs(scoped, unit, declared) {
            let home = Home {
                namespace: namespace.to_string(),
                base: base.clone(),
            };
            if !found.contains(&home) {
                found.push(home);
            }
        }
    }
    found
}

pub(crate) fn homeless(
    scoped: &[Scoped],
    declared: &[Declared],
    own: &[Home],
    abroad: &[Abroad],
) -> Vec<Homeless> {
    let has = |homes: &[Home], namespace: &str, base: &str| {
        let mut all = homes.iter();
        all.any(|home| home.namespace == namespace && home.base == base)
    };
    let mut lost = Vec::new();
    for unit in scoped {
        let Some(base) = &unit.target.base else {
            continue;
        };
        let mut reported: Vec<(Option<i64>, &str)> = Vec::new();
        for namespace in outputs(scoped, unit, declared) {
            let counted = declared.iter().filter(|each| {
                each.namespace == namespace && (!each.op || unit.files.contains(&each.file))
            });
            for used in counted.flat_map(|each| &each.uses) {
                let places = || abroad.iter().filter(|each| each.project == used.project);
                let found = used.project.is_none() && has(own, &used.namespace, base)
                    || places().any(|each| has(&each.homes, &used.namespace, base));
                let unknown = used.project.is_some() && places().next().is_none();
                let key = (used.project, used.namespace.as_str());
                if found || unknown || reported.contains(&key) {
                    continue;
                }
                reported.push(key);
                lost.push(Homeless {
                    unit: unit.target.unit.clone(),
                    base: base.clone(),
                    used: used.clone(),
                    dir: used
                        .project
                        .and_then(|_| places().find_map(|each| each.dir.clone())),
                });
            }
        }
    }
    lost
}

pub(crate) fn homeless_message(found: &Homeless) -> String {
    let Homeless {
        unit,
        base,
        used,
        dir,
    } = found;
    let space = match used.namespace.as_str() {
        "" => "グローバルの名前空間",
        name => name,
    };
    let (index, namespace, decl, name) = (unit.index, &unit.namespace, &used.decl, &used.namespace);
    match dir {
        Some(dir) => format!(
            "{index} 番目の [[emit]]（namespace = {namespace:?}）は、projects で読んだ {dir} の {decl} を使うが、{dir} に、\
             {space} を出力する {base} の単位がない。{dir} の hozo.toml に、[[emit]] namespace = {name:?}、\
             transpilers = [{base:?}] の単位を足す"
        ),
        None => format!(
            "{index} 番目の [[emit]]（namespace = {namespace:?}）は {decl} を使うが、{space} を出力する {base} の単位がない。\
             [[emit]] namespace = {name:?}、transpilers = [{base:?}] の単位を足す"
        ),
    }
}
