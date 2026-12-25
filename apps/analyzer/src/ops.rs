//! op の宣言の IR（ANALYZER_REQ58）。

use hozo_ir::generated::{
    Callee, Carried, Decl, DirectEffect, DirectRead, EffectCallee, EffectRef, Inferred,
    NamedEffect, NamedRead, NeverType, Op, OpCallee, ReadCallee, ReadRef, Relation, RelationKind,
    Signature, ThrowsClause, Type,
};

use crate::ambient::hozo::analyzer::{Clause, OpDecl, Tree, TypeOrKeyword};
use crate::applied::{applied, owned};
use crate::built::{fqn, lowered, op_param, span, target, written, MISSING_TYPE};
use crate::docs::described;
use crate::effects::operated;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::Sort;
use crate::literal::unquoted;
use crate::message::error;
use crate::names::Names;
use crate::resolve::Place;
use crate::unions::{Opened, MISSING_EFFECT};

const MISSING_READ: &str = "$missing:read";
pub(crate) const MISSING_FN: &str = "$missing:fn";

pub(crate) fn op_of(tree: &Tree) -> Option<&OpDecl> {
    match tree {
        Tree::Op(decl) => Some(decl),
        _ => None,
    }
}

/// 節に書いた名前を、IR の要素にする。
pub(crate) struct Clauses<'a> {
    pub(crate) names: &'a Names,
    pub(crate) opened: &'a Opened<'a>,
    pub(crate) namespace: &'a str,
}

impl Clauses<'_> {
    /// 名前の指す宣言の、種類と `name`。
    pub(crate) fn pointed(&self, name: &Token) -> Option<(Sort, String)> {
        let entry = target(self.names, name, self.namespace, Place::Unjudged)?;
        Some((entry.sort?, fqn(&entry.namespace, &entry.name.text)))
    }

    pub(crate) fn read(&self, name: &Token) -> ReadRef {
        match self.pointed(name) {
            Some((Sort::Read, read)) => ReadRef::Named(NamedRead { read }),
            Some((Sort::State, state)) => ReadRef::Direct(DirectRead { state }),
            _ => ReadRef::Named(NamedRead {
                read: MISSING_READ.to_string(),
            }),
        }
    }

    pub(crate) fn effects(&self, name: &Token) -> Vec<EffectRef> {
        let named = |effect: String| EffectRef::Named(NamedEffect { effect });
        match self.pointed(name) {
            Some((Sort::Effect, effect)) => return vec![named(effect)],
            Some((Sort::Names, union)) => {
                return self.opened.effects(&union).into_iter().map(named).collect()
            }
            _ => {}
        }
        match self.direct(name) {
            Some(direct) => vec![direct],
            None => vec![named(MISSING_EFFECT.to_string())],
        }
    }

    /// state の操作の名前（`rows.post`）が指す、組み込みの効果。
    fn direct(&self, name: &Token) -> Option<EffectRef> {
        let (state, operation) = operated(name);
        let state = target(self.names, &state, self.namespace, Place::State)?;
        Some(EffectRef::Direct(DirectEffect {
            state: fqn(&state.namespace, &state.name.text),
            operation: operation?,
        }))
    }

    pub(crate) fn callee(&self, name: &Token) -> Callee {
        match self.pointed(name) {
            Some((Sort::Op, op)) => Callee::Op(OpCallee { op }),
            Some((Sort::Read, read)) => Callee::Read(ReadCallee { read }),
            Some((Sort::Effect, effect)) => Callee::Effect(EffectCallee {
                effect: EffectRef::Named(NamedEffect { effect }),
            }),
            _ => match self.direct(name) {
                Some(effect) => Callee::Effect(EffectCallee { effect }),
                None => Callee::Op(OpCallee {
                    op: MISSING_FN.to_string(),
                }),
            },
        }
    }

    fn throws(&self, clause: &crate::ambient::hozo::analyzer::ThrowsClause) -> ThrowsClause {
        let exceptions = clause.exceptions.iter();
        ThrowsClause {
            exceptions: exceptions
                .flat_map(|name| self.opened.exceptions(name, self.namespace))
                .collect(),
            relations: relations(clause),
        }
    }
}

pub(crate) fn relations(clause: &crate::ambient::hozo::analyzer::ThrowsClause) -> Vec<Relation> {
    clause
        .relations
        .iter()
        .map(|word| Relation {
            kind: match word.text.as_str() {
                "prevents" => RelationKind::Prevents,
                _ => RelationKind::Keeps,
            },
        })
        .collect()
}

