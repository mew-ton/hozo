//! コマンドライン `hozoc` の中身。設計は `spec/cli.hozo`。実行ファイルの入口は `main.rs`（決定 CLI_ADR7）。

use std::io::Write;
use std::path::Path;
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, SourceFile};
use hozo_runtime::Error;

mod files;
#[rustfmt::skip]
pub mod generated;
mod report;

impl generated::HozoConfigOps for hozo_config::generated::Impl {
    fn load(&self, file: &Option<SourceFile>) -> Result<hozo_config::generated::Loaded, Error> {
        hozo_config::generated::Ops::load(self, file)
    }
}

impl generated::HozoAnalyzerOps for hozo_analyzer::generated::Impl {
    fn parse(&self, files: &Vec<SourceFile>) -> Result<Vec<Diagnostic>, Error> {
        hozo_analyzer::generated::Ops::parse(self, files)
    }
}

/// `dir` を作業ディレクトリとして、コマンドを一つ走らせ、終了コードを返す。`args` は、プログラムの名前の後ろの引数。
/// `analyzer` は、名前空間 `hozo.analyzer` の op の実装。
pub fn run(
    dir: &Path,
    analyzer: Rc<dyn generated::HozoAnalyzerOps>,
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let ops = generated::Impl::new(
        Rc::new(report::Order),
        Rc::new(files::Files::new(dir)),
        Rc::new(report::Verdicts),
        analyzer,
        Rc::new(hozo_config::ops()),
    );
    generated::rust_cli::main(
        &ops,
        &report::Text,
        args,
        &|name| std::env::var(name).ok(),
        stdout,
        stderr,
    )
}

/// 名前空間 `hozo.analyzer` の op の、本物の実装。
pub fn analyzer() -> Rc<dyn generated::HozoAnalyzerOps> {
    Rc::new(hozo_analyzer::ops())
}
