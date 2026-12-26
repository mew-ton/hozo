//! 応答の `errors` と `warnings` を、診断にする（PLUGINHOST_REQ5）。

use hozo_common::generated::{Diagnostic, Position, Range, Severity};
use hozo_ir::generated::{Decl, Pos, Program, Span};
use hozo_ir::plugin::{self, ReadResponse, Warning};

use crate::generated::{Answer, Plugin};

struct Places<'a> {
    program: &'a Program,
    files: &'a [String],
}

pub(crate) fn read(
    plugin: &Plugin,
    response: &ReadResponse,
    program: &Program,
    files: &[String],
) -> Vec<Diagnostic> {
    let places = Places { program, files };
    places.findings(&plugin.name, &response.errors, &response.warnings)
}

pub(crate) fn emit(answer: &Answer, files: &[String]) -> Vec<Diagnostic> {
    let request = &answer.order.request;
    let places = Places {
        program: &request.spec.program,
        files,
    };
    let mut found = Vec::new();
    for (output, asked) in answer.response.outputs.iter().zip(&request.outputs) {
        for (result, transpiler) in output.results.iter().zip(&asked.transpilers) {
            let errors = result.errors.as_deref().unwrap_or_default();
            found.extend(places.findings(transpiler, errors, &result.warnings));
        }
    }
    found
}

pub(crate) fn distinct(earlier: &[Diagnostic], later: &[Diagnostic]) -> Vec<Diagnostic> {
    let mut kept: Vec<Diagnostic> = Vec::new();
    for each in earlier.iter().chain(later) {
        if !kept.contains(each) {
            kept.push(each.clone());
        }
    }
    kept
}

impl Places<'_> {
    fn findings(
        &self,
        name: &str,
        errors: &[plugin::Diagnostic],
        warnings: &[Warning],
    ) -> Vec<Diagnostic> {
        let errors = errors.iter().map(|each| {
            let (code, message) = (each.code.clone(), each.message.clone());
            self.diagnostic(Severity::Error, code, message, each.at.as_deref())
        });
        let warnings = warnings.iter().map(|each| {
            let (code, message) = match each.code.as_deref() {
                None | Some("") => ("PLG_REQ4", format!("{name}: {}", each.message)),
                Some(code) => (code, each.message.clone()),
            };
            let at = each.at.as_deref();
            self.diagnostic(Severity::Warning, code.to_string(), message, at)
        });
        errors.chain(warnings).collect()
    }

    fn diagnostic(
        &self,
        severity: Severity,
        code: String,
        message: String,
        at: Option<&str>,
    ) -> Diagnostic {
        let (file, range) = self.place(at.unwrap_or_default());
        Diagnostic {
            severity,
            code,
            message,
            file,
            range,
        }
    }

    fn place(&self, at: &str) -> (Option<String>, Option<Range>) {
        if let Some(span) = self.declared(at) {
            let range = Range {
                start: position(&span.start),
                end: position(&span.end),
            };
            return (Some(span.file.clone()), Some(range));
        }
        if let Some((file, position)) = split(at) {
            let range = Range {
                start: position.clone(),
                end: position,
            };
            return (Some(file.to_string()), self.has(file).then_some(range));
        }
        (self.has(at).then(|| at.to_string()), None)
    }

    fn has(&self, file: &str) -> bool {
        self.files.iter().any(|each| each == file)
    }

    fn declared(&self, name: &str) -> Option<&Span> {
        let decls = self.program.namespaces.iter().flat_map(|each| &each.decls);
        decls
            .map(named)
            .find(|(each, _)| *each == name)
            .map(|(_, span)| span)
    }
}

fn named(decl: &Decl) -> (&str, &Span) {
    match decl {
        Decl::Model(x) => (&x.name, &x.span),
        Decl::Scalar(x) => (&x.name, &x.span),
        Decl::Union(x) => (&x.name, &x.span),
        Decl::State(x) => (&x.name, &x.span),
        Decl::Exception(x) => (&x.name, &x.span),
        Decl::Effect(x) => (&x.name, &x.span),
        Decl::Read(x) => (&x.name, &x.span),
        Decl::Classify(x) => (&x.name, &x.span),
        Decl::Decorator(x) => (&x.name, &x.span),
        Decl::Op(x) => (&x.name, &x.span),
        Decl::Ambient(x) => (&x.name, &x.span),
    }
}

fn position(pos: &Pos) -> Position {
    Position {
        line: pos.line,
        col: pos.col,
    }
}

/// `<ファイル>:<行>:<列>` を分ける。ファイルのパスが `:` を含むので、後ろから分ける。
fn split(at: &str) -> Option<(&str, Position)> {
    let (rest, col) = at.rsplit_once(':')?;
    let (file, line) = rest.rsplit_once(':')?;
    Some((
        file,
        Position {
            line: ordinal(line)?,
            col: ordinal(col)?,
        },
    ))
}

fn ordinal(text: &str) -> Option<i64> {
    text.parse().ok().filter(|each| *each >= 1)
}
