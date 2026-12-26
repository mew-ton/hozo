//! トランスパイル: リクエスト `emit` を組み立て、応答のファイルを集めて、置き場と重なりを確かめる。

use std::rc::Rc;

use generated::{Answer, Carrier, Collected, MalformedOutput, Request, Written};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{OutputView, Spec};
use hozo_ir::plugin::{EmitOutput, EmitRequest, TranspilerResult};
use hozo_runtime::Error;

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
        }
    }
    files.sort_by(|a, b| a.0.path.as_bytes().cmp(b.0.path.as_bytes()));
    let mut diagnostics = Vec::new();
    for group in files.chunk_by(|a, b| a.0.path == b.0.path) {
        if group.len() < 2 {
            continue;
        }
        let path = &group[0].0.path;
        let sources: Vec<&str> = group.iter().map(|(_, source)| source.as_str()).collect();
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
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
        files: files.into_iter().map(|(written, _)| written).collect(),
        diagnostics,
    })
}
