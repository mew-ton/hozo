//! 書くファイルと、消すファイルの決定（CLI_REQ19）。

use std::collections::HashSet;

use hozo_common::generated::SourceFile;
use hozo_ir::generated::OutputView;
use hozo_transpile::generated::Written;

use crate::generated::{Changes, Record, Stale};

pub(crate) const RECORD: &str = ".hozoc-outputs.json";

pub(crate) fn output_dirs(views: &[OutputView]) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for view in views {
        if !dirs.contains(&view.config.dir) {
            dirs.push(view.config.dir.clone());
        }
    }
    dirs
}

/// `path` が、ディレクトリ `dir` の下にあるか。`dir` そのものは、下でない。
pub(crate) fn beneath(path: &str, dir: &str) -> bool {
    if dir == "." {
        return !path.starts_with('/') && path != ".." && !path.starts_with("../");
    }
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

pub(crate) fn changes(dirs: &[String], files: &[Written], previous: &[Record]) -> Changes {
    let current: HashSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let mut stale: Vec<Stale> = Vec::new();
    for record in previous {
        for path in &record.paths {
            let seen = stale.iter().any(|one| &one.path == path);
            if !current.contains(path.as_str()) && !seen && beneath(path, &record.dir) {
                stale.push(Stale {
                    path: path.clone(),
                    dir: record.dir.clone(),
                });
            }
        }
    }
    let removed = stale.iter().map(|one| one.path.clone()).collect();

    let mut sorted: Vec<&Written> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let written: Vec<String> = sorted.iter().map(|file| file.path.clone()).collect();
    let mut writing: Vec<SourceFile> = sorted
        .iter()
        .map(|file| SourceFile {
            path: file.path.clone(),
            content: file.content.clone(),
        })
        .collect();
    for dir in dirs {
        let path = match dir.as_str() {
            "." => RECORD.to_string(),
            dir => format!("{dir}/{RECORD}"),
        };
        let held: Vec<&str> = sorted
            .iter()
            .filter(|file| &file.dir == dir)
            .map(|file| file.path.as_str())
            .collect();
        if held.is_empty() {
            stale.push(Stale {
                path,
                dir: dir.clone(),
            });
        } else {
            writing.push(SourceFile {
                path,
                content: record_of(&held),
            });
        }
    }
    Changes {
        stale,
        files: writing,
        written,
        removed,
    }
}

fn record_of(paths: &[&str]) -> String {
    let lines: Vec<String> = paths
        .iter()
        .map(|path| format!("  {}", serde_json::Value::from(*path)))
        .collect();
    format!("[\n{}\n]\n", lines.join(",\n"))
}
