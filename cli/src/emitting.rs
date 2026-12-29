//! 書いて消す出力の選択（CLI_REQ20）と、書くファイルと、消すファイルの決定（CLI_REQ19）。

use std::collections::HashSet;

use hozo_common::generated::SourceFile;
use hozo_config::generated::Target;
use hozo_ir::generated::OutputView;
use hozo_transpile::generated::Written;

use crate::generated::{Aimed, Changes, Plan, Record, Stale};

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

/// 名前空間 `name` が、`ancestor` と同じか、その子孫か。
fn within(name: &str, ancestor: &str) -> bool {
    let rest = name.strip_prefix(ancestor);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

pub(crate) fn aimed(
    arguments: &[String],
    plan: &Plan,
    files: &[Written],
    targets: &[Target],
) -> Aimed {
    let chosen = |name: &str| arguments.is_empty() || arguments.iter().any(|n| within(name, n));
    let targeted = |name: &str| targets.iter().any(|t| within(name, &t.unit.namespace));
    let selects = |n: &String| {
        let mut names = plan.declared.iter().map(|d| d.namespace.as_str());
        names.any(|name| within(name, n) && targeted(name))
    };
    let views: Vec<OutputView> = plan
        .views
        .iter()
        .filter(|view| chosen(&view.viewer))
        .cloned()
        .collect();
    let dirs = output_dirs(&views);
    Aimed {
        files: files
            .iter()
            .filter(|file| dirs.contains(&file.dir))
            .cloned()
            .collect(),
        views,
        unknown: arguments.iter().filter(|n| !selects(n)).cloned().collect(),
    }
}

/// `path` が、ディレクトリ `dir` の下にあるか。`dir` そのものは、下でない。
pub(crate) fn beneath(path: &str, dir: &str) -> bool {
    if dir == "." {
        return !hozo_config::is_absolute(path) && path != ".." && !path.starts_with("../");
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
