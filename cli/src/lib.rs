//! コマンドライン `hozoc`。設計は `spec/cli.hozo`。

use std::io::Write;
use std::path::Path;
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, SourceFile};

mod diagnostics;
mod files;
#[rustfmt::skip]
pub mod generated;
mod text;

/// コマンドを一つ走らせて、終了コードを返す（決定 CLI_ADR7）。
///
/// - `cwd` は、作業ディレクトリ: プロジェクトのルート（決定 CLI_ADR9）。
/// - `analyzer` は、名前空間 `hozo.analyzer` の op の実装。
/// - `args` は、プログラム名を含まない引数の並び。
///
/// 環境変数は、読まない（決定 CLI_ADR9）。
pub fn run(
    cwd: &Path,
    analyzer: Rc<dyn generated::HozoAnalyzerOps>,
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let ops = generated::Impl::new(
        Rc::new(diagnostics::InOrder),
        Rc::new(files::Files::new(cwd)),
        Rc::new(diagnostics::ByErrors),
        analyzer,
        Rc::new(hozo_config::ops()),
    );
    generated::rust_cli::main(&ops, &text::Text, args, &|_| None, stdout, stderr)
}

impl generated::HozoAnalyzerOps for hozo_analyzer::generated::Impl {
    fn parse(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
    ) -> Result<Vec<Diagnostic>, hozo_runtime::Error> {
        hozo_analyzer::generated::Impl::parse(self, files, vocabulary)
    }
}

impl generated::HozoConfigOps for hozo_config::generated::Impl {
    fn load(
        &self,
        file: &Option<SourceFile>,
    ) -> Result<hozo_config::generated::Loaded, hozo_runtime::Error> {
        hozo_config::generated::Impl::load(self, file)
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
}
