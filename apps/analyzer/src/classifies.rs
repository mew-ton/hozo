//! classify の宣言の IR（ANALYZER_REQ43）。

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    CaseTyping, Classify, ClassifyCase, ClassifySubject, CoreName, DecidedBy, Decl,
    ExceptionSubject, Literal, NarrowBy, NeverType, OpSubject, RefType, StatesSubject, Type,
    TypeSubject,
};

use crate::ambient::hozo::analyzer::{
    self as tree, ClassifyDecl, OpDecl, Tree, TypeExpr, TypeOrKeyword, TypePrefix, UnionDecl,
    ValueTyping,
};
use crate::built::{
    fqn, lowered, missing, span, state, state_of, target, written, Written, MISSING_TYPE,
};
use crate::generated::Token;
use crate::headed::{Entry, Sort};
use crate::names::Names;
use crate::resolve::{bare, Place};
use crate::unions::{arm_types, union_of};

const MISSING_STATE: &str = "$missing:state";
const MISSING_EXCEPTION: &str = "$missing:exception";

fn classify_of(tree: &Tree) -> Option<&ClassifyDecl> {
    match tree {
        Tree::Classify(decl) => Some(decl),
        _ => None,
    }
}

fn op_of(tree: &Tree) -> Option<&OpDecl> {
    match tree {
        Tree::Op(decl) => Some(decl),
        _ => None,
    }
}

fn stand_in() -> Type {
    Type::Ref(RefType {
        target: MISSING_TYPE.to_string(),
    })
}

/// 代わりを含む型は、どの型とも、等しいとしない。
fn equal(left: &Type, right: &Type) -> bool {
    !missing(left) && !missing(right) && left == right
}

/// 宣言の `name` から、その名前の、先頭の宣言へ。
fn first_named<'a, D>(
    decls: Vec<Written<'a, D>>,
    name: fn(&D) -> &Token,
) -> HashMap<String, Written<'a, D>> {
    let mut first = HashMap::new();
    for written in decls {
        first
            .entry(fqn(written.namespace, &name(written.decl).text))
            .or_insert(written);
    }
    first
}

/// 分類が、対象と、ケースの型を決めるために引く宣言。
struct Subjects<'a> {
    names: &'a Names,
    ops: HashMap<String, Written<'a, OpDecl>>,
    unions: HashMap<String, Written<'a, UnionDecl>>,
    /// state の `name` から、その `type` へ。
    states: HashMap<String, Type>,
    /// アームを持つ union の `name` から、アームの型へ。
    arms: HashMap<String, Vec<Type>>,
}

/// 絞り込み一つと、その対象の型。
struct Typed {
    typing: CaseTyping,
    subject: Type,
    /// `else` と `none` は、書いた型を持たない。
    written: bool,
}

impl<'a> Subjects<'a> {
    fn new(names: &'a Names) -> Subjects<'a> {
        let mut states = HashMap::new();
        for written in written(names, state_of) {
            let built = state(names, &written);
            states.entry(built.name).or_insert(built.type_);
        }
        Subjects {
            names,
            ops: first_named(written(names, op_of), |decl| &decl.name),
            unions: first_named(written(names, union_of), |decl| &decl.name),
            states,
            arms: arm_types(names),
        }
    }

    /// `name` の指す宣言が、アームを持つ union なら、そのアームの型。
    fn arms(&self, name: &str) -> Option<&Vec<Type>> {
        let armed = self.names.index().sort(name) == Some(Sort::Arms);
        self.arms.get(name).filter(|_| armed)
    }

    /// 名前だけの型の式が指す、種類 `sort` の宣言。
    fn pointed(&self, expr: &TypeExpr, namespace: &str, sort: Sort) -> Option<&'a Entry> {
        match &expr.prefix {
            TypePrefix::Named(name) if bare(expr) => {
                target(self.names, name, namespace, Place::Unjudged)
                    .filter(|entry| entry.sort == Some(sort))
            }
            _ => None,
        }
    }

    fn returned(&self, op: &str) -> Type {
        let Some(written) = self.ops.get(op) else {
            return stand_in();
        };
        match written
            .decl
            .type_
            .as_ref()
            .and_then(|type_| type_.returns.as_ref())
        {
            Some(TypeOrKeyword::Typed(expr)) => lowered(
                self.names,
                expr,
                written.namespace,
                Place::Type,
                MISSING_TYPE,
            ),
            _ => stand_in(),
        }
    }

    /// 型の式が、名前だけで指す state の `name` と、その `type`。
    fn stated(&self, expr: &TypeExpr, namespace: &str) -> (String, Type) {
        let found = self
            .pointed(expr, namespace, Sort::State)
            .and_then(|entry| {
                let name = fqn(&entry.namespace, &entry.name.text);
                let type_ = self.states.get(&name)?.clone();
                Some((name, type_))
            });
        found.unwrap_or_else(|| (MISSING_STATE.to_string(), stand_in()))
    }

