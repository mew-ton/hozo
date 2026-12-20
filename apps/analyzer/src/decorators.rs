//! デコレータの宣言の IR（ANALYZER_REQ59）と、`bind` の IR（ANALYZER_REQ60）。

use hozo_ir::generated::{
    AnyOf, AnyParam, Bind, BindTarget, CaseKind, CatchMode, CatchesClause, Decl, Decorator,
    DecoratorAlias, DecoratorTarget, DirectRead, EffectOn, EffectRef, NamedEffect, NeverType,
    Param, ParamType, ReadRef, ThrowsClause, Type, TypeParam,
};

use crate::ambient::hozo::analyzer::{
    self as tree, BindDecl, Clause, DecoratorDecl, DecoratorParam, KindRef, Tree, TypeOrKeyword,
};
use crate::applied::{applied, Site as Applying};
use crate::built::{fqn, lowered, span, target, written, Written, MISSING_STATE, MISSING_TYPE};
use crate::docs::described;
use crate::effects::operated;
use crate::generated::Token;
use crate::headed::Sort;
use crate::lexeme::elements;
use crate::names::Names;
use crate::ops::{once, relations, Clauses};
use crate::resolve::{bare, Place};
use crate::unions::{Opened, MISSING_EFFECT};

pub(crate) const MISSING_DECORATOR: &str = "$missing:decorator";

fn decorator_of(tree: &Tree) -> Option<&DecoratorDecl> {
    match tree {
        Tree::Decorator(decl) => Some(decl),
        _ => None,
    }
}

fn bind_of(tree: &Tree) -> Option<&BindDecl> {
    match tree {
        Tree::Bind(decl) => Some(decl),
        _ => None,
    }
}

/// 宣言一つの、名前を読む所。
struct Site<'a> {
    names: &'a Names,
    clauses: Clauses<'a>,
    /// 節の名前の、最初の要素になる、引数の名前。
    own: Vec<String>,
}

