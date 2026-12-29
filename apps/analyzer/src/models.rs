//! model の宣言の IR（ANALYZER_REQ30）と、継承・インデックスのキー・足したフィールド・`override` の判定（ANALYZER_REQ31〜ANALYZER_REQ33、ANALYZER_REQ37、ANALYZER_REQ38）。

mod kinship;
mod model_of;
mod models_impl;

use std::collections::HashMap;

use hozo_ir::generated::{Decl, Field, Model, ModelExtends, ModelIndex, Type};

use crate::ambient::hozo::analyzer::{
    ArmType, Field as FieldTree, Index, Member, ModelDecl, Override, Tree, TypeExpr, TypeOrKeyword,
};
use crate::applied::applied;
use crate::built::{
    core, first_token, firsts, fqn, lowered, missing, ordered, same, scalar_bases, span, target,
    written, Scalars, Written, MISSING_MODEL, MISSING_TYPE,
};
use crate::docs::described;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::Sort;
use crate::message::error;
use crate::names::Names;
use crate::resolve::{bare, Place};
use crate::table::folded;
use crate::unions::arm_types;

use kinship::*;
use model_of::*;
use models_impl::*;

/// model の本体一つ（宣言の本体か、union のアームに、その場で書いた本体）。
pub(crate) struct Body<'a> {
    pub(crate) names: &'a Names,
    pub(crate) file: &'a str,
    pub(crate) namespace: &'a str,
    pub(crate) members: &'a [Member],
}

/// model の宣言の、並びの番号、ファイル、名前。
pub(crate) fn heads(names: &Names) -> Vec<(usize, &str, &Token)> {
    written(names, model_of)
        .into_iter()
        .map(|written| (written.order, written.file, &written.decl.name))
        .collect()
}

/// model の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let models = Models::new(names);
    (0..models.decls.len())
        .map(|at| {
            let written = &models.decls[at];
            (
                written.order,
                written.namespace,
                Decl::Model(models.model(at)),
            )
        })
        .collect()
}

