//! テストの値の組み立て。

use std::collections::BTreeMap;

use hozo_ir::generated::{
    NamespaceConfig, NamespaceConfigs, OutputView, Program, Seams, Spec, TranspilerOptions,
    ViewedSignatures,
};
use hozo_ir::plugin::{EmitResponse, File, OutputResult, TranspilerResult};
use hozo_transpile::generated::{Answer, Carrier, Request};

pub fn spec() -> Spec {
    Spec {
        version: "9.9".to_string(),
        namespaces: NamespaceConfigs(BTreeMap::new()),
        program: Program {
            version: "9.9".to_string(),
            namespaces: vec![],
            binds: vec![],
            projects: vec![],
            vocabulary_owners: vec![],
        },
    }
}

/// 単位 `index` が、名前空間 `viewer` を、`dir` に出力する。
pub fn view(index: i64, viewer: &str, dir: &str, transpilers: &[&str]) -> OutputView {
    OutputView {
        viewer: viewer.to_string(),
        config: NamespaceConfig {
            index,
            language: "go".to_string(),
            base: "go".to_string(),
            out: "gen".to_string(),
            dir: dir.to_string(),
            transpilers: transpilers.iter().map(ToString::to_string).collect(),
            options: TranspilerOptions(BTreeMap::new()),
            seams: Seams(BTreeMap::new()),
            language_options: TranspilerOptions(BTreeMap::new()),
        },
        files: vec![],
        synthesized: vec![],
        entries: vec![],
        ops: ViewedSignatures(BTreeMap::new()),
    }
}

pub fn carrier(plugin: &str, transpilers: &[&str]) -> Carrier {
    Carrier {
        plugin: plugin.to_string(),
        transpilers: transpilers.iter().map(ToString::to_string).collect(),
    }
}

/// `request` への応答。`files` は、出力ごと、トランスパイラごとの、`path` と `content`。
pub fn answer(request: &Request, files: &[&[&[(&str, &str)]]]) -> Answer {
    let result = |files: &&[(&str, &str)]| TranspilerResult {
        files: files
            .iter()
            .map(|(path, content)| File {
                path: path.to_string(),
                content: content.to_string(),
            })
            .collect(),
        warnings: vec![],
        errors: None,
    };
    let output = |results: &&[&[(&str, &str)]]| OutputResult {
        results: results.iter().map(result).collect(),
    };
    Answer {
        plugin: request.plugin.clone(),
        request: request.request.clone(),
        response: EmitResponse {
            outputs: files.iter().map(output).collect(),
        },
    }
}