    /// 対象と、対象の型。
    fn subject(&self, written: &tree::ClassifySubject, namespace: &str) -> (ClassifySubject, Type) {
        let exprs = match written {
            tree::ClassifySubject::Never(_) => {
                let never = Type::Never(NeverType {});
                return (
                    ClassifySubject::Type(TypeSubject { type_: never }),
                    stand_in(),
                );
            }
            tree::ClassifySubject::AnyException(_) => {
                return (ClassifySubject::Exception(ExceptionSubject {}), stand_in());
            }
            tree::ClassifySubject::Types(exprs) => exprs,
        };
        if let [expr] = exprs.as_slice() {
            if let Some(entry) = self.pointed(expr, namespace, Sort::Op) {
                let op = fqn(&entry.namespace, &entry.name.text);
                let type_ = self.returned(&op);
                let subject = OpSubject {
                    op,
                    type_: type_.clone(),
                };
                return (ClassifySubject::Op(subject), type_);
            }
            if self.pointed(expr, namespace, Sort::State).is_none() {
                let type_ = lowered(self.names, expr, namespace, Place::Type, MISSING_TYPE);
                let subject = TypeSubject {
                    type_: type_.clone(),
                };
                return (ClassifySubject::Type(subject), type_);
            }
        }
        let states = exprs
            .iter()
            .map(|expr| self.stated(expr, namespace).0)
            .collect();
        (
            ClassifySubject::States(StatesSubject { states }),
            stand_in(),
        )
    }

    /// 名前が指す例外。名前だけの union は、メンバーを辿る。
    fn thrown(
        &self,
        name: &Token,
        namespace: &str,
        seen: &mut HashSet<String>,
    ) -> Option<Vec<String>> {
        let entry = target(self.names, name, namespace, Place::Unjudged)?;
        let pointed = fqn(&entry.namespace, &entry.name.text);
        match entry.sort? {
            Sort::Exception => Some(vec![pointed]),
            Sort::Names => {
                let mut found = Vec::new();
                if !seen.insert(pointed.clone()) {
                    return Some(found);
                }
                let union = self.unions.get(&pointed)?;
                for member in &union.decl.members {
                    found.extend(
                        self.thrown(&member.name, union.namespace, seen)
                            .unwrap_or_default(),
                    );
                }
                Some(found)
            }
            _ => None,
        }
    }

    fn narrowed(&self, subject: &Type, to: &Type) -> NarrowBy {
        if matches!(subject, Type::Optional(inner) if equal(&inner.of, to)) {
            return NarrowBy::Presence;
        }
        if let Type::Ref(named) = subject {
            let arms = self.arms(&named.target);
            if arms.is_some_and(|arms| arms.iter().any(|arm| equal(arm, to))) {
                return NarrowBy::Variant;
            }
        }
        let present = match subject {
            Type::Optional(inner) => &inner.of,
            other => other,
        };
        let boolean = matches!(present, Type::Core(core) if core.name == CoreName::Boolean);
        let flag =
            matches!(to, Type::Literal(literal) if matches!(literal.literal, Literal::Boolean(_)));
        if boolean && flag {
            return NarrowBy::Literal;
        }
        NarrowBy::Predicate
    }

    fn typed(
        &self,
        written: &Written<'_, ClassifyDecl>,
        stated: bool,
        subject: &Type,
        typing: &ValueTyping,
    ) -> Typed {
        let (state, subject) = if stated {
            let (state, type_) = self.stated(&typing.subject, written.namespace);
            (Some(state), type_)
        } else {
            (None, subject.clone())
        };
        let (by, type_, typed) = match &typing.type_ {
            TypeOrKeyword::Keyword(word) if word.text == "none" => {
                (NarrowBy::None, subject.clone(), false)
            }
            TypeOrKeyword::Keyword(_) => (NarrowBy::Else, subject.clone(), false),
            TypeOrKeyword::Typed(expr) => {
                let to = lowered(
                    self.names,
                    expr,
                    written.namespace,
                    Place::Type,
                    MISSING_TYPE,
                );
                (self.narrowed(&subject, &to), to, true)
            }
        };
        Typed {
            typing: CaseTyping {
                state,
                type_,
                by,
                span: span(written.file, &typing.range.start, &typing.range.end),
            },
            subject,
            written: typed,
        }
    }

