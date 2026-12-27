//! テストの値の組み立て。

use std::collections::BTreeMap;

use hozo_common::generated::{Diagnostic, Position, Range, Severity};
use hozo_ir::generated::{
    Application, CoreName, CoreType, Decl, Field, Model, Namespace, NamespaceConfig,
    NamespaceConfigs, OutputView, Pos, Program, Seams, Span, Spec, TranspilerOptions, Type,
    ViewedSignatures,
};
use hozo_ir::plugin::{CoverageRequest, EmitOutput, EmitRequest, File};
use hozo_plugin_host::generated::{Ended, Order, Plugin, Query};

pub const FILE: &str = "spec/shop.hozo";

pub const VOCABULARY: &str = "hozo:plugin/http/http.hozo";

pub fn files() -> Vec<String> {
    vec![FILE.to_string(), VOCABULARY.to_string()]
}

pub fn plugin(name: &str, namespaces: &[&str]) -> Plugin {
    Plugin {
        name: name.to_string(),
        manifest: format!("plugins/{name}/hozo-plugin.toml"),
        wasm: format!("plugins/{name}/plugin.wasm"),
        namespaces: namespaces.iter().map(ToString::to_string).collect(),
    }
}

pub fn exited(code: i64, stdout: &str) -> Ended {
    Ended {
        code: Some(code),
        stdout: Some(stdout.to_string()),
        failure: None,
    }
}

pub fn stopped(reason: &str) -> Ended {
    Ended {
        code: None,
        stdout: None,
        failure: Some(reason.to_string()),
    }
}

pub fn refused(code: &str) -> Ended {
    exited(
        2,
        &format!(r#"{{"error":{{"code":"{code}","message":"because"}}}}"#),
    )
}

pub fn span(line: i64) -> Span {
    Span {
        file: FILE.to_string(),
        start: Pos { line, col: 1 },
        end: Pos { line, col: 9 },
    }
}

pub fn text() -> Type {
    Type::Core(CoreType {
        name: CoreName::String,
    })
}

pub fn applied(decorator: &str) -> Vec<Application> {
    vec![Application {
        decorator: decorator.to_string(),
        via: None,
        args: vec![],
        span: span(1),
    }]
}

/// model `name`。`line` 行目にあり、デコレータ `on` が付き、フィールド一つに、デコレータ `field` が付く。
pub fn model(name: &str, line: i64, on: &[&str], field: &[&str]) -> Decl {
    Decl::Model(Model {
        name: name.to_string(),
        description: None,
        decorators: on.iter().flat_map(|each| applied(each)).collect(),
        span: span(line),
        project: None,
        uses: vec![],
        exported: true,
        fields: vec![Field {
            name: "id".to_string(),
            description: None,
            type_: text(),
            decorators: field.iter().flat_map(|each| applied(each)).collect(),
            span: span(line),
        }],
        index: None,
        extends: None,
        synthesized_from: None,
    })
}

pub fn program(decls: Vec<Decl>) -> Program {
    Program {
        version: "9.9".to_string(),
        namespaces: vec![Namespace {
            name: "shop".to_string(),
            description: None,
            decls,
        }],
        binds: vec![],
        projects: vec![],
        vocabulary_owners: vec![],
    }
}

pub fn spec(program: Program) -> Spec {
    Spec {
        version: "9.9".to_string(),
        namespaces: NamespaceConfigs(BTreeMap::new()),
        program,
    }
}

pub fn query(plugin_name: &str) -> Query {
    Query {
        plugin: plugin(plugin_name, &[]),
        request: CoverageRequest {
            protocol: "9.9".to_string(),
            coverage: File {
                path: "/abs/cover.out".to_string(),
                content: "mode: set\n".to_string(),
            },
            files: vec!["gen/shop/a_test.go".to_string()],
            outputs: vec![],
        },
    }
}

pub fn order(plugin_name: &str, outputs: &[&[&str]]) -> Order {
    order_on(plugin_name, outputs, program(vec![]))
}

pub fn order_on(plugin_name: &str, outputs: &[&[&str]], program: Program) -> Order {
    Order {
        plugin: plugin(plugin_name, &[]),
        request: EmitRequest {
            protocol: "9.9".to_string(),
            spec: spec(program),
            outputs: outputs.iter().map(|names| output(names)).collect(),
        },
    }
}

fn output(names: &[&str]) -> EmitOutput {
    let transpilers: Vec<String> = names.iter().map(ToString::to_string).collect();
    EmitOutput {
        transpilers: transpilers.clone(),
        view: OutputView {
            viewer: "shop".to_string(),
            config: NamespaceConfig {
                index: 0,
                language: "go".to_string(),
                base: "go".to_string(),
                out: "gen".to_string(),
                dir: "gen/shop".to_string(),
                transpilers,
                options: TranspilerOptions(BTreeMap::new()),
                seams: Seams(BTreeMap::new()),
                language_options: TranspilerOptions(BTreeMap::new()),
            },
            files: vec![FILE.to_string()],
            synthesized: vec![],
            entries: vec![],
            ops: ViewedSignatures(BTreeMap::new()),
        },
    }
}

/// 範囲は、始まりの行、列、終わりの行、列。
pub fn diagnostic(
    severity: Severity,
    code: &str,
    message: &str,
    file: Option<&str>,
    range: Option<(i64, i64, i64, i64)>,
) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message: message.to_string(),
        file: file.map(str::to_string),
        range: range.map(|(line, col, end_line, end_col)| Range {
            start: Position { line, col },
            end: Position {
                line: end_line,
                col: end_col,
            },
        }),
    }
}