/// ANALYZER_REQ31
pub(crate) fn valid_model_bases(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let mut found: Vec<(usize, ParseError)> = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        let decl = written.decl;
        let name = &decl.name.text;
        let broken = match (&decl.base, models.bases[at]) {
            (Some(base), Base::Model(_)) if models.cyclic[at] => {
                Some((base, format!("model {name} の extends が、循環している")))
            }
            (Some(base), Base::Model(target))
                if index(&models.decls[target].decl.members).is_some() =>
            {
                Some((
                    base,
                    format!(
                        "model {name} の extends の先は、インデックスの model で、継承できない"
                    ),
                ))
            }
            _ => None,
        };
        if let Some((base, message)) = broken {
            found.push((written.order, type_req10(written.file, base, message)));
            continue;
        }
        let known: Option<Vec<&str>> = match models.bases[at] {
            Base::Unwritten => Some(Vec::new()),
            Base::Missing => None,
            Base::Model(base) if models.open(base) => None,
            Base::Model(base) => Some(
                models.expanded[base]
                    .fields
                    .iter()
                    .map(|field| field.name.as_str())
                    .collect(),
            ),
        };
        let Some(known) = known else {
            continue;
        };
        for overridden in overrides(&decl.members) {
            let field = &overridden.name;
            if !known.contains(&field.text.as_str()) {
                let message = if decl.base.is_some() {
                    format!(
                        "model {name} の元の model に、フィールド {} がないので、override できない",
                        field.text
                    )
                } else {
                    format!("model {name} には、元の model がないので、override できない")
                };
                found.push((written.order, type_req10(written.file, field, message)));
            }
        }
    }
    // union のアームに、その場で書いた model は、元を持たない
    for (order, (file, placed)) in names.trees().enumerate() {
        let Tree::Union(union) = &placed.tree else {
            continue;
        };
        for member in &union.members {
            let Some(ArmType::Inline(inline)) = &member.type_ else {
                continue;
            };
            for overridden in overrides(&inline.members) {
                let message = format!(
                    "その場で書いた model {}.{} には、元の model がないので、override できない",
                    union.name.text, member.name.text
                );
                found.push((order, type_req10(file, &overridden.name, message)));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ37
pub(crate) fn valid_override_types(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let kinship = Kinship::new(&models);
    let mut found = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        for touched in models.touched(at) {
            let (true, Some(TypeOrKeyword::Typed(expr))) = (touched.first, &touched.tree.type_)
            else {
                continue;
            };
            let new = models.body(at).typed(expr);
            if kinship.change(&touched.base.type_, &new) == Change::Refused {
                let message = format!(
                    "フィールド {} の型を、元の型から変えられない型にしている。変えられるのは、元の型をアームに持つ union か、元の型を継いだ型。`?` と `[]` は、中の型を、そのように変えられる",
                    touched.tree.name.text
                );
                let error = error(
                    Rule::TypeReq14,
                    written.file,
                    first_token(expr).clone(),
                    message,
                );
                found.push((written.order, error));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ38
pub(crate) fn valid_override_shapes(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let mut found = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        for touched in models.touched(at) {
            let tree = touched.tree;
            let name = &tree.name.text;
            let adorned = !tree.modifiers.decorators.is_empty();
            let message = if !touched.first {
                Some(format!("フィールド {name} への override が、二度ある"))
            } else {
                match &tree.type_ {
                    Some(TypeOrKeyword::Keyword(_)) => (adorned || tree.modifiers.doc.is_some())
                        .then(|| format!("なくすフィールド {name} には、デコレータも説明も付けられない")),
                    _ if adorned => None,
                    Some(TypeOrKeyword::Typed(expr)) => {
                        let new = models.body(at).typed(expr);
                        let old = &touched.base.type_;
                        (!missing(old) && same(old, &new)).then(|| {
                            format!("フィールド {name} への override は、何も変えない。元と等しい型の override には、デコレータが要る")
                        })
                    }
                    None => Some(format!(
                        "フィールド {name} への override は、何も変えない。型を書かない override には、デコレータが要る"
                    )),
                }
            };
            if let Some(message) = message {
                let error = error(Rule::TypeReq15, written.file, tree.name.clone(), message);
                found.push((written.order, error));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ32
pub(crate) fn valid_index_keys(names: &Names) -> Vec<ParseError> {
    let scalars = Scalars::new(names);
    let found = written(names, model_of)
        .iter()
        .filter_map(|written| {
            let key = &index(&written.decl.members)?.key;
            if keyed_by_string(names, &scalars, key, written.namespace)? {
                return None;
            }
            let message = format!(
                "model {} のインデックスのキーの型は、string か、元が string の scalar だけ",
                written.decl.name.text
            );
            let found = error(
                Rule::TypeReq11,
                written.file,
                first_token(key).clone(),
                message,
            );
            Some((written.order, found))
        })
        .collect();
    ordered(found)
}

/// ANALYZER_REQ33
pub(crate) fn valid_added_fields(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let mut found = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        let Some(base) = models.inherited(at) else {
            continue;
        };
        let inherited = &models.expanded[base].fields;
        let removed = &models.expanded[at].removed;
        for field in fields(&written.decl.members) {
            if inherited.iter().any(|known| known.name == field.name.text) {
                let message = format!(
                    "フィールド {} は、元の model にある。元のフィールドを変えるには、override を書く",
                    field.name.text
                );
                let found_error = error(Rule::TypeReq13, written.file, field.name.clone(), message);
                found.push((written.order, found_error));
                continue;
            }
            let similar = inherited.iter().find(|known| {
                folded(&known.name) == folded(&field.name.text) && !removed.contains(&known.name)
            });
            if let Some(known) = similar {
                let message = format!(
                    "フィールド {} は、元の model から受け継ぐ {} と、大文字と小文字と `_` だけが違う",
                    field.name.text, known.name
                );
                let found_error = error(Rule::ResReq12, written.file, field.name.clone(), message);
                found.push((written.order, found_error));
            }
        }
    }
    ordered(found)
}
