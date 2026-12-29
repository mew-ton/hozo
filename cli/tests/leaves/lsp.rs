//! 葉 `lsp` のケース。

use std::rc::Rc;

use hozoc::generated::testkit::{HozoPluginHostOpsFake, LspCase, LspCases};
use hozoc::generated::LspInput;
use hozoc::Cli;

use super::Cases;

/// 葉 `lsp` も動く実装。通信は、閉じている。
pub fn serving() -> Cli {
    Cli::serving(
        std::path::Path::new("/work"),
        hozoc::Tools::offline(hozoc::Workers {
            analyzer: Rc::new(hozo_analyzer::ops()),
            linter: Rc::new(hozo_lint::ops()),
            host: Rc::new(HozoPluginHostOpsFake::default()),
        }),
    )
}

impl LspCases for Cases {
    /// 入力が終わっていれば、何も書かずに終わる。
    fn ok(&self) -> LspCase {
        LspCase {
            input: LspInput { plugin_path: None },
            then: None,
        }
    }
}
