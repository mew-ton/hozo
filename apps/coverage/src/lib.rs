//! カバレッジ: テストの対応表から、求めるテストを取り出し、カバレッジの「実行された行」と突き合わせる。

use std::rc::Rc;

use generated::{Answer, Asked, Emitted, Matched, Placed, Reader, Request, Source, Wanted};
use hozo_common::generated::{Diagnostic, Position, Range, Severity};
use hozo_ir::generated::OutputView;
use hozo_ir::plugin::{CoverageRequest, File, LineRange};
use hozo_runtime::Error;
use serde_json::Value;

#[rustfmt::skip]
pub mod generated;

/// 葉の実装。
pub struct Coverage;

impl generated::Leaves for Coverage {
    fn wanted(&self, views: &Vec<OutputView>, files: &Vec<Emitted>) -> Result<Vec<Wanted>, Error> {
        Ok(wanted(views, files))
    }

    fn watched(&self, wanted: &Vec<Wanted>) -> Result<Vec<String>, Error> {
        Ok(watched(wanted))
    }

    fn stale(
        &self,
        wanted: &Vec<Wanted>,
        files: &Vec<Emitted>,
        placed: &Vec<Placed>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(stale(wanted, files, placed))
    }

    fn requests(
        &self,
        protocol: &String,
        wanted: &Vec<Wanted>,
        readers: &Vec<Reader>,
        source: &Source,
    ) -> Result<Asked, Error> {
        Ok(requests(protocol, wanted, readers, source))
    }

    fn matched(
        &self,
        wanted: &Vec<Wanted>,
        readers: &Vec<Reader>,
        answers: &Vec<Answer>,
        shown: &String,
    ) -> Result<Matched, Error> {
        Ok(matched(wanted, readers, answers, shown))
    }
}

/// 葉の実装を持たせた、この名前空間の op。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Coverage))
}

fn wanted(views: &[OutputView], files: &[Emitted]) -> Vec<Wanted> {
    let mut found = Vec::new();
    for view in views {
        for transpiler in &view.config.transpilers {
            let name = format!("hozo-tests.{transpiler}.json");
            let maps = files.iter().filter(|file| {
                file.dir == view.config.dir && file.path.rsplit('/').next() == Some(name.as_str())
            });
            for map in maps {
                let parsed: Option<Value> = serde_json::from_str(&map.content).ok();
                let tests = parsed
                    .as_ref()
                    .and_then(|root| root.get("tests")?.as_array());
                for test in tests.into_iter().flatten() {
                    let Some((name, file, lines)) = required(test) else {
                        continue;
                    };
                    found.push(Wanted {
                        transpiler: transpiler.clone(),
                        name,
                        file,
                        lines,
                        map: map.path.clone(),
                        config: view.config.clone(),
                    });
                }
            }
        }
    }
    found
}

/// 対応表の `tests` の要素一つの、名前と、畳んだファイルと、行。
fn required(test: &Value) -> Option<(String, String, LineRange)> {
    let lines = test.get("lines")?;
    Some((
        test.get("name")?.as_str()?.to_string(),
        folded(test.get("file")?.as_str()?),
        LineRange {
            start: lines.get("start")?.as_i64()?,
            end: lines.get("end")?.as_i64()?,
        },
    ))
}

fn folded(path: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let slashed = path.replace('\\', "/");
    for part in slashed.split('/') {
        match part {
            "" | "." => {}
            ".." if kept.last().is_some_and(|last| *last != "..") => {
                kept.pop();
            }
            part => kept.push(part),
        }
    }
    kept.join("/")
}

fn watched(wanted: &[Wanted]) -> Vec<String> {
    let both = wanted.iter().flat_map(|test| [&test.map, &test.file]);
    let mut paths: Vec<String> = both.cloned().collect();
    paths.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    paths.dedup();
    paths
}

fn stale(wanted: &[Wanted], files: &[Emitted], placed: &[Placed]) -> Vec<Diagnostic> {
    let watched = watched(wanted);
    let compared = files.iter().filter(|file| watched.contains(&file.path));
    compared
        .filter_map(|file| {
            let path = &file.path;
            let there = placed.iter().find(|each| each.path == *path && each.found);
            let message = match there {
                None => format!(
                    "{path} が、置き場にない（hozoc build をやり直して、テストを走らせ直す）"
                ),
                Some(there) if there.content.as_ref() != Some(&file.content) => format!(
                    "置き場の {path} が、今の仕様から集めたものと違う（hozoc build をやり直して、テストを走らせ直す）"
                ),
                Some(_) => return None,
            };
            Some(error("TESTS_REQ2", message, path, None))
        })
        .collect()
}

