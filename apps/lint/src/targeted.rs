//! 段 `targeted`: 出力の単位一つを単位に、対象の宣言に付けたデコレータを確かめる。

use std::collections::HashSet;

use hozo_ir::generated::{Application, Decl, Decorator, Program};
use hozo_runtime::Error;

use crate::generated::{Attached, Emitting, LintError, Rule, Target, TargetedCalls};
use crate::{error, find};

/// 出力の単位ごとに、判定を呼ぶ。同じ位置の、同じ規則の誤りは、先の単位のものだけを残す（LINT_REQ5）。
pub(crate) fn targeted(
    calls: &dyn TargetedCalls,
    program: &Program,
    emitting: &Emitting,
) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for unit in &emitting.targets {
        let found = calls.attachments(program, unit, emitting)?;
        let mut found_errors = calls.valid_supported(&found, unit)?;
        found_errors.extend(calls.valid_interpreted(program, &found, &emitting.interpreted)?);
        for error in found_errors {
            let at = &error.at;
            let key = (
                error.code.clone(),
                at.file.clone(),
                at.start.line,
                at.start.col,
            );
            if seen.insert(key) {
                errors.push(error);
            }
        }
    }
    Ok(errors)
}

/// 名前空間 `name` か、その祖先のうち、どれかの単位の `namespace` と同じ、いちばん近い名前。
fn covering<'a>(name: &'a str, targets: &[Target]) -> Option<&'a str> {
    let mut at = name;
    while !at.is_empty() {
        if targets.iter().any(|target| target.namespace == at) {
            return Some(at);
        }
        at = at.rsplit_once('.').map_or("", |(parent, _)| parent);
    }
    None
}

/// 単位の対象の宣言と、そのフィールド、ケースに付けたデコレータ（LINT_REQ5）。
pub(crate) fn attachments(program: &Program, unit: &Target, emitting: &Emitting) -> Vec<Attached> {
    let mut found = Vec::new();
    let mut attach = |applications: &[Application], holder: String| {
        for application in applications {
            found.push(Attached {
                application: application.clone(),
                holder: holder.clone(),
            });
        }
    };
    for namespace in &program.namespaces {
        if covering(&namespace.name, &emitting.targets) != Some(unit.namespace.as_str()) {
            continue;
        }
        for decl in &namespace.decls {
            let file = &find::span(decl).file;
            let aimed = unit.files.contains(file) || emitting.shared.contains(file);
            if find::foreign(decl) || !aimed {
                continue;
            }
            let name = find::name(decl);
            if let Some(site) = find::sites(decl).first() {
                attach(site.applications, name.to_string());
            }
            match decl {
                Decl::Model(model) => {
                    for field in &model.fields {
                        attach(&field.decorators, format!("{name}.{}", field.name));
                    }
                }
                Decl::Classify(classify) => {
                    for case in &classify.cases {
                        attach(&case.decorators, format!("{name}.{}", case.name));
                    }
                }
                _ => {}
            }
        }
    }
    found
}

/// 適用が指す、汎用デコレータの FQN か、名前付きデコレータの FQN が、`names` にあるか。
fn listed(application: &Application, names: &[String]) -> bool {
    let general = Some(&application.decorator);
    [general, application.via.as_ref()]
        .into_iter()
        .flatten()
        .any(|name| names.contains(name))
}

/// 適用に書いたデコレータの FQN: 名前付きデコレータを通した適用は、その FQN。
fn written(application: &Application) -> &str {
    application.via.as_ref().unwrap_or(&application.decorator)
}

/// CFG_REQ2: 単位のトランスパイラが、対応しないデコレータ。
pub(crate) fn unsupported(found: &[Attached], unit: &Target) -> Vec<LintError> {
    let mut errors = Vec::new();
    for attached in found {
        if !listed(&attached.application, &unit.unsupported) {
            continue;
        }
        let message = format!(
            "デコレータ {} は、名前空間 {} の単位のトランスパイラが、対応していない（{}）",
            written(&attached.application),
            unit.namespace,
            attached.holder
        );
        errors.push(error(Rule::CfgReq2, &attached.application.span, message));
    }
    errors
}

/// 解釈されないデコレータの直し方: 本体を書けるのは `decorator fn` だけで、`@hint` を付けられるのは、入口でも、節を持つ
/// デコレータでもないものだけ。
fn remedies(decorator: &Decorator) -> Vec<&'static str> {
    let clauses = decorator.throws.len()
        + decorator.outer_throws.len()
        + decorator.catches.len()
        + decorator.reads.len()
        + decorator.effects.len()
        + decorator.implicit_calls.len();
    let mut ways = Vec::new();
    if decorator.fn_ {
        ways.push("デコレータの宣言に本体を書く");
    }
    ways.push("解釈するトランスパイラを、hozo.toml の単位の transpilers に並べる");
    if !decorator.entry && clauses == 0 {
        ways.push("解釈されなくてよい印なら、デコレータの宣言に @hint を付ける");
    }
    ways
}

/// CFG_REQ19: 本体のない、`@hint` でないデコレータのうち、設定が解釈しないもの。指す宣言のない適用は、見ない。
pub(crate) fn uninterpreted(
    program: &Program,
    found: &[Attached],
    interpreted: &[String],
) -> Vec<LintError> {
    let mut errors = Vec::new();
    for attached in found {
        let application = &attached.application;
        if listed(application, interpreted) {
            continue;
        }
        let Some(decorator) = find::decorator(program, &application.decorator) else {
            continue;
        };
        if decorator.body.is_some() || decorator.hint {
            continue;
        }
        let message = format!(
            "@{} を解釈するトランスパイラが、hozo.toml のどの単位にもない（何も生成されない）。{}",
            written(application),
            remedies(decorator).join("。または、")
        );
        errors.push(error(Rule::CfgReq19, &application.span, message));
    }
    errors
}
