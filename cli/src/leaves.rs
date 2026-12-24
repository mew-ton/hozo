//! 状態に触れない葉（`generated::Leaves`）。

use std::collections::BTreeMap;

use hozo_common::generated::{Diagnostic, SourceFile};
use hozo_config::generated::Imported;
use hozo_runtime::Error;

use crate::{diagnostics, generated};

pub(crate) struct Pure;

impl generated::Leaves for Pure {
    fn in_order(
        &self,
        config: &Vec<Diagnostic>,
        plugins: &Vec<Diagnostic>,
        spec: &Vec<Diagnostic>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(diagnostics::in_order(config, plugins, spec))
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
}