fn error(code: &str, message: String, file: &str, line: Option<i64>) -> Diagnostic {
    let at = |line| Position { line, col: 1 };
    Diagnostic {
        severity: Severity::Error,
        code: code.to_string(),
        message,
        file: Some(file.to_string()),
        range: line.map(|line| Range {
            start: at(line),
            end: at(line),
        }),
    }
}

/// テストの出力のベースを提供するプラグイン。
fn reader<'a>(test: &Wanted, readers: &'a [Reader]) -> Option<&'a Reader> {
    let provides = |reader: &&Reader| reader.transpilers.contains(&test.config.base);
    readers.iter().find(provides)
}

fn requests(protocol: &str, wanted: &[Wanted], readers: &[Reader], source: &Source) -> Asked {
    let shown = &source.shown;
    let mut asked = Asked {
        requests: Vec::new(),
        diagnostics: Vec::new(),
    };
    if wanted.is_empty() {
        return asked;
    }
    let Some(content) = &source.content else {
        let message = match &source.failure {
            Some(failure) => format!("カバレッジのファイル {shown} を読めない: {failure}"),
            None => format!("カバレッジのファイル {shown} が、UTF-8 の文字列でない"),
        };
        asked
            .diagnostics
            .push(error("TESTS_REQ3", message, shown, None));
        return asked;
    };
    let coverage = File {
        path: source.path.clone(),
        content: content.clone(),
    };
    let mut by_unit: Vec<&Wanted> = wanted.iter().collect();
    by_unit.sort_by_key(|test| test.config.index);
    let mut ordered: Vec<&Reader> = Vec::new();
    for found in by_unit.iter().filter_map(|test| reader(test, readers)) {
        if !ordered.iter().any(|had| had.plugin == found.plugin) {
            ordered.push(found);
        }
    }
    for plugin in ordered {
        if !plugin.coverage {
            let message = format!(
                "基底のプラグイン {} は、カバレッジを読めない（マニフェストの [coverage] enabled が true でない）",
                plugin.plugin
            );
            asked
                .diagnostics
                .push(error("TESTS_REQ3", message, shown, None));
            continue;
        }
        let own = || {
            let all = by_unit.iter();
            all.filter(|test| reader(test, readers).is_some_and(|it| it.plugin == plugin.plugin))
        };
        let mut files: Vec<String> = own().map(|test| test.file.clone()).collect();
        files.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        files.dedup();
        let mut outputs = Vec::new();
        for test in own() {
            let had = |each: &hozo_ir::generated::NamespaceConfig| each.dir == test.config.dir;
            if !outputs.iter().any(had) {
                outputs.push(test.config.clone());
            }
        }
        asked.requests.push(Request {
            plugin: plugin.plugin.clone(),
            request: CoverageRequest {
                protocol: protocol.to_string(),
                coverage: coverage.clone(),
                files,
                outputs,
            },
        });
    }
    asked
}

fn matched(wanted: &[Wanted], readers: &[Reader], answers: &[Answer], shown: &str) -> Matched {
    let refused = answers.iter().filter(|answer| !answer.response.recognized);
    let mut diagnostics: Vec<Diagnostic> = refused
        .map(|answer| {
            let message = format!(
                "基底のプラグイン {} は、カバレッジのファイル {shown} を、読める形と認めなかった",
                answer.plugin
            );
            error("TESTS_REQ3", message, shown, None)
        })
        .collect();
    let answer = |test: &Wanted| {
        let plugin = &reader(test, readers)?.plugin;
        answers.iter().find(|answer| answer.plugin == *plugin)
    };
    let mut ran = Vec::new();
    if !diagnostics.is_empty() || wanted.iter().any(|test| answer(test).is_none()) {
        return Matched { ran, diagnostics };
    }
    for test in wanted {
        let label = format!("{}: {}", test.transpiler, test.name);
        let files = answer(test).into_iter().flat_map(|it| &it.response.files);
        let measured: Vec<_> = files.filter(|file| file.path == test.file).collect();
        let (start, end) = (test.lines.start, test.lines.end);
        let message = if measured.is_empty() {
            format!(
                "求めるテスト {label} が、走ったと確かめられない（カバレッジが、ファイル {} を測っていない）",
                test.file
            )
        } else if measured
            .iter()
            .flat_map(|file| &file.lines)
            .any(|lines| lines.start <= end && start <= lines.end)
        {
            ran.push(label);
            continue;
        } else {
            format!(
                "求めるテスト {label} が、走っていない（カバレッジが、{} の {start}〜{end} 行目を、実行済みと言っていない）",
                test.file
            )
        };
        diagnostics.push(error("TESTS_REQ1", message, &test.file, Some(start)));
    }
    Matched { ran, diagnostics }
}
