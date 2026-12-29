//! 状態に触れない葉（`generated::Leaves`）。

use std::collections::{BTreeMap, HashSet, VecDeque};

use hozo_analyzer::generated::Output;
use hozo_common::generated::{Diagnostic, SourceFile};
use hozo_config::generated::{
    Abroad, Declared, Imported, Loaded, Opened, Reach, Scoped, Target, VocabularyFile,
};
use hozo_ir::generated::{NamespaceConfigs, OutputView, Program, Project, VocabularyOwner};
use hozo_plugin_host::generated::{Order, Plugin};
use hozo_runtime::Error;
use hozo_transpile::generated::{Request, Written};

use crate::generated::{
    Aimed, Changes, Located, OwnerConfigsCalls, OwnersCalls, Plan, ProjectConfigsCalls,
    ProjectHomesCalls, ReachedCalls, Record,
};
use crate::{diagnostics, emitting, files, generated, homes};

/// 読む側のプロジェクトのディレクトリ（作業ディレクトリ）の綴り。
const OWN: &str = ".";

/// `HOZO_PLUGIN_PATH` の値 `plugin_path` のディレクトリ。空の要素は、数えない。
pub(crate) fn path_dirs(plugin_path: &Option<String>) -> Vec<String> {
    let Some(path) = plugin_path else {
        return Vec::new();
    };
    let dirs = std::env::split_paths(path).filter(|dir| !dir.as_os_str().is_empty());
    dirs.map(|dir| dir.to_string_lossy().into_owned()).collect()
}

impl generated::Leaves for crate::Cli {
    fn lsp(&self, input: &generated::LspInput) -> Result<(), Error> {
        let Some(editor) = &self.serving else {
            return Err(Error::other(std::io::Error::other(
                "言語サーバーとして動くための、通信とツールがない",
            )));
        };
        editor.serve(&input.plugin_path)
    }

    fn queries(
        &self,
        requests: &Vec<hozo_coverage::generated::Request>,
        hosts: &Vec<hozo_plugin_host::generated::Plugin>,
    ) -> Result<Vec<hozo_plugin_host::generated::Query>, Error> {
        let query = |each: &hozo_coverage::generated::Request| {
            let plugin = hosts.iter().find(|host| host.name == each.plugin)?;
            Some(hozo_plugin_host::generated::Query {
                plugin: plugin.clone(),
                request: each.request.clone(),
            })
        };
        Ok(requests.iter().filter_map(query).collect())
    }

    fn in_order(
        &self,
        first: &Vec<Diagnostic>,
        second: &Vec<Diagnostic>,
        third: &Vec<Diagnostic>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(diagnostics::in_order(first, second, third))
    }

    /// 設定のファイルがなければ、探さない。`plugin_path` の空の要素は、数えない（CLI_REQ11）。
    fn search_dirs(
        &self,
        file: &Option<SourceFile>,
        loaded: &Loaded,
        plugin_path: &Option<String>,
    ) -> Result<Vec<String>, Error> {
        if file.is_none() {
            return Ok(Vec::new());
        }
        let mut dirs = loaded.plugin_dirs.clone();
        dirs.extend(path_dirs(plugin_path));
        Ok(dirs)
    }

    fn declared_in(
        &self,
        program: &Program,
        contracts: &Vec<String>,
    ) -> Result<Vec<Declared>, Error> {
        Ok(homes::declared_in(program, contracts))
    }

    fn with_vocabulary(
        &self,
        scoped: &Vec<Scoped>,
        chosen: &Vec<VocabularyFile>,
    ) -> Result<Vec<Scoped>, Error> {
        let mut widened = scoped.clone();
        for unit in &mut widened {
            unit.files
                .extend(chosen.iter().map(|file| file.path.clone()));
        }
        Ok(widened)
    }

    fn outputs_of(
        &self,
        program: &Program,
        namespaces: &NamespaceConfigs,
        scoped: &Vec<Scoped>,
    ) -> Result<Vec<Output>, Error> {
        let mut outputs = Vec::new();
        for unit in scoped {
            let index = unit.target.unit.index;
            for namespace in &program.namespaces {
                let configs = namespaces.0.get(&namespace.name);
                let config = configs.and_then(|each| each.iter().find(|one| one.index == index));
                if let Some(config) = config {
                    outputs.push(Output {
                        viewer: namespace.name.clone(),
                        config: config.clone(),
                        files: unit.files.clone(),
                    });
                }
            }
        }
        Ok(outputs)
    }

    fn aimed(
        &self,
        arguments: &Vec<String>,
        plan: &Plan,
        files: &Vec<Written>,
        targets: &Vec<Target>,
    ) -> Result<Aimed, Error> {
        Ok(emitting::aimed(arguments, plan, files, targets))
    }

    fn output_dirs(&self, views: &Vec<OutputView>) -> Result<Vec<String>, Error> {
        Ok(emitting::output_dirs(views))
    }