    /// `as else` と `as none` の型: 残りのアームが、ちょうど一つなら、そのアームの型。
    fn rest(&self, typed: &Typed, all: &[&Typed]) -> Option<Type> {
        let Type::Ref(named) = &typed.subject else {
            return None;
        };
        let mut left = self.arms(&named.target)?.iter().filter(|arm| {
            !all.iter().any(|other| {
                other.typing.by == NarrowBy::Variant
                    && other.typing.state == typed.typing.state
                    && equal(&other.typing.type_, arm)
            })
        });
        let only = left.next()?;
        left.next().is_none().then(|| only.clone())
    }

    fn classify(&self, written: &Written<'_, ClassifyDecl>) -> Classify {
        let decl = written.decl;
        let (subject, subject_type) = self.subject(&decl.subject, written.namespace);
        let stated = matches!(subject, ClassifySubject::States(_));
        let excepted = matches!(subject, ClassifySubject::Exception(_));
        let mut cases: Vec<Vec<Typed>> = decl
            .cases
            .iter()
            .map(|case| {
                case.typings
                    .iter()
                    .filter_map(|typing| match typing {
                        tree::CaseTyping::Value(typing) => {
                            Some(self.typed(written, stated, &subject_type, typing))
                        }
                        tree::CaseTyping::Exception(_) => None,
                    })
                    .collect()
            })
            .collect();
        let rests: Vec<Vec<Option<Type>>> = {
            let all: Vec<&Typed> = cases.iter().flatten().collect();
            cases
                .iter()
                .map(|typings| {
                    typings
                        .iter()
                        .map(|typed| (!typed.written).then(|| self.rest(typed, &all)).flatten())
                        .collect()
                })
                .collect()
        };
        for (typings, rests) in cases.iter_mut().zip(rests) {
            for (typed, rest) in typings.iter_mut().zip(rests) {
                if let Some(rest) = rest {
                    typed.typing.type_ = rest;
                }
            }
        }
        let decided_by = match &decl.subject {
            tree::ClassifySubject::Never(_) => DecidedBy::None,
            tree::ClassifySubject::AnyException(_) => DecidedBy::Type,
            tree::ClassifySubject::Types(_) => {
                let single = match &subject {
                    ClassifySubject::States(states) => states.states.len() == 1,
                    _ => true,
                };
                let typed = cases.iter().all(|typings| {
                    !typings.is_empty()
                        && typings
                            .iter()
                            .all(|typed| typed.typing.by != NarrowBy::Predicate)
                });
                let distinct = cases.iter().enumerate().all(|(at, typings)| {
                    typings.iter().filter(|typed| typed.written).all(|typed| {
                        !cases[at + 1..]
                            .iter()
                            .flatten()
                            .filter(|other| other.written)
                            .any(|other| equal(&typed.typing.type_, &other.typing.type_))
                    })
                });
                if single && typed && distinct {
                    DecidedBy::Type
                } else {
                    DecidedBy::Predicate
                }
            }
        };
        let absent = decl
            .cases
            .iter()
            .zip(&cases)
            .find(|(_, typings)| {
                typings
                    .iter()
                    .any(|typed| typed.typing.by == NarrowBy::None)
            })
            .map(|(case, _)| case.name.text.clone());
        let cases = decl
            .cases
            .iter()
            .zip(cases)
            .map(|(case, typings)| {
                let start = match case.modifiers.decorators.first() {
                    Some(decorator) => &decorator.range.start,
                    None => &case.name.range.start,
                };
                let exceptions = excepted.then(|| {
                    case.typings
                        .iter()
                        .filter_map(|typing| match typing {
                            tree::CaseTyping::Exception(typing) => Some(&typing.exceptions),
                            tree::CaseTyping::Value(_) => None,
                        })
                        .flatten()
                        .flat_map(|name| {
                            self.thrown(name, written.namespace, &mut HashSet::new())
                                .unwrap_or_else(|| vec![MISSING_EXCEPTION.to_string()])
                        })
                        .collect()
                });
                let rest = excepted.then(|| {
                    case.typings.iter().any(|typing| {
                        matches!(typing, tree::CaseTyping::Exception(typing) if typing.rest.is_some())
                    })
                });
                ClassifyCase {
                    name: case.name.text.clone(),
                    description: None,
                    decorators: Vec::new(),
                    as_: typings.into_iter().map(|typed| typed.typing).collect(),
                    exceptions,
                    rest,
                    span: span(written.file, start, &case.range.end),
                }
            })
            .collect();
        Classify {
            name: fqn(written.namespace, &decl.name.text),
            description: None,
            decorators: Vec::new(),
            span: span(written.file, written.start, &decl.range.end),
            project: None,
            exported: decl.modifiers.exported.is_some(),
            subject,
            cases,
            decided_by,
            absent,
        }
    }
}

/// classify の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let subjects = Subjects::new(names);
    written(names, classify_of)
        .iter()
        .map(|written| {
            let classify = subjects.classify(written);
            (written.order, written.namespace, Decl::Classify(classify))
        })
        .collect()
}