impl Site<'_> {
    fn namespace(&self) -> &str {
        self.clauses.namespace
    }

    fn case_kind(&self, kind: &tree::CaseKind) -> CaseKind {
        let (classify, subject) = match &kind.subject {
            None => (None, None),
            Some(TypeOrKeyword::Keyword(word)) if word.text == "never" => {
                (None, Some(Type::Never(NeverType {})))
            }
            Some(TypeOrKeyword::Keyword(_)) => (None, None),
            Some(TypeOrKeyword::Typed(expr)) => {
                let classify = match &expr.prefix {
                    tree::TypePrefix::Named(name) if bare(expr) => {
                        match self.clauses.pointed(name) {
                            Some((Sort::Classify | Sort::States, classify)) => Some(classify),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let subject = classify.is_none().then(|| {
                    lowered(
                        self.names,
                        expr,
                        self.namespace(),
                        Place::Type,
                        MISSING_TYPE,
                    )
                });
                (classify, subject)
            }
        };
        CaseKind { classify, subject }
    }

    fn param(&self, param: &DecoratorParam, rest: bool) -> Param {
        let (type_, optional) = match &param.type_ {
            tree::ParamType::Any(any) => {
                let (of, case) = match &any.kind {
                    KindRef::Case(kind) => (AnyOf::Case, Some(self.case_kind(kind))),
                    KindRef::Word(word) | KindRef::Function(word, _) => {
                        let of = match word.text.as_str() {
                            "exception" => AnyOf::Exception,
                            "effect" => AnyOf::Effect,
                            "state" => AnyOf::State,
                            "op" => AnyOf::Op,
                            "model" => AnyOf::Model,
                            // 文法が、ほかの語を、通さない
                            _ => AnyOf::Variant,
                        };
                        (of, None)
                    }
                };
                // `on` は、効果の引数の制約
                let on = any.on.as_ref().filter(|_| of == AnyOf::Effect).map(|at| {
                    let (state, operation) = operated(at);
                    EffectOn {
                        state: match target(self.names, &state, self.namespace(), Place::State) {
                            Some(state) => fqn(&state.namespace, &state.name.text),
                            None => MISSING_STATE.to_string(),
                        },
                        // 文法が、最後の要素を、操作に限る
                        operation: operation.unwrap_or(hozo_ir::generated::Operation::Delete),
                    }
                });
                let type_ = ParamType::Any(AnyParam { of, on, case });
                (type_, any.optional.is_some())
            }
            tree::ParamType::Types(exprs) => {
                let mut optional = false;
                let types = exprs
                    .iter()
                    .map(|expr| {
                        let place = Place::ParamType;
                        match lowered(self.names, expr, self.namespace(), place, MISSING_TYPE) {
                            Type::Optional(inner) => {
                                optional = true;
                                inner.of
                            }
                            other => other,
                        }
                    })
                    .collect();
                (ParamType::Type(TypeParam { types }), optional)
            }
        };
        Param {
            name: param.name.text.clone(),
            type_,
            optional: optional && !rest,
            rest,
        }
    }

    /// 最初の要素が、引数の名前なら、`$param:` の綴り。
    fn own(&self, name: &Token) -> Option<String> {
        let first = elements(&name.text).next()?;
        let own = self.own.iter().any(|own| own == first);
        own.then(|| format!("$param:{first}"))
    }

    fn exceptions(&self, listed: &[Token]) -> Vec<String> {
        let opened = self.clauses.opened;
        let each = listed.iter().flat_map(|name| match self.own(name) {
            Some(own) => vec![own],
            None => opened.exceptions(name, self.namespace()),
        });
        each.collect()
    }

    fn catches(&self, clause: &tree::CatchesClause) -> CatchesClause {
        let halts = clause.target.as_ref().map(|name| {
            let effect = || match self.clauses.pointed(name) {
                Some((Sort::Effect, effect)) => effect,
                _ => MISSING_EFFECT.to_string(),
            };
            self.own(name).unwrap_or_else(effect)
        });
        CatchesClause {
            exceptions: self.exceptions(&clause.exceptions),
            mode: match clause.handling.text.as_str() {
                "recovers" => CatchMode::Recovers,
                "halts" => CatchMode::Halts,
                _ => CatchMode::Ignores,
            },
            halts,
        }
    }

    fn params(&self, params: &[DecoratorParam], rest: Option<&DecoratorParam>) -> Vec<Param> {
        let listed = params.iter().map(|param| self.param(param, false));
        listed
            .chain(rest.map(|param| self.param(param, true)))
            .collect()
    }
}

/// 節の並びから組む項目。
#[derive(Default)]
struct Carried {
    throws: Vec<ThrowsClause>,
    outer_throws: Vec<ThrowsClause>,
    catches: Vec<CatchesClause>,
    reads: Vec<ReadRef>,
    effects: Vec<EffectRef>,
    implicit_calls: Vec<hozo_ir::generated::Callee>,
}

fn carried(site: &Site<'_>, clauses: &[Clause]) -> Carried {
    let mut found = Carried::default();
    for clause in clauses {
        match clause {
            Clause::Throws(clause) => {
                let throws = ThrowsClause {
                    exceptions: site.exceptions(&clause.exceptions),
                    relations: relations(clause),
                };
                match clause.outer {
                    Some(_) => found.outer_throws.push(throws),
                    None => found.throws.push(throws),
                }
            }
            Clause::Catches(clause) => found.catches.push(site.catches(clause)),
            Clause::Reads(listed) => listed.iter().for_each(|name| {
                let read = match site.own(name) {
                    Some(state) => ReadRef::Direct(DirectRead { state }),
                    None => site.clauses.read(name),
                };
                once(&mut found.reads, read);
            }),
            Clause::Effects(listed) => {
                found
                    .effects
                    .extend(listed.iter().flat_map(|name| match site.own(name) {
                        Some(effect) => vec![EffectRef::Named(NamedEffect { effect })],
                        None => site.clauses.effects(name),
                    }))
            }
            Clause::ImplicitCalls(listed) => listed
                .iter()
                .for_each(|name| once(&mut found.implicit_calls, site.clauses.callee(name))),
            // デコレータの節には、ない
            Clause::Calls(_) => {}
        }
    }
    found
}

fn decorator_target(word: &str) -> DecoratorTarget {
    match word {
        "op" => DecoratorTarget::Op,
        "field" => DecoratorTarget::Field,
        "state" => DecoratorTarget::State,
        "exception" => DecoratorTarget::Exception,
        "scalar" => DecoratorTarget::Scalar,
        "model" => DecoratorTarget::Model,
        "union" => DecoratorTarget::Union,
        "effect" => DecoratorTarget::Effect,
        "read" => DecoratorTarget::Read,
        "param" => DecoratorTarget::Param,
        "classify" => DecoratorTarget::Classify,
        // 文法が、ほかの語を、通さない
        _ => DecoratorTarget::Decorator,
    }
}

fn decorator(
    names: &Names,
    opened: &Opened<'_>,
    written: &Written<'_, DecoratorDecl>,
) -> Decorator {
    let site = |own: Vec<String>| Site {
        names,
        clauses: Clauses {
            names,
            opened,
            namespace: written.namespace,
        },
        own,
    };
    let own = |params: &[DecoratorParam], rest: Option<&DecoratorParam>| -> Vec<String> {
        let listed = params.iter().chain(rest);
        listed.map(|param| param.name.text.clone()).collect()
    };
    let (name, modifiers, end) = match written.decl {
        DecoratorDecl::Fn(decl) => (&decl.name, &decl.modifiers, &decl.range.end),
        DecoratorDecl::For(decl) => (&decl.name, &decl.modifiers, &decl.range.end),
        DecoratorDecl::Alias(decl) => (&decl.name, &decl.modifiers, &decl.range.end),
    };
    let place = (written.file, written.namespace);
    let mut found = Decorator {
        name: fqn(written.namespace, &name.text),
        description: described(names, written.namespace, modifiers),
        decorators: applied(names, place, "decorator", &[], modifiers),
        span: span(written.file, written.start, end),
        project: None,
        exported: modifiers.exported.is_some(),
        params: Vec::new(),
        fn_: false,
        targets: Vec::new(),
        case_targets: Vec::new(),
        entry: false,
        hint: false,
        repeatable: false,
        fakeable: false,
        throws: Vec::new(),
        outer_throws: Vec::new(),
        catches: Vec::new(),
        reads: Vec::new(),
        effects: Vec::new(),
        implicit_calls: Vec::new(),
        body: None,
        alias: None,
    };
    let (marks, params, rest, clauses) = match written.decl {
        DecoratorDecl::Alias(decl) => {
            let site = site(Vec::new());
            let target = match site.clauses.pointed(&decl.target.name) {
                Some((Sort::Decorator, target)) => target,
                _ => MISSING_DECORATOR.to_string(),
            };
            found.alias = Some(DecoratorAlias {
                target,
                args: Applying {
                    names,
                    file: written.file,
                    namespace: written.namespace,
                    kind: "decorator",
                    own: &[],
                }
                .alias_args(&decl.target),
            });
            return found;
        }
        DecoratorDecl::Fn(decl) => {
            found.fn_ = true;
            found.targets = vec![DecoratorTarget::Op];
            (&decl.marks, &decl.params, decl.rest.as_ref(), &decl.clauses)
        }
        DecoratorDecl::For(decl) => {
            let site = site(Vec::new());
            for target in &decl.targets {
                found.targets.push(match target {
                    KindRef::Word(word) | KindRef::Function(word, _) => {
                        decorator_target(&word.text)
                    }
                    KindRef::Case(kind) => {
                        found.case_targets.push(site.case_kind(kind));
                        DecoratorTarget::Case
                    }
                });
            }
            (&decl.marks, &decl.params, decl.rest.as_ref(), &decl.clauses)
        }
    };
    let own = own(params, rest);
    let site = site(own);
    let marked = |mark: &str| marks.iter().any(|each| each.text == mark);
    found.entry = marked("entry");
    found.hint = marked("hint");
    found.repeatable = marked("repeatable");
    found.fakeable = marked("fakeable");
    found.params = site.params(params, rest);
    let carried = carried(&site, clauses);
    found.throws = carried.throws;
    found.outer_throws = carried.outer_throws;
    found.catches = carried.catches;
    found.reads = carried.reads;
    found.effects = carried.effects;
    found.implicit_calls = carried.implicit_calls;
    found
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

/// ANALYZER_REQ60
pub(crate) fn binds(names: &Names) -> Vec<Bind> {
    let mut found = written(names, bind_of);
    found.sort_by_key(|written| written.order);
    found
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
