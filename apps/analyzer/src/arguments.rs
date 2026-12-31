//! デコレータの適用の引数の、数と名前の誤り（ANALYZER_REQ87）と、値の型の誤り（ANALYZER_REQ83）。

mod applications;
mod untyped;

use std::collections::HashMap;

use hozo_common::generated::Range;
use hozo_ir::generated::{
    AnyOf, ArgValue, Atom, CoreName, Decl, Decorator, DurationLiteral, EffectTarget, ListAtom,
    ListItem, Literal, LiteralAtom, NameAtom, OpParam, Param, ParamType, RecordAtom, RecordField,
    Type,
};
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree};
use crate::applied::{classified, sites, wraps, Classified, Site};
use crate::bodies::{bare, firsts, missing_type, optional, seen, Body, Position, Put, Subset};
use crate::built::{literal, missing};
use crate::generated::{ParseError, Rule, Token};
use crate::lexeme::{duration_nanos, lexeme, Lexeme};
use crate::message::{error, shown};
use crate::names::Names;
use crate::unions::member_targets;

use applications::*;
use untyped::*;

/// ANALYZER_REQ87
pub(crate) fn miscounted_applications(
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Vec<ParseError> {
    let mut mistakes = Vec::new();
    applications(names, decls, &mut |site, applied, declared, fixing| {
        let rule = if fixing {
            Rule::DecReq12
        } else {
            Rule::DecReq11
        };
        let name = &applied.name;
        let found = match (&declared.alias, fixing) {
            (None, _) => miscounted(applied, &declared.params),
            (Some(_), true) => {
                let message = format!("元の {} も、名前付きデコレータ", shown(name));
                vec![(name.clone(), message)]
            }
            (Some(_), false) => {
                let message = format!(
                    "名前付きデコレータ {} は、引数を固定しているので、引数を渡せない",
                    shown(name)
                );
                span(&applied.args)
                    .map(|at| (at, message))
                    .into_iter()
                    .collect()
            }
        };
        let found = found.into_iter();
        mistakes.extend(found.map(|(at, message)| error(rule, site.file, at, message)));
    });
    mistakes
}

/// ANALYZER_REQ88
pub(crate) fn misdirected_applications(
    subset: Subset<'_>,
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Result<Vec<ParseError>, Error> {
    let mut pointed = Pointed {
        members: HashMap::new(),
        effects: HashMap::new(),
        classifies: HashMap::new(),
        ambients: HashMap::new(),
        subset,
    };
    for (name, members) in member_targets(names) {
        let targets = members.into_iter().map(|(target, _)| target).collect();
        pointed.members.insert(name, targets);
    }
    for (_, _, decl) in decls {
        match decl {
            Decl::Effect(effect) => {
                pointed
                    .effects
                    .entry(&effect.name)
                    .or_insert(&effect.target);
            }
            Decl::Classify(classify) => {
                let of = Classified::new(classify);
                pointed.classifies.entry(&classify.name).or_insert(of);
            }
            Decl::Ambient(ambient) => {
                pointed
                    .ambients
                    .entry(&ambient.name)
                    .or_insert(&ambient.type_);
            }
            _ => {}
        }
    }
    let mut mistakes = Vec::new();
    let mut failed = None;
    applications(names, decls, &mut |site, applied, declared, _| {
        for (arg, param) in received(&applied.args, &declared.params) {
            let tree::ArgValue::Terms(terms) = &arg.value else {
                continue;
            };
            for term in terms {
                let refused = match pointed.refused(&site.reference(term), param) {
                    Ok(refused) => refused,
                    Err(error) => {
                        failed.get_or_insert(error);
                        None
                    }
                };
                if let Some(reason) = refused {
                    let message = format!(
                        "{} は、引数 `{}` に渡せない: {reason}",
                        shown(term),
                        param.name
                    );
                    mistakes.push(error(Rule::DecReq7, site.file, term.clone(), message));
                }
            }
        }
    });
    match failed {
        Some(error) => Err(error),
        None => Ok(mistakes),
    }
}

/// ANALYZER_REQ83
pub(crate) fn wrongly_applied(
    subset: Subset<'_>,
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Result<Vec<ParseError>, Error> {
    let seen = seen(decls);
    let firsts = firsts(decls);
    let decorators = decorators(decls);
    let taking = taking(decls);
    let classified = classified(decls);
    let mut mistakes = Vec::new();
    for (order, (file, placed)) in names.trees().enumerate() {
        let namespace = placed.namespace.as_str();
        let params = taking.get(&order).copied().unwrap_or_default();
        let own: Vec<String> = params.iter().map(|param| param.name.clone()).collect();
        let typed = params
            .iter()
            .map(|param| (param.name.clone(), Some(param.type_.clone())));
        let place = (file, namespace);
        let checked = Checked {
            body: Body::new(names, &seen, place, &firsts, subset, typed.collect()),
            own: std::cell::Cell::new(&own),
            firsts: &firsts,
        };
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        let site = |kind, call| Site {
            names,
            file,
            namespace,
            kind,
            own: if kind == "call" { &[] } else { &own },
            of: of.filter(|_| kind == "case"),
            wraps: wraps(names, namespace, &placed.tree, call),
        };
        for (kind, _, written, call) in sites(&placed.tree) {
            checked.own.set(if kind == "call" { &[] } else { &own });
            for decorator in written {
                let declared = site(kind, call)
                    .hit(&decorator.name)
                    .and_then(|(name, at)| decorators.get(name.as_str())?.get(at).copied());
                if let Some(declared) = declared {
                    checked.arguments(&decorator.args, &declared.params);
                }
            }
        }
        if let Tree::Decorator(DecoratorDecl::Alias(alias)) = &placed.tree {
            checked.own.set(&own);
            let origin = site("decorator", None).origin(&alias.target.name);
            let declared = origin.and_then(|name| decorators.get(name.as_str())?.first().copied());
            if let Some(declared) = declared {
                checked.arguments(&alias.target.args, &declared.params);
            }
        }
        mistakes.append(&mut checked.body.finished()?);
    }
    Ok(mistakes)
}