    fn changes(
        &self,
        dirs: &Vec<String>,
        files: &Vec<Written>,
        previous: &Vec<Record>,
    ) -> Result<Changes, Error> {
        Ok(emitting::changes(dirs, files, previous))
    }

    fn ordered(&self, requests: &Vec<Request>, hosts: &Vec<Plugin>) -> Result<Vec<Order>, Error> {
        let mut orders = Vec::new();
        for request in requests {
            if let Some(host) = hosts.iter().find(|host| host.name == request.plugin) {
                orders.push(Order {
                    plugin: host.clone(),
                    request: request.request.clone(),
                });
            }
        }
        Ok(orders)
    }

    fn owner_configs(
        &self,
        calls: &dyn OwnerConfigsCalls,
        chosen: &Vec<VocabularyFile>,
        declared: &Vec<Declared>,
        plugin_path: &Option<String>,
    ) -> Result<Vec<VocabularyOwner>, Error> {
        homes::owner_configs(calls, chosen, declared, plugin_path)
    }

    fn project_configs(
        &self,
        calls: &dyn ProjectConfigsCalls,
        program: &Program,
        reach: &Reach,
        declared: &Vec<Declared>,
        plugin_path: &Option<String>,
    ) -> Result<Vec<Project>, Error> {
        homes::project_configs(calls, program, reach, declared, plugin_path)
    }

    fn project_homes(
        &self,
        calls: &dyn ProjectHomesCalls,
        program: &Program,
        reach: &Reach,
        declared: &Vec<Declared>,
        plugin_path: &Option<String>,
    ) -> Result<Vec<Abroad>, Error> {
        homes::project_homes(calls, program, reach, declared, plugin_path)
    }

    fn owners(
        &self,
        calls: &dyn OwnersCalls,
        chosen: &Vec<VocabularyFile>,
        declared: &Vec<Declared>,
        plugin_path: &Option<String>,
    ) -> Result<Vec<Abroad>, Error> {
        homes::owners(calls, chosen, declared, plugin_path)
    }

    /// `patterns` が空なら全部。読めない glob は、どのファイルにも合わない（CLI_REQ11）。
    fn scoped_paths(
        &self,
        files: &Vec<SourceFile>,
        patterns: &Vec<String>,
    ) -> Result<Vec<String>, Error> {
        let paths = files.iter().map(|file| &file.path);
        if patterns.is_empty() {
            return Ok(paths.cloned().collect());
        }
        let globs: Vec<glob::Pattern> = patterns
            .iter()
            .filter_map(|pattern| files::folded(pattern))
            .filter_map(|pattern| glob::Pattern::new(&pattern).ok())
            .collect();
        let hit = |path: &&String| {
            let mut all = globs.iter();
            all.any(|glob| glob.matches_with(path, files::OPTIONS))
        };
        Ok(paths.filter(hit).cloned().collect())
    }

    /// パスごとに一つ、パスの辞書順（CLI_REQ11）。
    fn merged(
        &self,
        listed: &Vec<SourceFile>,
        imported: &Vec<Imported>,
    ) -> Result<Vec<SourceFile>, Error> {
        let mut by_path: BTreeMap<&str, &SourceFile> = BTreeMap::new();
        let found = imported.iter().flat_map(|found| &found.files);
        for file in listed.iter().chain(found) {
            by_path.entry(&file.path).or_insert(file);
        }
        Ok(by_path.into_values().cloned().collect())
    }

    /// 近い順にたどり、同じディレクトリは一度だけ読む（CLI_REQ14）。
    fn reached(&self, calls: &dyn ReachedCalls, loaded: &Loaded) -> Result<Reach, Error> {
        let own = OWN.to_string();
        let mut seen: HashSet<String> = HashSet::new();
        let mut waiting: VecDeque<Located> = VecDeque::new();
        let mut direct = Vec::new();
        for written in &loaded.projects {
            let at = calls.project_at(&own, written)?;
            if !direct.contains(&at.dir) {
                direct.push(at.dir.clone());
            }
            if seen.insert(at.dir.clone()) {
                waiting.push_back(at);
            }
        }
        let mut projects = Vec::new();
        while let Some(at) = waiting.pop_front() {
            let Some(file) = &at.file else {
                projects.push(Opened {
                    dir: at.dir,
                    loaded: None,
                    reads: vec![],
                    files: vec![],
                    diagnostics: vec![],
                });
                continue;
            };
            let opening = calls.opened(&at.dir, file)?;
            let mut reads = Vec::new();
            for written in &opening.loaded.projects {
                let next = calls.project_at(&at.dir, written)?;
                reads.push(next.dir.clone());
                if seen.insert(next.dir.clone()) {
                    waiting.push_back(next);
                }
            }
            projects.push(Opened {
                dir: at.dir,
                loaded: Some(opening.loaded),
                reads,
                files: opening.files,
                diagnostics: opening.diagnostics,
            });
        }
        Ok(Reach {
            own,
            direct,
            projects,
        })
    }
}
