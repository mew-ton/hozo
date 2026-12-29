//! 語彙の持ち主と、別のプロジェクトの設定から作るもの: 型の置き場（CLI_REQ15）と、プラグインに渡す単位の設定（CLI_REQ18）。

use hozo_common::generated::{Severity, SourceFile};
use hozo_config::generated::{
    Abroad, Declared, Loaded, Reach, Scoped, Units, Used, VocabularyFile,
};
use hozo_ir::generated::{
    Decl, NamespaceConfig, NamespaceConfigs, Program, Project, Span, Use, VocabularyOwner,
};
use hozo_runtime::Error;

use crate::files;
use crate::generated::{OwnerConfigsCalls, OwnersCalls, ProjectConfigsCalls, ProjectHomesCalls};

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

/// 別のプロジェクトから読んだ宣言なら、`Program.projects` の添字。
fn project_of(decl: &Decl) -> Option<i64> {
    match decl {
        Decl::Model(d) => d.project,
        Decl::Scalar(d) => d.project,
        Decl::Union(d) => d.project,
        Decl::State(d) => d.project,
        Decl::Exception(d) => d.project,
        Decl::Effect(d) => d.project,
        Decl::Read(d) => d.project,
        Decl::Classify(d) => d.project,
        Decl::Op(d) => d.project,
        Decl::Decorator(d) => d.project,
        Decl::Ambient(d) => d.project,
    }
}

