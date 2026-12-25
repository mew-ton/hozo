//! 型の置き場を確かめるために、設定のツールへ渡すもの: IR の宣言と、語彙の持ち主の置き場（CLI_REQ15）。

use std::path::Path;

use hozo_common::generated::Severity;
use hozo_config::generated::{Abroad, Declared, Scoped, Used, VocabularyFile};
use hozo_ir::generated::{Decl, Program, Span, Use};
use hozo_runtime::Error;

use crate::generated::OwnersCalls;

/// 宣言の、位置と、使う宣言と、op か。
fn parts(decl: &Decl) -> (&Span, &[Use], bool) {
    match decl {
        Decl::Model(d) => (&d.span, &d.uses, false),
        Decl::Scalar(d) => (&d.span, &d.uses, false),
        Decl::Union(d) => (&d.span, &d.uses, false),
        Decl::State(d) => (&d.span, &d.uses, false),
        Decl::Exception(d) => (&d.span, &d.uses, false),
        Decl::Effect(d) => (&d.span, &d.uses, false),
        Decl::Read(d) => (&d.span, &d.uses, false),
        Decl::Classify(d) => (&d.span, &d.uses, false),
        Decl::Op(d) => (&d.span, &d.uses, true),
        Decl::Decorator(d) => (&d.span, &[], false),
        Decl::Ambient(d) => (&d.span, &[], false),
    }
}

pub(crate) fn declared_in(program: &Program) -> Vec<Declared> {
    let mut found = Vec::new();
    for space in &program.namespaces {
        for decl in &space.decls {
            let (span, uses, op) = parts(decl);
            let uses = uses.iter().map(|used| Used {
                decl: used.decl.clone(),
                namespace: used.namespace.clone(),
                project: used.project,
            });
            found.push(Declared {
                namespace: space.name.clone(),
                file: span.file.clone(),
                op,
                uses: uses.collect(),
            });
        }
    }
    found
}

/// マニフェストのパスの、ディレクトリ。
fn plugin_dir(manifest: &str) -> &str {
    manifest.rsplit_once('/').map_or(".", |(dir, _)| dir)
}

pub(crate) fn owners(
    calls: &dyn OwnersCalls,
    chosen: &[VocabularyFile],
    declared: &Vec<Declared>,
    plugin_path: &Option<String>,
) -> Result<Vec<Abroad>, Error> {
    let mut manifests: Vec<&str> = Vec::new();
    for file in chosen {
        if !manifests.contains(&file.manifest.as_str()) {
            manifests.push(&file.manifest);
        }
    }
    let mut found = Vec::new();
    for manifest in manifests {
        let dir = plugin_dir(manifest);
        let Some(file) = calls.config_at(&dir.to_string())? else {
            continue;
        };
        let mut loaded = calls.load(&Some(file))?;
        // 持ち主の `plugin_dirs` を、作業ディレクトリからの綴りにする: マニフェストのパスと、同じ起点で比べられる。
        let own = loaded.plugin_dirs.iter().map(|written| {
            let joined = Path::new(dir).join(written);
            joined.to_string_lossy().into_owned()
        });
        loaded.plugin_dirs = own.collect();
        let mut dirs = loaded.plugin_dirs.clone();
        dirs.extend(crate::leaves::path_dirs(plugin_path));
        let units = calls.units(&loaded, &calls.manifest_files(&dirs)?)?;
        let broken = |each: &hozo_common::generated::Diagnostic| each.severity == Severity::Error;
        if loaded.diagnostics.iter().any(broken) || units.diagnostics.iter().any(broken) {
            continue;
        }
        let supplied = chosen.iter().filter(|file| file.manifest == manifest);
        let files: Vec<String> = supplied.map(|file| file.path.clone()).collect();
        let targets = units.targets.into_iter();
        let scoped: Vec<Scoped> = targets
            .map(|target| Scoped {
                target,
                files: files.clone(),
            })
            .collect();
        let homes = calls.homes(&scoped, declared)?;
        if !homes.is_empty() {
            found.push(Abroad {
                project: None,
                dir: None,
                homes,
            });
        }
    }
    Ok(found)
}
