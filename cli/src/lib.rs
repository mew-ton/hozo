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
mod serving;
#[rustfmt::skip]
pub mod generated;
mod text;

pub use sandbox::{cache_dir, Sandbox};
pub use serving::{Background, Channel, Workers};

/// 葉と、分類の述語の実装。葉 `lsp` は、[`Cli::serving`] で作ったときだけ動く。
#[derive(Default)]
pub struct Cli {
    serving: Option<serving::Editor>,
}

impl Cli {
    /// 葉 `lsp` も動く実装: `cwd` で、`tools` を使って、言語サーバーとして動く。
    pub fn serving(cwd: &Path, tools: Tools) -> Cli {
        Cli {
            serving: Some(serving::Editor {
                cwd: cwd.to_path_buf(),
                workers: tools.workers,
                background: tools.background,
                channel: std::cell::RefCell::new(tools.channel),
            }),
        }
    }
}

/// 差し替えられるツール: 解析、リンター、プラグインの実行、言語サーバーのクライアントとの通信。
pub struct Tools {
    pub workers: Workers,
    /// `hozoc lsp` が、プラグインに裏で頼むときの [`Workers`]。
    pub background: Background,
    pub channel: Channel,
}

impl Tools {
    /// `hozoc lsp` を走らせない呼び出しのツール。
    pub fn offline(workers: Workers) -> Tools {
        Tools {
            workers,
            background: std::sync::Arc::new(|| unreachable!("lsp を走らせない")),
            channel: Channel::closed(),
        }
    }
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
    let analyzer = tools.workers.analyzer.clone();
    let linter = tools.workers.linter.clone();
    let host = tools.workers.host.clone();
    let cli = Rc::new(Cli::serving(cwd, tools));
    let ops = generated::Impl::new(
        cli.clone(),
        Rc::new(files::Files::new(cwd)),
        cli.clone(),
        cli.clone(),
        cli,
        analyzer,
        Rc::new(hozo_config::ops()),
        Rc::new(hozo_coverage::ops()),
        linter,
        host,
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

    fn outline(
        &self,
        file: &SourceFile,
    ) -> Result<Vec<hozo_analyzer::generated::Symbol>, hozo_runtime::Error> {
        hozo_analyzer::generated::Impl::outline(self, file)
    }

    fn references(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
    ) -> Result<Vec<hozo_analyzer::generated::Reference>, hozo_runtime::Error> {
        hozo_analyzer::generated::Impl::references(self, files, vocabulary)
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

    fn covered(
        &self,
        queries: &Vec<hozo_plugin_host::generated::Query>,
    ) -> Result<hozo_plugin_host::generated::Covered, hozo_runtime::Error> {
        hozo_plugin_host::generated::Impl::covered(self, queries)
    }
}

impl generated::HozoCoverageOps for hozo_coverage::generated::Impl {
    fn wanted(
        &self,
        views: &Vec<hozo_ir::generated::OutputView>,
        files: &Vec<hozo_coverage::generated::Emitted>,
    ) -> Result<Vec<hozo_coverage::generated::Wanted>, hozo_runtime::Error> {
        hozo_coverage::generated::Impl::wanted(self, views, files)
    }

    fn watched(
        &self,
        wanted: &Vec<hozo_coverage::generated::Wanted>,
    ) -> Result<Vec<String>, hozo_runtime::Error> {
        hozo_coverage::generated::Impl::watched(self, wanted)
    }

    fn stale(
        &self,
        wanted: &Vec<hozo_coverage::generated::Wanted>,
        files: &Vec<hozo_coverage::generated::Emitted>,
        placed: &Vec<hozo_coverage::generated::Placed>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_coverage::generated::Impl::stale(self, wanted, files, placed)
    }

    fn requests(
        &self,
        protocol: &String,
        wanted: &Vec<hozo_coverage::generated::Wanted>,
        readers: &Vec<hozo_coverage::generated::Reader>,
        source: &hozo_coverage::generated::Source,
    ) -> Result<hozo_coverage::generated::Asked, hozo_runtime::Error> {
        hozo_coverage::generated::Impl::requests(self, protocol, wanted, readers, source)
    }

    fn matched(
        &self,
        wanted: &Vec<hozo_coverage::generated::Wanted>,
        readers: &Vec<hozo_coverage::generated::Reader>,
        answers: &Vec<hozo_coverage::generated::Answer>,
        shown: &String,
    ) -> Result<hozo_coverage::generated::Matched, hozo_runtime::Error> {
        hozo_coverage::generated::Impl::matched(self, wanted, readers, answers, shown)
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

    fn absent(&self, file: &String) -> Result<Diagnostic, hozo_runtime::Error> {
        hozo_config::generated::Impl::absent(self, file)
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
