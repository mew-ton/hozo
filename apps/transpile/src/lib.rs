//! トランスパイル: リクエスト `emit` を組み立て、応答のファイルを集めて、置き場と重なりと、テストの対応表を確かめる。

use std::rc::Rc;

use generated::{Answer, Carrier, Collected, MalformedOutput, Request, Written};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{OutputView, Spec};
use hozo_ir::plugin::{EmitOutput, EmitRequest, TranspilerResult};
use hozo_runtime::Error;
use serde_json::Value;

#[rustfmt::skip]
pub mod generated;

/// 葉の実装。
pub struct Transpile;

impl generated::Leaves for Transpile {
    fn requests(
        &self,
        spec: &Spec,
        views: &Vec<OutputView>,
        carriers: &Vec<Carrier>,
    ) -> Result<Vec<Request>, Error> {
        Ok(requests(spec, views, carriers))
    }

    fn collected(
        &self,
        views: &Vec<OutputView>,
        answers: &Vec<Answer>,
    ) -> Result<Collected, Error> {
        collected(views, answers)
    }
}

/// 葉の実装を持たせた、この名前空間の op。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Transpile))
}

fn requests(spec: &Spec, views: &[OutputView], carriers: &[Carrier]) -> Vec<Request> {
    let named = views.iter().flat_map(|view| &view.config.transpilers);
    let mut ordered: Vec<&Carrier> = Vec::new();
    for name in named {
        let carrier = carriers
            .iter()
            .find(|carrier| carrier.transpilers.contains(name));
        if let Some(carrier) =
            carrier.filter(|found| !ordered.iter().any(|had| had.plugin == found.plugin))
        {
            ordered.push(carrier);
        }
    }
    let mut requests = Vec::new();
    for carrier in ordered {
        let mut outputs = Vec::new();
        for view in views {
            let named = view.config.transpilers.iter();
            let own: Vec<String> = named
                .filter(|name| carrier.transpilers.contains(name))
                .cloned()
                .collect();
            if !own.is_empty() {
                outputs.push(EmitOutput {
                    transpilers: own,
                    view: view.clone(),
                });
            }
        }
        requests.push(Request {
            plugin: carrier.plugin.clone(),
            request: EmitRequest {
                protocol: spec.version.clone(),
                spec: spec.clone(),
                outputs,
            },
        });
    }
    requests
}

