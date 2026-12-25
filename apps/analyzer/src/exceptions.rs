//! exception の宣言の IR（ANALYZER_REQ41）と、形の判定（ANALYZER_REQ42）。

use hozo_ir::generated::{Decl, Exception, Type};

use crate::ambient::hozo::analyzer::{ExceptionDecl, Tree, TypeExpr, TypePrefix};
use crate::applied::{applied, owned};
use crate::built::{
    first_token, fqn, lowered, op_param, ordered, span, target, written, MISSING_MODEL,
    MISSING_PREFIX, MISSING_TYPE,
};
use crate::docs::described;
use crate::generated::{ParseError, Rule};
use crate::headed::Entry;
use crate::message::error;
use crate::names::Names;
use crate::resolve::{bare, Place};

fn exception_of(tree: &Tree) -> Option<&ExceptionDecl> {
    match tree {
        Tree::Exception(decl) => Some(decl),
        _ => None,
    }
}

/// 形の型の式が、名前だけで指す model。
fn shaped<'a>(names: &'a Names, expr: &TypeExpr, namespace: &str) -> Option<&'a Entry> {
    match &expr.prefix {
        TypePrefix::Named(name) if bare(expr) => target(names, name, namespace, Place::ModelBase),
        _ => None,
    }
}

/// exception の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    written(names, exception_of)
        .iter()
        .map(|written| {
            let decl = written.decl;
            let shape =
                decl.shape
                    .as_ref()
                    .map(|expr| match shaped(names, expr, written.namespace) {
                        Some(model) => fqn(&model.namespace, &model.name.text),
                        None => MISSING_MODEL.to_string(),
                    });
            let place = (written.file, written.namespace);
            let own = owned(&decl.params);
            let exception = Exception {
                uses: Vec::new(),
                name: fqn(written.namespace, &decl.name.text),
                description: described(names, written.namespace, &decl.modifiers),
                decorators: applied(names, place, "exception", &own, &decl.modifiers),
                span: span(written.file, written.start, &decl.range.end),
                project: None,
                exported: decl.modifiers.exported.is_some(),
                params: decl
                    .params
                    .iter()
                    .map(|each| op_param(names, place, &own, each))
                    .collect(),
                shape,
                body: None,
            };
            (written.order, written.namespace, Decl::Exception(exception))
        })
        .collect()
}

/// ANALYZER_REQ42
pub(crate) fn valid_exception_shapes(names: &Names) -> Vec<ParseError> {
    let mut found = Vec::new();
    for written in written(names, exception_of) {
        let Some(expr) = &written.decl.shape else {
            continue;
        };
        if shaped(names, expr, written.namespace).is_some() {
            continue;
        }
        let lowered = lowered(names, expr, written.namespace, Place::Type, MISSING_TYPE);
        let missing =
            matches!(&lowered, Type::Ref(named) if named.target.starts_with(MISSING_PREFIX));
        if bare(expr) && missing {
            continue;
        }
        let message = format!(
            "例外 {} の形は、model への参照でない。形に書けるのは、model の名前だけ",
            written.decl.name.text
        );
        let error = error(
            Rule::TypeReq21,
            written.file,
            first_token(expr).clone(),
            message,
        );
        found.push((written.order, error));
    }
    ordered(found)
}