pub(crate) fn once<T: PartialEq>(found: &mut Vec<T>, each: T) {
    if !found.contains(&each) {
        found.push(each);
    }
}

/// op の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let mut found = Vec::new();
    let opened = Opened::new(names);
    for written in written(names, op_of) {
        let decl = written.decl;
        let clauses = Clauses {
            names,
            opened: &opened,
            namespace: written.namespace,
        };
        let type_ = decl.type_.as_ref();
        let returns = match type_.and_then(|type_| type_.returns.as_ref()) {
            Some(TypeOrKeyword::Typed(expr)) => Some(lowered(
                names,
                expr,
                written.namespace,
                Place::Type,
                MISSING_TYPE,
            )),
            Some(TypeOrKeyword::Keyword(word)) if word.text == "never" => {
                Some(Type::Never(NeverType {}))
            }
            Some(TypeOrKeyword::Keyword(_)) | None => None,
        };
        let (mut reads, mut effects, mut calls, mut throws) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for clause in type_.into_iter().flat_map(|type_| &type_.clauses) {
            match clause {
                Clause::Reads(listed) => listed
                    .iter()
                    .for_each(|name| once(&mut reads, clauses.read(name))),
                Clause::Effects(listed) => {
                    effects.extend(listed.iter().flat_map(|name| clauses.effects(name)))
                }
                Clause::Calls(listed) => listed
                    .iter()
                    .for_each(|name| once(&mut calls, clauses.callee(name))),
                Clause::Throws(clause) => throws.push(clauses.throws(clause)),
                // op の節には、ない
                Clause::Catches(_) | Clause::ImplicitCalls(..) => {}
            }
        }
        let place = (written.file, written.namespace);
        let own = owned(&decl.params);
        let op = Op {
            uses: Vec::new(),
            name: fqn(written.namespace, &decl.name.text),
            description: described(names, written.namespace, &decl.modifiers),
            decorators: applied(names, place, "op", &own, &decl.modifiers),
            span: span(written.file, written.start, &decl.range.end),
            project: None,
            exported: decl.modifiers.exported.is_some(),
            implicit: decl.implicit.is_some(),
            extern_: decl.location.as_ref().map(|at| unquoted(&at.text)),
            params: decl
                .params
                .iter()
                .map(|each| op_param(names, place, &own, each))
                .collect(),
            returns,
            effects,
            reads,
            calls,
            carried: Carried {
                reads: Vec::new(),
                effects: Vec::new(),
                calls: Vec::new(),
            },
            throws,
            body: None,
            inferred: Inferred {
                effects: Vec::new(),
                reads: Vec::new(),
            },
            own: unsigned(),
            signature: unsigned(),
        };
        found.push((written.order, written.namespace, Decl::Op(op)));
    }
    found
}

/// ANALYZER_REQ96
pub(crate) fn valid_op_clauses(names: &Names) -> Vec<ParseError> {
    let mut found = Vec::new();
    for written in written(names, op_of) {
        let decl = written.decl;
        let clauses = || decl.type_.iter().flat_map(|type_| &type_.clauses);
        let mut called = clauses().filter_map(|clause| match clause {
            Clause::Calls(listed) => listed.first(),
            _ => None,
        });
        let first = called.next();
        if decl.body.is_some() {
            if let Some(at) = first {
                let message = format!(
                    "op {} は、calls の節と、本体を、両方は持てない",
                    decl.name.text
                );
                found.push((
                    written.order,
                    error(Rule::WireReq19, written.file, at.clone(), message),
                ));
            }
            continue;
        }
        if first.is_some() || decl.location.is_some() {
            continue;
        }
        for clause in clauses() {
            let (word, at) = match clause {
                Clause::Reads(listed) => ("reads", listed.first()),
                Clause::Effects(listed) => ("effects", listed.first()),
                _ => continue,
            };
            if let Some(at) = at {
                let message = format!(
                    "本体も calls の節も持たない op {} は、{word} の節を書けない",
                    decl.name.text
                );
                found.push((
                    written.order,
                    error(Rule::StateReq5, written.file, at.clone(), message),
                ));
            }
        }
    }
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, each)| each).collect()
}

/// 計算の前の、空の `Signature`。
fn unsigned() -> Signature {
    Signature {
        exceptions: Vec::new(),
        effects: Vec::new(),
        relations: Vec::new(),
        success_effects: Vec::new(),
        reads: Vec::new(),
        pure: false,
    }
}
