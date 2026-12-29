//! デコレータの宣言の IR（ANALYZER_REQ59）と、`bind` の IR（ANALYZER_REQ60）。

mod decorator;
mod decorator_of;

use hozo_ir::generated::{
    AnyOf, AnyParam, Bind, BindTarget, CaseKind, CatchMode, CatchesClause, Decl, Decorator,
    DecoratorAlias, DecoratorTarget, DirectRead, EffectOn, EffectRef, NamedEffect, NeverType,
    Param, ParamType, ReadRef, ThrowsClause, Type, TypeParam,
};

use std::collections::BTreeSet;

use crate::ambient::hozo::analyzer::{
    self as tree, BindDecl, Clause, DecoratorDecl, DecoratorParam, KindRef, Tree, TypeOrKeyword,
};
use crate::applied::{applied, Site as Applying};
use crate::built::{fqn, lowered, span, target, written, Written, MISSING_STATE, MISSING_TYPE};
use crate::docs::described;
use crate::effects::operated;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::{kinds, Sort};
use crate::lexeme::elements;
use crate::message::error;
use crate::names::Names;
use crate::ops::{once, relations, Clauses};
use crate::resolve::{bare, Place};
use crate::unions::{Opened, MISSING_EFFECT};

use decorator::*;
use decorator_of::*;

pub(crate) const MISSING_DECORATOR: &str = "$missing:decorator";

/// 名前空間 `namespace` に書いた、ケースの絞り `kind` の IR。
pub(crate) fn case_kind(names: &Names, namespace: &str, kind: &tree::CaseKind) -> CaseKind {
    let (classify, subject) = match &kind.subject {
        None => (None, None),
        Some(TypeOrKeyword::Keyword(word)) if word.text == "never" => {
            (None, Some(Type::Never(NeverType {})))
        }
        Some(TypeOrKeyword::Keyword(_)) => (None, None),
        Some(TypeOrKeyword::Typed(expr)) => {
            let classify = match &expr.prefix {
                tree::TypePrefix::Named(name) if bare(expr) => {
                    let entry = target(names, name, namespace, Place::Unjudged);
                    entry
                        .filter(|entry| {
                            matches!(
                                entry.sort,
                                Some(Sort::Classify | Sort::Raised | Sort::States)
                            )
                        })
                        .map(|entry| fqn(&entry.namespace, &entry.name.text))
                }
                _ => None,
            };
            let subject = classify
                .is_none()
                .then(|| lowered(names, expr, namespace, Place::Type, MISSING_TYPE));
            (classify, subject)
        }
    };
    CaseKind { classify, subject }
}

/// デコレータの宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let opened = Opened::new(names);
    written(names, decorator_of)
        .iter()
        .map(|written| {
            let decl = Decl::Decorator(decorator(names, &opened, written));
            (written.order, written.namespace, decl)
        })
        .collect()
}

/// `bind` の、ファイルと、状態の名前の字句（`Program.binds` の並び）。
pub(crate) fn bind_sites(names: &Names) -> Vec<(&str, &Token)> {
    bound(names)
        .iter()
        .map(|written| (written.file, &written.decl.name))
        .collect()
}

/// ANALYZER_REQ60
pub(crate) fn binds(names: &Names) -> Vec<Bind> {
    bound(names)
        .iter()
        .map(|written| {
            let decl = written.decl;
            Bind {
                namespace: written.namespace.to_string(),
                state: match target(names, &decl.name, written.namespace, Place::State) {
                    Some(state) => fqn(&state.namespace, &state.name.text),
                    None => MISSING_STATE.to_string(),
                },
                target: BindTarget {
                    namespace: decl.target.text.clone(),
                    deep: decl.wildcard.text == "**",
                },
                span: span(written.file, written.start, &decl.range.end),
            }
        })
        .collect()
}

/// デコレータの宣言の、包む相手を受ける引数、本体の道ごとの呼び出しの数、`implicit calls` の節と相手の誤り
/// （DEC_REQ24、DEC_REQ16、DEC_REQ26、DEC_REQ27。ANALYZER_REQ93）。
pub(crate) fn valid_decorator_decls(names: &Names) -> Vec<ParseError> {
    let mut found = Vec::new();
    for written in written(names, decorator_of) {
        let (name, clauses, targets, may_hold_implicit) = match written.decl {
            DecoratorDecl::Fn(decl) => {
                found.extend(unproceeded(decl, written.file));
                found.extend(wrapping(decl, written.file));
                let targets = vec!["op".to_string()];
                (&decl.name.text, &decl.clauses, targets, decl.body.is_none())
            }
            DecoratorDecl::For(decl) => {
                let targets = kinds(&decl.targets);
                let may_hold_implicit = targets
                    .iter()
                    .all(|kind| matches!(kind.as_str(), "op" | "read" | "effect" | "param"));
                (&decl.name.text, &decl.clauses, targets, may_hold_implicit)
            }
            DecoratorDecl::Alias(_) => continue,
        };
        let implicit = clauses.iter().filter_map(|clause| match clause {
            Clause::ImplicitCalls(word, listed) => Some((word, listed)),
            _ => None,
        });
        for (at, (word, listed)) in implicit.enumerate() {
            if at == 0 && !may_hold_implicit {
                let message = format!(
                    "デコレータ {name} に、implicit calls の節は書けない（持てるのは、本体のない decorator fn と、付け先が、どれも op、read fn、effect fn、param のもの）"
                );
                found.push(error(Rule::DecReq26, written.file, word.clone(), message));
            }
            for callee in listed {
                let Some(entry) = target(names, callee, written.namespace, Place::ImplicitCalled)
                else {
                    continue;
                };
                let wanted = match entry.sort {
                    Some(Sort::Read) if entry.implicit => "read",
                    Some(Sort::Effect) if entry.implicit => "effect",
                    _ => continue,
                };
                if targets.iter().all(|kind| kind == wanted) {
                    continue;
                }
                let message = format!(
                    "デコレータ {name} の implicit calls に、implicit {wanted} fn {} は書けない（書けるのは、付け先が {wanted} fn だけのデコレータ）",
                    callee.text
                );
                found.push(error(Rule::DecReq27, written.file, callee.clone(), message));
            }
        }
    }
    found
}
