//! 出力（単位と名前空間の組）ごとの設定と、起動できるプラグイン（CONFIG_REQ35）。

use std::collections::BTreeMap;

use hozo_ir::generated::{NamespaceConfig, NamespaceConfigs, Options, Seams, TranspilerOptions};

use crate::generated::{Declared, Launchable, Loaded, Manifest, Resolved, Scoped, Unit};

fn dir(unit: &Unit, namespace: &str) -> String {
    let out = crate::folded(&unit.out);
    let rest = namespace.strip_prefix(&unit.namespace);
    match rest.and_then(|rest| rest.strip_prefix('.')) {
        None => out,
        Some(rest) => format!("{out}/{}", rest.replace('.', "/")),
    }
}

fn merged(shared: Option<&Options>, own: Option<&Options>) -> Option<Options> {
    if shared.is_none() && own.is_none() {
        return None;
    }
    let both = shared.into_iter().chain(own);
    let pairs = both.flat_map(|options| options.0.clone());
    Some(Options(pairs.collect()))
}

fn options(loaded: &Loaded, unit: &Unit) -> TranspilerOptions {
    let each = unit.transpilers.iter();
    let named = each.filter_map(|name| {
        let found = merged(loaded.options.0.get(name), unit.options.0.get(name))?;
        Some((name.clone(), found))
    });
    TranspilerOptions(named.collect())
}

/// 単位の設定のうち、名前空間に依らない部分。`dir` は、空。
fn shared(loaded: &Loaded, found: &Resolved, base: &str) -> Option<NamespaceConfig> {
    let certain = found.certain.iter();
    let language = certain.clone().find(|each| each.name == base)?;
    let seams = certain.clone().flat_map(|each| {
        let fqns = each.seams.iter();
        fqns.map(|fqn| (fqn.clone(), each.name.clone()))
    });
    let language_options = certain.filter_map(|each| {
        let written = each.language_options.clone()?;
        Some((each.name.clone(), written))
    });
    Some(NamespaceConfig {
        index: found.unit.index,
        language: language.language.clone(),
        base: base.to_string(),
        out: found.unit.out.clone(),
        dir: String::new(),
        transpilers: found.unit.transpilers.clone(),
        options: options(loaded, &found.unit),
        seams: Seams(seams.collect()),
        language_options: TranspilerOptions(language_options.collect()),
    })
}

pub(crate) fn settled(
    loaded: &Loaded,
    each: &[Resolved],
    scoped: &[Scoped],
    declared: &[Declared],
) -> NamespaceConfigs {
    let mut found: BTreeMap<String, Vec<NamespaceConfig>> = BTreeMap::new();
    for unit in scoped {
        let index = unit.target.unit.index;
        let resolved = each.iter().find(|each| each.unit.index == index);
        let (Some(base), Some(resolved)) = (&unit.target.base, resolved) else {
            continue;
        };
        let Some(config) = shared(loaded, resolved, base) else {
            continue;
        };
        for namespace in crate::homes::outputs(scoped, unit, declared) {
            let config = NamespaceConfig {
                dir: dir(&resolved.unit, namespace),
                ..config.clone()
            };
            found.entry(namespace.to_string()).or_default().push(config);
        }
    }
    NamespaceConfigs(found)
}

pub(crate) fn launchable(plugins: &[Manifest]) -> Vec<Launchable> {
    let each = plugins.iter();
    each.filter_map(|plugin| {
        let wasm = plugin.wasm.as_ref()?;
        let provided = plugin.transpilers.iter();
        Some(Launchable {
            name: plugin.plugin.clone(),
            manifest: crate::manifest_path(plugin),
            wasm: format!("{}/{}", plugin.dir, crate::folded(wasm)),
            namespaces: plugin.reads.clone(),
            transpilers: provided.map(|each| each.name.clone()).collect(),
            coverage: plugin.coverage,
        })
    })
    .collect()
}