pub(crate) fn declared_in(program: &Program, contracts: &[String]) -> Vec<Declared> {
    let within = |name: &str, contract: &String| {
        let rest = name.strip_prefix(contract.as_str());
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    let mut found = Vec::new();
    for space in &program.namespaces {
        if contracts
            .iter()
            .any(|contract| within(&space.name, contract))
        {
            continue;
        }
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

/// 語彙の持ち主一つ: 設定と、単位ごとの対象のファイル。
struct Owner {
    dir: String,
    loaded: Loaded,
    manifests: Vec<SourceFile>,
    scoped: Vec<Scoped>,
}

/// 単位を確かめるための呼び出し: 葉ごとに別の型で渡る呼び出しの口を、一つにする。
pub(crate) trait UnitCalls {
    fn manifest_files(&self, dirs: &[String]) -> Result<Vec<SourceFile>, Error>;
    fn units(&self, loaded: &Loaded, manifests: &[SourceFile]) -> Result<Units, Error>;
}

/// `loaded` の `plugin_dirs` を、作業ディレクトリからの綴りにして、その設定の単位を確かめる: マニフェストのパスと、同じ起点で
/// 比べられる。
fn units_at(
    calls: &dyn UnitCalls,
    dir: &str,
    loaded: &mut Loaded,
    plugin_path: &Option<String>,
) -> Result<(Vec<SourceFile>, Units), Error> {
    let own = loaded.plugin_dirs.iter().map(|written| {
        if hozo_config::is_absolute(written) {
            written.clone()
        } else {
            format!("{dir}/{written}")
        }
    });
    loaded.plugin_dirs = own.collect();
    let mut dirs = loaded.plugin_dirs.clone();
    dirs.extend(crate::leaves::path_dirs(plugin_path));
    let manifests = calls.manifest_files(&dirs)?;
    let units = calls.units(loaded, &manifests)?;
    Ok((manifests, units))
}

fn owners_of(
    calls: &dyn UnitCalls,
    config_at: &dyn Fn(&String) -> Result<Option<SourceFile>, Error>,
    load: &dyn Fn(&Option<SourceFile>) -> Result<Loaded, Error>,
    chosen: &[VocabularyFile],
    plugin_path: &Option<String>,
) -> Result<Vec<Owner>, Error> {
    let mut manifests: Vec<&str> = Vec::new();
    for file in chosen {
        if !manifests.contains(&file.manifest.as_str()) {
            manifests.push(&file.manifest);
        }
    }
    let mut found = Vec::new();
    for manifest in manifests {
        let dir = plugin_dir(manifest);
        let Some(file) = config_at(&dir.to_string())? else {
            continue;
        };
        let mut loaded = load(&Some(file))?;
        let (installed, units) = units_at(calls, dir, &mut loaded, plugin_path)?;
        let broken = |each: &hozo_common::generated::Diagnostic| each.severity == Severity::Error;
        if loaded.diagnostics.iter().any(broken) || units.diagnostics.iter().any(broken) {
            continue;
        }
        let supplied = chosen.iter().filter(|file| file.manifest == manifest);
        let files: Vec<String> = supplied.map(|file| file.path.clone()).collect();
        let targets = units.targets.into_iter();
        let scoped = targets.map(|target| Scoped {
            target,
            files: files.clone(),
        });
        found.push(Owner {
            dir: dir.to_string(),
            loaded,
            manifests: installed,
            scoped: scoped.collect(),
        });
    }
    Ok(found)
}

impl UnitCalls for &dyn OwnersCalls {
    fn manifest_files(&self, dirs: &[String]) -> Result<Vec<SourceFile>, Error> {
        OwnersCalls::manifest_files(*self, &dirs.to_vec())
    }
    fn units(&self, loaded: &Loaded, manifests: &[SourceFile]) -> Result<Units, Error> {
        OwnersCalls::units(*self, loaded, &manifests.to_vec())
    }
}

impl UnitCalls for &dyn OwnerConfigsCalls {
    fn manifest_files(&self, dirs: &[String]) -> Result<Vec<SourceFile>, Error> {
        OwnerConfigsCalls::manifest_files(*self, &dirs.to_vec())
    }
    fn units(&self, loaded: &Loaded, manifests: &[SourceFile]) -> Result<Units, Error> {
        OwnerConfigsCalls::units(*self, loaded, &manifests.to_vec())
    }
}

impl UnitCalls for &dyn ProjectConfigsCalls {
    fn manifest_files(&self, dirs: &[String]) -> Result<Vec<SourceFile>, Error> {
        ProjectConfigsCalls::manifest_files(*self, &dirs.to_vec())
    }
    fn units(&self, loaded: &Loaded, manifests: &[SourceFile]) -> Result<Units, Error> {
        ProjectConfigsCalls::units(*self, loaded, &manifests.to_vec())
    }
}

pub(crate) fn owners(
    calls: &dyn OwnersCalls,
    chosen: &[VocabularyFile],
    declared: &Vec<Declared>,
    plugin_path: &Option<String>,
) -> Result<Vec<Abroad>, Error> {
    let config_at = |dir: &String| calls.config_at(dir);
    let load = |file: &Option<SourceFile>| calls.load(file);
    let mut found = Vec::new();
    for owner in owners_of(&calls, &config_at, &load, chosen, plugin_path)? {
        let homes = calls.homes(&owner.scoped, declared)?;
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

/// `out` と `dir` を、`from` とつないで畳む。畳んで何も残らなければ `.`、`from` が絶対パスなら、絶対パスのまま（CLI_REQ18）。
fn rebased(configs: NamespaceConfigs, from: &str) -> NamespaceConfigs {
    let joined = |path: &str| {
        let (root, rest) = match from.strip_prefix('/') {
            Some(rest) => ("/", rest),
            None => ("", from),
        };
        let folded = files::folded(&format!("{rest}/{path}"));
        match folded {
            Some(folded) => format!("{root}{folded}"),
            None if root.is_empty() => ".".to_string(),
            None => root.to_string(),
        }
    };
    let each = configs.0.into_iter().map(|(namespace, list)| {
        let moved = list.into_iter().map(|config| NamespaceConfig {
            out: joined(&config.out),
            dir: joined(&config.dir),
            ..config
        });
        (namespace, moved.collect())
    });
    NamespaceConfigs(each.collect())
}

pub(crate) fn owner_configs(
    calls: &dyn OwnerConfigsCalls,
    chosen: &[VocabularyFile],
    declared: &Vec<Declared>,
    plugin_path: &Option<String>,
) -> Result<Vec<VocabularyOwner>, Error> {
    let config_at = |dir: &String| calls.config_at(dir);
    let load = |file: &Option<SourceFile>| calls.load(file);
    let mut found = Vec::new();
    for owner in owners_of(&calls, &config_at, &load, chosen, plugin_path)? {
        let outputs = calls.outputs(&owner.loaded, &owner.manifests, &owner.scoped, declared)?;
        if outputs.namespaces.0.is_empty() {
            continue;
        }
        let name = owner.dir.rsplit('/').next().unwrap_or_default();
        found.push(VocabularyOwner {
            plugin: name.to_string(),
            namespaces: rebased(outputs.namespaces, &owner.dir),
            dir: owner.dir,
        });
    }
    found.sort_by(|a, b| a.plugin.cmp(&b.plugin));
    Ok(found)
}

/// `files` のうち、`dir` からのパスが、`scope` の glob のどれかに合うもの。`scope` が空なら、すべて（CLI_REQ18）。
fn in_scope(files: &[String], dir: &str, scope: &[String]) -> Vec<String> {
    if scope.is_empty() {
        return files.to_vec();
    }
    let globs: Vec<glob::Pattern> = scope
        .iter()
        .filter_map(|pattern| files::folded(pattern))
        .filter_map(|pattern| glob::Pattern::new(&pattern).ok())
        .collect();
    let prefix = format!("{dir}/");
    let hit = |path: &&String| {
        let inner = path.strip_prefix(&prefix);
        inner.is_some_and(|inner| {
            globs
                .iter()
                .any(|glob| glob.matches_with(inner, files::OPTIONS))
        })
    };
    files.iter().filter(hit).cloned().collect()
}

/// 読んだ設定と、マニフェストと、単位ごとの対象のファイル。
type Configured = (Loaded, Vec<SourceFile>, Vec<Scoped>);

/// 別のプロジェクト `index` の `Configured`。設定がなければ、ない。
fn project_units(
    calls: &dyn UnitCalls,
    program: &Program,
    reach: &Reach,
    index: usize,
    plugin_path: &Option<String>,
) -> Result<Option<Configured>, Error> {
    let project = &program.projects[index];
    let opened = reach.projects.iter().find(|each| each.dir == project.dir);
    let Some(loaded) = opened.and_then(|each| each.loaded.as_ref()) else {
        return Ok(None);
    };
    let mut loaded = loaded.clone();
    let (manifests, units) = units_at(calls, &project.dir, &mut loaded, plugin_path)?;
    let mut files: Vec<String> = Vec::new();
    let decls = program.namespaces.iter().flat_map(|space| &space.decls);
    for decl in decls.filter(|decl| project_of(decl) == Some(index as i64)) {
        let file = &parts(decl).0.file;
        if !files.contains(file) {
            files.push(file.clone());
        }
    }
    let scoped = units.targets.into_iter().map(|target| Scoped {
        files: in_scope(&files, &project.dir, &target.unit.scope),
        target,
    });
    Ok(Some((loaded, manifests, scoped.collect())))
}

pub(crate) fn project_configs(
    calls: &dyn ProjectConfigsCalls,
    program: &Program,
    reach: &Reach,
    declared: &Vec<Declared>,
    plugin_path: &Option<String>,
) -> Result<Vec<Project>, Error> {
    let mut found = Vec::new();
    for (index, project) in program.projects.iter().enumerate() {
        let mut namespaces = NamespaceConfigs(Default::default());
        if let Some((loaded, manifests, scoped)) =
            project_units(&calls, program, reach, index, plugin_path)?
        {
            let outputs = calls.outputs(&loaded, &manifests, &scoped, declared)?;
            namespaces = rebased(outputs.namespaces, &project.dir);
        }
        found.push(Project {
            dir: project.dir.clone(),
            direct: project.direct,
            namespaces,
        });
    }
    Ok(found)
}

pub(crate) fn project_homes(
    calls: &dyn ProjectHomesCalls,
    program: &Program,
    reach: &Reach,
    declared: &Vec<Declared>,
    plugin_path: &Option<String>,
) -> Result<Vec<Abroad>, Error> {
    let mut found = Vec::new();
    for (index, project) in program.projects.iter().enumerate() {
        let homes = match project_units(&calls, program, reach, index, plugin_path)? {
            Some((_, _, scoped)) => calls.homes(&scoped, declared)?,
            None => Vec::new(),
        };
        found.push(Abroad {
            project: Some(index as i64),
            dir: Some(project.dir.clone()),
            homes,
        });
    }
    Ok(found)
}

impl UnitCalls for &dyn ProjectHomesCalls {
    fn manifest_files(&self, dirs: &[String]) -> Result<Vec<SourceFile>, Error> {
        ProjectHomesCalls::manifest_files(*self, &dirs.to_vec())
    }
    fn units(&self, loaded: &Loaded, manifests: &[SourceFile]) -> Result<Units, Error> {
        ProjectHomesCalls::units(*self, loaded, &manifests.to_vec())
    }
}