fn clean(path: &str) -> String {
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

fn under(path: &str, dir: &str) -> bool {
    if path.is_empty() || path == ".." || path.starts_with("../") {
        return false;
    }
    dir.is_empty()
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn rooted(path: &str) -> bool {
    let drive = matches!(path.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    path.starts_with(['/', '\\']) || drive
}

fn place(view: &OutputView) -> String {
    format!(
        "{} 番目の [[emit]] の名前空間 {}",
        view.config.index, view.viewer
    )
}

/// トランスパイラ `name` の、出力 `view` への答えと、そのプラグイン。
fn answered<'a>(
    answers: &'a [Answer],
    view: &OutputView,
    name: &String,
) -> Option<(&'a str, &'a TranspilerResult)> {
    for answer in answers {
        for (at, output) in answer.request.outputs.iter().enumerate() {
            let same =
                output.view.viewer == view.viewer && output.view.config.index == view.config.index;
            let Some(order) = output
                .transpilers
                .iter()
                .position(|each| each == name)
                .filter(|_| same)
            else {
                continue;
            };
            let result = answer
                .response
                .outputs
                .get(at)
                .and_then(|output| output.results.get(order));
            let clean = result.filter(|result| result.errors.as_ref().is_none_or(Vec::is_empty));
            return clean.map(|result| (answer.plugin.as_str(), result));
        }
    }
    None
}

/// テストの対応表のパスなら、名前の `hozo-tests.` と `.json` の間。
fn map_name(path: &str) -> Option<&str> {
    let last = path.rsplit('/').next().unwrap_or(path);
    last.strip_prefix("hozo-tests.")?.strip_suffix(".json")
}

/// 1 以上で、32 ビットの符号付き整数に収まる整数。
fn line(value: Option<&Value>) -> Option<i64> {
    let line = value?.as_i64()?;
    (1..=i64::from(i32::MAX)).contains(&line).then_some(line)
}

/// テストの対応表の中身 `content` を確かめる。約束の形でなければ、その理由（TRANSPILE_REQ4）。
fn test_map(
    between: &str,
    transpiler: &str,
    content: &str,
    listed: impl Fn(&str) -> bool,
) -> Result<(), String> {
    if between != transpiler {
        return Err(format!(
            "対応表の名前のトランスパイラ \"{between}\" が、起動したトランスパイラ \"{transpiler}\" でない"
        ));
    }
    let Ok(Value::Object(top)) = serde_json::from_str::<Value>(content) else {
        return Err("対応表が JSON のオブジェクトでない".to_string());
    };
    let tests = match top.get("tests") {
        None | Some(Value::Null) => return Err("tests がない".to_string()),
        Some(Value::Array(tests)) => tests,
        Some(_) => return Err("tests が配列でない".to_string()),
    };
    let mut names: Vec<&str> = Vec::new();
    for (i, test) in tests.iter().enumerate() {
        let Value::Object(test) = test else {
            return Err(format!("tests[{i}] がオブジェクトでない"));
        };
        let text = |key: &str| match test.get(key) {
            None | Some(Value::Null) => Err(format!("tests[{i}] に {key} がない")),
            Some(Value::String(text)) => Ok(text.as_str()),
            Some(_) => Err(format!("tests[{i}] の {key} が文字列でない")),
        };
        let (name, file) = (text("name")?, text("file")?);
        let lines = match test.get("lines") {
            None | Some(Value::Null) => return Err(format!("tests[{i}] に lines がない")),
            Some(lines) => lines,
        };
        let range = (line(lines.get("start")), line(lines.get("end")));
        if !matches!(range, (Some(start), Some(end)) if start <= end) {
            return Err(format!(
                "tests[{i}] の lines が、1 以上の整数の start と end（始まり ≦ 終わり）を持つオブジェクトでない"
            ));
        }
        if name.is_empty() {
            return Err(format!("tests[{i}] の name が空"));
        }
        if names.contains(&name) {
            return Err(format!("name \"{name}\" が二度ある"));
        }
        names.push(name);
        if !listed(file) {
            return Err(format!(
                "tests[{i}] の file \"{file}\" が、同じ応答の files にない"
            ));
        }
    }
    Ok(())
}

fn collected(views: &[OutputView], answers: &[Answer]) -> Result<Collected, Error> {
    let mut files: Vec<(Written, String)> = Vec::new();
    for view in views {
        let dir = &view.config.dir;
        let same = views
            .iter()
            .filter(|other| other.config.index == view.config.index);
        let nested: Vec<&String> = same
            .map(|other| &other.config.dir)
            .filter(|other| under(other, dir))
            .collect();
        for name in &view.config.transpilers {
            let Some((plugin, result)) = answered(answers, view, name) else {
                continue;
            };
            let malformed = |reason: String| -> Error {
                MalformedOutput {
                    plugin: plugin.to_string(),
                    reason,
                }
                .into()
            };
            let mut seen: Vec<String> = Vec::new();
            for file in &result.files {
                let path = clean(&file.path);
                let inside = |other: &&String| &path == *other || under(&path, other);
                if rooted(&file.path) || !under(&path, dir) || nested.iter().any(inside) {
                    let (given, at) = (&file.path, place(view));
                    return Err(malformed(format!(
                        "PLG_REQ1: files の path \"{given}\" が、{at} の出力先 {dir} の下にない"
                    )));
                }
                if seen.contains(&path) {
                    return Err(malformed(format!(
                        "PLG_REQ2: files の path \"{}\" が二度ある",
                        file.path
                    )));
                }
                seen.push(path.clone());
                let written = Written {
                    path,
                    content: file.content.clone(),
                    dir: dir.clone(),
                };
                files.push((written, format!("トランスパイラ {name}（{}）", place(view))));
            }
            for (file, path) in result.files.iter().zip(&seen) {
                let Some(between) = map_name(path) else {
                    continue;
                };
                let listed = |named: &str| {
                    seen.iter().any(|path| path == named)
                        || result.files.iter().any(|file| file.path == named)
                };
                if let Err(why) = test_map(between, name, &file.content, listed) {
                    return Err(malformed(format!(
                        "PLG_REQ3: files の、テストの対応表 \"{}\" が、約束の形でない: {why}",
                        file.path
                    )));
                }
            }
        }
    }
    files.sort_by(|a, b| a.0.path.as_bytes().cmp(b.0.path.as_bytes()));
    let mut diagnostics = Vec::new();
    let mut kept = Vec::new();
    for group in files.chunk_by(|a, b| a.0.path == b.0.path) {
        kept.push(group[group.len() - 1].0.clone());
        if group.len() < 2 {
            continue;
        }
        let path = &group[0].0.path;
        let sources: Vec<&str> = group.iter().map(|(_, source)| source.as_str()).collect();
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "CFG_REQ1".to_string(),
            message: format!(
                "{path} に二つ以上の出どころが書こうとした: {}",
                sources.join("、")
            ),
            file: Some(path.clone()),
            range: None,
        });
    }
    Ok(Collected {
        files: kept,
        diagnostics,
    })
}
