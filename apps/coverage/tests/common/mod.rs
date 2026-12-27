//! テストの値の組み立て。

use std::collections::BTreeMap;

use hozo_coverage::generated::{Answer, Emitted, Placed, Reader, Source, Wanted};
use hozo_ir::generated::{NamespaceConfig, OutputView, Seams, TranspilerOptions, ViewedSignatures};
use hozo_ir::plugin::{CoverageResponse, CoveredFile, LineRange};

/// 単位 `index` が、ベース `base` で、`dir` に出力する設定。
pub fn config(index: i64, base: &str, dir: &str, transpilers: &[&str]) -> NamespaceConfig {
    NamespaceConfig {
        index,
        language: "go".to_string(),
        base: base.to_string(),
        out: "gen".to_string(),
        dir: dir.to_string(),
        transpilers: transpilers.iter().map(ToString::to_string).collect(),
        options: TranspilerOptions(BTreeMap::new()),
        seams: Seams(BTreeMap::new()),
        language_options: TranspilerOptions(BTreeMap::new()),
    }
}

pub fn view(config: NamespaceConfig) -> OutputView {
    OutputView {
        viewer: "server".to_string(),
        config,
        files: vec![],
        synthesized: vec![],
        entries: vec![],
        ops: ViewedSignatures(BTreeMap::new()),
    }
}

pub fn emitted(path: &str, content: &str, dir: &str) -> Emitted {
    Emitted {
        path: path.to_string(),
        content: content.to_string(),
        dir: dir.to_string(),
    }
}

/// テスト `name` が、`file` の `start`〜`end` 行目にある、対応表の `tests` の要素。
pub fn entry(name: &str, file: &str, start: i64, end: i64) -> String {
    format!(r#"{{"name":"{name}","file":"{file}","lines":{{"start":{start},"end":{end}}}}}"#)
}

pub fn map(entries: &[String]) -> String {
    format!(r#"{{"tests":[{}]}}"#, entries.join(","))
}

/// トランスパイラ `transpiler` の、`file` の `start`〜`end` 行目のテスト `name`。対応表は、`<config.dir>/hozo-tests.<transpiler>.json`。
pub fn test(
    transpiler: &str,
    name: &str,
    file: &str,
    lines: (i64, i64),
    config: &NamespaceConfig,
) -> Wanted {
    Wanted {
        transpiler: transpiler.to_string(),
        name: name.to_string(),
        file: file.to_string(),
        lines: LineRange {
            start: lines.0,
            end: lines.1,
        },
        map: format!("{}/hozo-tests.{transpiler}.json", config.dir),
        config: config.clone(),
    }
}

pub fn placed(path: &str, content: Option<&str>) -> Placed {
    Placed {
        path: path.to_string(),
        found: true,
        content: content.map(ToString::to_string),
    }
}

pub fn reader(plugin: &str, transpilers: &[&str], coverage: bool) -> Reader {
    Reader {
        plugin: plugin.to_string(),
        transpilers: transpilers.iter().map(ToString::to_string).collect(),
        coverage,
    }
}

pub const SHOWN: &str = "out/cover.out";

pub fn source() -> Source {
    Source {
        shown: SHOWN.to_string(),
        path: "/abs/out/cover.out".to_string(),
        content: Some("mode: set\n".to_string()),
        failure: None,
    }
}

/// プラグイン `plugin` の応答。`files` は、ファイルごとの、実行された行の範囲。
pub fn answer(plugin: &str, recognized: bool, files: &[(&str, &[(i64, i64)])]) -> Answer {
    let covered = |(path, lines): &(&str, &[(i64, i64)])| CoveredFile {
        path: path.to_string(),
        lines: lines
            .iter()
            .map(|&(start, end)| LineRange { start, end })
            .collect(),
    };
    Answer {
        plugin: plugin.to_string(),
        response: CoverageResponse {
            recognized,
            files: files.iter().map(covered).collect(),
        },
    }
}
