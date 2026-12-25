//! read の宣言の IR（ANALYZER_REQ53）と、read と効果の戻り値の判定（ANALYZER_REQ54）。

use hozo_ir::generated::{CarriedCalls, Decl, Read, RefType, Type};

use crate::ambient::hozo::analyzer::{ReadDecl, Tree, TypeOrKeyword};
use crate::applied::{applied, owned};
use crate::built::{
    first_token, fqn, lowered, op_param, ordered, span, target, written, MISSING_STATE,
    MISSING_TYPE,
};
use crate::docs::described;
use crate::effects::effect_of;
use crate::generated::{ParseError, Rule, Token};
use crate::message::error;
use crate::names::Names;
use crate::resolve::Place;

fn read_of(tree: &Tree) -> Option<&ReadDecl> {
    match tree {
        Tree::Read(decl) => Some(decl),
        _ => None,
    }
}

/// read の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    written(names, read_of)
        .iter()
        .map(|written| {
            let decl = written.decl;
            let returns = match &decl.type_.returns {
                Some(TypeOrKeyword::Typed(expr)) => {
                    lowered(names, expr, written.namespace, Place::Type, MISSING_TYPE)
                }
                // read は、値を返すので、値のない戻り値は、代わりの型で持つ
                Some(TypeOrKeyword::Keyword(_)) | None => Type::Ref(RefType {
                    target: MISSING_TYPE.to_string(),
                }),
            };
            let state = decl.type_.target.as_ref().map(|name| {
                match target(names, name, written.namespace, Place::State) {
                    Some(state) => fqn(&state.namespace, &state.name.text),
                    None => MISSING_STATE.to_string(),
                }
            });
            let place = (written.file, written.namespace);
            let own = owned(&decl.params);
            let read = Read {
                uses: Vec::new(),
                name: fqn(written.namespace, &decl.name.text),
                description: described(names, written.namespace, &decl.modifiers),
                decorators: applied(names, place, "read", &own, &decl.modifiers),
                span: span(written.file, written.start, &decl.range.end),
                project: None,
                implicit: decl.implicit.is_some(),
                params: decl
                    .params
                    .iter()
                    .map(|each| op_param(names, place, &own, each))
                    .collect(),
                returns,
                state,
                carried: CarriedCalls { calls: Vec::new() },
            };
            (written.order, written.namespace, Decl::Read(read))
        })
        .collect()
}

/// ANALYZER_REQ54
pub(crate) fn valid_results(names: &Names) -> Vec<ParseError> {
    let mut found: Vec<(usize, ParseError)> = Vec::new();
    for written in written(names, read_of) {
        let decl = written.decl;
        let (at, message): (&Token, String) = match &decl.type_.returns {
            Some(TypeOrKeyword::Typed(_)) => continue,
            Some(TypeOrKeyword::Keyword(word)) => (
                word,
                format!(
                    "read fn {} の戻り値に {} は書けない。read は、値を返す",
                    decl.name.text, word.text
                ),
            ),
            None => (
                &decl.name,
                format!(
                    "read fn {} は、戻り値の型を省けない。read は、値を返す",
                    decl.name.text
                ),
            ),
        };
        let error = error(Rule::TypeReq17, written.file, at.clone(), message);
        found.push((written.order, error));
    }
    for written in written(names, effect_of) {
        let decl = written.decl;
        let at = match &decl.type_.returns {
            Some(TypeOrKeyword::Typed(expr)) => first_token(expr),
            Some(TypeOrKeyword::Keyword(word)) if word.text == "never" => word,
            Some(TypeOrKeyword::Keyword(_)) | None => continue,
        };
        let message = format!(
            "effect fn {} は、値を返せない。効果の戻り値は、省くか、void と書く",
            decl.name.text
        );
        let error = error(Rule::TypeReq17, written.file, at.clone(), message);
        found.push((written.order, error));
    }
    ordered(found)
}
