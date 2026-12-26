//! コマンドライン `hozoc`。

use std::io::Write;
use std::path::Path;
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, SourceFile};

mod diagnostics;
mod emitting;
mod files;
mod homes;
mod leaves;
mod sandbox;
#[rustfmt::skip]
pub mod generated;
mod text;

pub use sandbox::{cache_dir, Sandbox};

/// 葉と、分類の述語の実装。
pub struct Cli;

/// 差し替えられるツール: 解析、リンター、プラグインの実行。
pub struct Tools {
    pub analyzer: Rc<dyn generated::HozoAnalyzerOps>,
    pub linter: Rc<dyn generated::HozoLintOps>,
    pub host: Rc<dyn generated::HozoPluginHostOps>,
}

/// コマンドを一つ実行して終了コードを返す（`args` はプログラム名を含まず、環境変数は `env` からだけ読む）。
pub fn run(
    cwd: &Path,
    tools: Tools,
    args: &[String],
    env: &dyn Fn(&str) -> Option<String>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let ops = generated::Impl::new(
        Rc::new(Cli),
        Rc::new(files::Files::new(cwd)),
        Rc::new(Cli),
        Rc::new(Cli),
        tools.analyzer,
        Rc::new(hozo_config::ops()),
        tools.linter,
        tools.host,
        Rc::new(hozo_transpile::ops()),
    );
    generated::rust_cli::main(&ops, &text::Text, args, env, stdout, stderr)
}

impl generated::HozoAnalyzerOps for hozo_analyzer::generated::Impl {
    fn analyze(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
        projects: &Vec<hozo_analyzer::generated::ProjectFiles>,
    ) -> Result<hozo_analyzer::generated::Analysis, hozo_runtime::Error> {
        hozo_analyzer::generated::Impl::analyze(self, files, vocabulary, projects)
    }

    fn view(
        &self,
        program: &hozo_ir::generated::Program,
        namespaces: &hozo_ir::generated::NamespaceConfigs,
        output: &hozo_analyzer::generated::Output,
    ) -> Result<hozo_ir::generated::OutputView, hozo_runtime::Error> {
        hozo_analyzer::generated::Impl::view(self, program, namespaces, output)
    }
}

impl generated::HozoPluginHostOps for hozo_plugin_host::generated::Impl {
    fn ask(
        &self,
        plugins: &Vec<hozo_plugin_host::generated::Plugin>,
        spec: &hozo_ir::generated::Spec,
        orders: &Vec<hozo_plugin_host::generated::Order>,
        files: &Vec<String>,
    ) -> Result<hozo_plugin_host::generated::Outcome, hozo_runtime::Error> {
        hozo_plugin_host::generated::Impl::ask(self, plugins, spec, orders, files)
    }
}

impl generated::HozoTranspileOps for hozo_transpile::generated::Impl {
    fn requests(
        &self,
        spec: &hozo_ir::generated::Spec,
        views: &Vec<hozo_ir::generated::OutputView>,
        carriers: &Vec<hozo_transpile::generated::Carrier>,
    ) -> Result<Vec<hozo_transpile::generated::Request>, hozo_runtime::Error> {
        hozo_transpile::generated::Impl::requests(self, spec, views, carriers)
    }

    fn collected(
        &self,
        views: &Vec<hozo_ir::generated::OutputView>,
        answers: &Vec<hozo_transpile::generated::Answer>,
    ) -> Result<hozo_transpile::generated::Collected, hozo_runtime::Error> {
        hozo_transpile::generated::Impl::collected(self, views, answers)
    }
}

impl generated::HozoLintOps for hozo_lint::generated::Impl {
    fn lint(
        &self,
        program: &hozo_ir::generated::Program,
        limits: &hozo_lint::generated::Limits,
        settings: &Vec<hozo_lint::generated::Setting>,
        emitting: &hozo_lint::generated::Emitting,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_lint::generated::Impl::lint(self, program, limits, settings, emitting)
    }
}

impl generated::HozoConfigOps for hozo_config::generated::Impl {
    fn load(
        &self,
        file: &Option<SourceFile>,
    ) -> Result<hozo_config::generated::Loaded, hozo_runtime::Error> {
        hozo_config::generated::Impl::load(self, file)
    }

    fn barren(
        &self,
        loaded: &hozo_config::generated::Loaded,
        imported: &Vec<hozo_config::generated::Imported>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_config::generated::Impl::barren(self, loaded, imported)
    }

    fn missing(
        &self,
        chosen: &Vec<hozo_config::generated::VocabularyFile>,
        files: &Vec<SourceFile>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_config::generated::Impl::missing(self, chosen, files)
    }

    fn vocabulary(
        &self,
        loaded: &hozo_config::generated::Loaded,
        manifests: &Vec<SourceFile>,
    ) -> Result<hozo_config::generated::Selected, hozo_runtime::Error> {
        hozo_config::generated::Impl::vocabulary(self, loaded, manifests)
    }

    fn units(
        &self,
        loaded: &hozo_config::generated::Loaded,
        manifests: &Vec<SourceFile>,
    ) -> Result<hozo_config::generated::Units, hozo_runtime::Error> {
        hozo_config::generated::Impl::units(self, loaded, manifests)
    }

    fn aimed(
        &self,
        loaded: &hozo_config::generated::Loaded,
        scoped: &Vec<hozo_config::generated::Scoped>,
        namespaces: &Vec<String>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_config::generated::Impl::aimed(self, loaded, scoped, namespaces)
    }

    fn homes(
        &self,
        scoped: &Vec<hozo_config::generated::Scoped>,
        declared: &Vec<hozo_config::generated::Declared>,
    ) -> Result<Vec<hozo_config::generated::Home>, hozo_runtime::Error> {
        hozo_config::generated::Impl::homes(self, scoped, declared)
    }

    fn housed(
        &self,
        loaded: &hozo_config::generated::Loaded,
        scoped: &Vec<hozo_config::generated::Scoped>,
        declared: &Vec<hozo_config::generated::Declared>,
        abroad: &Vec<hozo_config::generated::Abroad>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_config::generated::Impl::housed(self, loaded, scoped, declared, abroad)
    }

    fn protocols(
        &self,
        loaded: &hozo_config::generated::Loaded,
        manifests: &Vec<SourceFile>,
        version: &String,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_config::generated::Impl::protocols(self, loaded, manifests, version)
    }

    fn others(
        &self,
        loaded: &hozo_config::generated::Loaded,
        reach: &hozo_config::generated::Reach,
    ) -> Result<hozo_config::generated::Others, hozo_runtime::Error> {
        hozo_config::generated::Impl::others(self, loaded, reach)
    }

    fn misread(
        &self,
        loaded: &hozo_config::generated::Loaded,
        reach: &hozo_config::generated::Reach,
        faults: &Vec<String>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_config::generated::Impl::misread(self, loaded, reach, faults)
    }

    fn contracts(
        &self,
        loaded: &hozo_config::generated::Loaded,
        manifests: &Vec<SourceFile>,
    ) -> Result<Vec<String>, hozo_runtime::Error> {
        hozo_config::generated::Impl::contracts(self, loaded, manifests)
    }

    fn outputs(
        &self,
        loaded: &hozo_config::generated::Loaded,
        manifests: &Vec<SourceFile>,
        scoped: &Vec<hozo_config::generated::Scoped>,
        declared: &Vec<hozo_config::generated::Declared>,
    ) -> Result<hozo_config::generated::Outputs, hozo_runtime::Error> {
        hozo_config::generated::Impl::outputs(self, loaded, manifests, scoped, declared)
    }
}
