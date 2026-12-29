//! classify の宣言の IR（ANALYZER_REQ43）と、対象と、ケースの判定（ANALYZER_REQ44〜ANALYZER_REQ48、ANALYZER_REQ50、ANALYZER_REQ51）。

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    CaseTyping, Classify, ClassifyCase, ClassifySubject, CoreName, DecidedBy, Decl,
    ExceptionSubject, Literal, NarrowBy, NeverType, OpSubject, RefType, StatesSubject, Type,
    TypeSubject,
};

use crate::ambient::hozo::analyzer::{
    self as tree, ClassifyDecl, OpDecl, Tree, TypeExpr, TypeOrKeyword, TypePrefix, ValueTyping,
};
use crate::applied::{applied, applied_to_case, Classified};
use crate::built::{
    first_token, fqn, lowered, missing, ordered, same, span, state, state_of, target, written,
    Written, MISSING_STATE, MISSING_TYPE,
};
use crate::docs::described;
use crate::generated::{ParseError, Rule, Token, ValidCaseTypesCalls};
use crate::headed::{Entry, Sort};
use crate::message::error;
use crate::names::Names;
use crate::ops::op_of;
use crate::resolve::{bare, Lookup, Place};
use crate::unions::{arm_types, Opened, MISSING_EXCEPTION};
use hozo_common::generated::Range;
use hozo_runtime::Error;

fn classify_of(tree: &Tree) -> Option<&ClassifyDecl> {
    match tree {
        Tree::Classify(decl) => Some(decl),
        _ => None,
    }
}

fn stand_in() -> Type {
    Type::Ref(RefType {
        target: MISSING_TYPE.to_string(),
    })
}

/// 代わりを含む型は、どの型とも、等しいとしない。
pub(crate) fn equal(left: &Type, right: &Type) -> bool {
    !missing(left) && !missing(right) && same(left, right)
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
    opened: Opened<'a>,
    /// state の `name` から、その `type` へ。
    states: HashMap<String, Type>,
    /// union の `name` から、アームの型へ。名前だけの union は、空。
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
            opened: Opened::new(names),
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

    /// `fn` の宣言 `op` の、戻り値の型の式。`void` と `never` は、型の式でない。
    fn value(&self, op: &str) -> Option<(&Written<'a, OpDecl>, &'a TypeExpr)> {
        let written = self.ops.get(op)?;
        match written.decl.type_.as_ref()?.returns.as_ref()? {
            TypeOrKeyword::Typed(expr) => Some((written, expr)),
            TypeOrKeyword::Keyword(_) => None,
        }
    }

    fn valued(&self, op: &str) -> bool {
        self.value(op).is_some()
    }

    fn returned(&self, op: &str) -> Type {
        match self.value(op) {
            Some((written, expr)) => lowered(
                self.names,
                expr,
                written.namespace,
                Place::Type,
                MISSING_TYPE,
            ),
            None => stand_in(),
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
        if let (Type::Ref(named), Type::Literal(_)) = (present, to) {
            let arms = self.arms(&named.target);
            if arms.is_some_and(|arms| arms.iter().any(|arm| equal(arm, to))) {
                return NarrowBy::Variant;
            }
        }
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

    #[allow(clippy::too_many_lines)]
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
        let first = |by: NarrowBy| {
            let narrowed = |typed: &Typed| typed.typing.by == by;
            cases
                .iter()
                .position(|typings| typings.iter().any(narrowed))
        };
        let one = match &subject {
            ClassifySubject::States(states) => states.states.len() == 1,
            _ => true,
        };
        // 残りのケースが、値がないことだけに当たるのは、ほかのケースが、どれも、値があることで決まるとき
        let rest = first(NarrowBy::Else).filter(|rest| {
            let mut others = cases.iter().enumerate().filter(|(at, _)| at != rest);
            let present = |(_, typings): (usize, &Vec<Typed>)| {
                let presence = |typed: &Typed| typed.typing.by == NarrowBy::Presence;
                !typings.is_empty() && typings.iter().all(presence)
            };
            one && cases.len() > 1 && others.all(present)
        });
        let absent = first(NarrowBy::None)
            .or(rest)
            .map(|at| decl.cases[at].name.text.clone());
        let place = (written.file, written.namespace);
        let name = fqn(written.namespace, &decl.name.text);
        let of = Classified {
            name: &name,
            subject: match &subject {
                ClassifySubject::Type(subject) => Some(&subject.type_),
                _ => None,
            },
        };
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
                        .flat_map(|name| self.opened.exceptions(name, written.namespace))
                        .collect()
                });
                let rest = excepted.then(|| {
                    case.typings.iter().any(|typing| {
                        matches!(typing, tree::CaseTyping::Exception(typing) if typing.rest.is_some())
                    })
                });
                ClassifyCase {
                    name: case.name.text.clone(),
                    description: described(self.names, written.namespace, &case.modifiers),
                    decorators: applied_to_case(self.names, place, of, &case.modifiers),
                    as_: typings.into_iter().map(|typed| typed.typing).collect(),
                    exceptions,
                    rest,
                    span: span(written.file, start, &case.range.end),
                }
            })
            .collect();
        Classify {
            uses: Vec::new(),
            name,
            description: described(self.names, written.namespace, &decl.modifiers),
            decorators: applied(self.names, place, "classify", &[], &decl.modifiers),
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

/// 型の式の頭の名前。形の語は、中の型の式の名前。
fn head(expr: &TypeExpr) -> Option<&Token> {
    match &expr.prefix {
        TypePrefix::Named(name) => Some(name),
        TypePrefix::Shaped(shaped) => head(&shaped.inner),
        TypePrefix::Literal(_) => None,
    }
}

/// 型の式の頭の名前が、何を指すかの決まった名前か。決まらないのは、見つからない名前、二つ以上に当たる名前、頭に誤りのある
/// 宣言を指す名前。
fn settled(names: &Names, expr: &TypeExpr, namespace: &str) -> bool {
    head(expr).is_none_or(|name| {
        crate::built::core(&name.text).is_some()
            || match names.index().lookup(name, namespace) {
                Lookup::Found(entry) => entry.sort.is_some(),
                Lookup::Namespace | Lookup::Reached(..) => true,
                Lookup::Missing | Lookup::Ambiguous => false,
            }
    })
}

fn subjects(decl: &ClassifyDecl) -> &[TypeExpr] {
    match &decl.subject {
        tree::ClassifySubject::Types(exprs) => exprs,
        _ => &[],
    }
}

/// ANALYZER_REQ44
pub(crate) fn valid_classify_subjects(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let exprs = subjects(written.decl);
        let many = exprs.len() > 1;
        let mut seen = HashSet::new();
        for expr in exprs {
            if bare(expr) && !settled(names, expr, written.namespace) {
                continue;
            }
            let state = tables.pointed(expr, written.namespace, Sort::State);
            let reason = match state {
                Some(entry) if entry.namespace != written.namespace => {
                    Some("別の名前空間の state は、対象にできない")
                }
                Some(entry) if !seen.insert(fqn(&entry.namespace, &entry.name.text)) => {
                    Some("同じ state を、二度、対象に書いている")
                }
                Some(_) => None,
                None if many => Some("対象を、二つ以上並べられるのは、state だけ"),
                None if tables
                    .pointed(expr, written.namespace, Sort::States)
                    .is_some() =>
                {
                    Some("状態の分類は、対象にできない")
                }
                None => None,
            };
            if let Some(reason) = reason {
                let message = format!("classify {} の対象: {reason}", written.decl.name.text);
                let at = first_token(expr).clone();
                found.push((
                    written.order,
                    error(Rule::ClsReq3, written.file, at, message),
                ));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ45
pub(crate) fn valid_op_subjects(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let [expr] = subjects(written.decl) else {
            continue;
        };
        let Some(entry) = tables.pointed(expr, written.namespace, Sort::Op) else {
            continue;
        };
        let op = fqn(&entry.namespace, &entry.name.text);
        if tables.valued(&op) {
            continue;
        }
        let message = format!(
            "classify {} の対象の fn {op} は、値を返さない。対象にできるのは、値を返す fn",
            written.decl.name.text
        );
        let at = first_token(expr).clone();
        found.push((
            written.order,
            error(Rule::ClsReq4, written.file, at, message),
        ));
    }
    ordered(found)
}

/// ANALYZER_REQ46
pub(crate) fn valid_case_subjects(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        if subjects(written.decl).is_empty() {
            continue;
        }
        let namespace = written.namespace;
        let (subject, _) = tables.subject(&written.decl.subject, namespace);
        let broken = match &subject {
            ClassifySubject::Type(of) => missing(&of.type_),
            ClassifySubject::States(of) => of.states.iter().any(|state| state == MISSING_STATE),
            _ => false,
        };
        if broken {
            continue;
        }
        for case in &written.decl.cases {
            let mut seen = HashSet::new();
            for typing in &case.typings {
                let tree::CaseTyping::Value(typing) = typing else {
                    continue;
                };
                let expr = &typing.subject;
                if !settled(names, expr, namespace) {
                    continue;
                }
                // 同じ対象を見分ける鍵。state でない対象は、どの `X` も、同じ鍵
                let key = match &subject {
                    ClassifySubject::Type(of) => {
                        let written = lowered(names, expr, namespace, Place::Type, MISSING_TYPE);
                        same(&written, &of.type_).then(String::new)
                    }
                    ClassifySubject::Op(of) => tables
                        .pointed(expr, namespace, Sort::Op)
                        .map(|entry| fqn(&entry.namespace, &entry.name.text))
                        .filter(|op| op == &of.op)
                        .map(|_| String::new()),
                    ClassifySubject::States(of) => tables
                        .pointed(expr, namespace, Sort::State)
                        .map(|entry| fqn(&entry.namespace, &entry.name.text))
                        .filter(|state| of.states.contains(state)),
                    ClassifySubject::Exception(_) => continue,
                };
                let reason = match key {
                    None => "その classify の対象でない",
                    Some(key) => {
                        if seen.insert(key) {
                            continue;
                        }
                        "同じケースに、同じ対象を、二度書いている"
                    }
                };
                let message = format!(
                    "classify {} のケース {} の as の前: {reason}",
                    written.decl.name.text, case.name.text
                );
                let at = first_token(expr).clone();
                found.push((
                    written.order,
                    error(Rule::ClsReq5, written.file, at, message),
                ));
            }
        }
    }
    ordered(found)
}

/// 残りのケースを書けない理由。書ける classify なら、ない。
fn unremaining(
    tables: &Subjects,
    classify: &Classify,
    subject: &Type,
    many: bool,
) -> Option<&'static str> {
    let stated = matches!(classify.subject, ClassifySubject::States(_));
    let others = others(classify);
    let typings = || others.iter().flat_map(|case| &case.as_);
    if many {
        return Some("対象が二つ以上の、状態の分類には、書けない");
    }
    if others.is_empty() {
        return Some("ほかのケースが、一つもない");
    }
    let none = |typing: &CaseTyping| typing.by == NarrowBy::None;
    if classify.cases.iter().any(|case| case.as_.iter().any(none)) {
        return Some("as none のケースのある分類には、残りがない");
    }
    if others.iter().any(|case| case.as_.is_empty()) {
        return Some("as を持たないケースのある分類には、書けない");
    }
    if typings().any(|typing| typing.by == NarrowBy::Predicate) {
        return Some("型で決まらないケースのある分類には、書けない");
    }
    let repeated = others.iter().enumerate().any(|(at, case)| {
        case.as_.iter().any(|typing| {
            others[at + 1..]
                .iter()
                .flat_map(|other| &other.as_)
                .any(|other| {
                    let absence = !stated
                        && typing.by == NarrowBy::Presence
                        && other.by == NarrowBy::Presence;
                    !absence && equal(&typing.type_, &other.type_)
                })
        })
    });
    if repeated {
        return Some("同じ型を、二つのケースが書いた分類には、書けない");
    }
    if let Type::Ref(named) = subject {
        let covered = tables.arms(&named.target).is_some_and(|arms| {
            arms.iter().all(|arm| {
                typings().any(|typing| typing.by == NarrowBy::Variant && equal(&typing.type_, arm))
            })
        });
        if covered {
            return Some("ほかのケースが、union のアームを、すべて書いていて、残りがない");
        }
    }
    let flagged = |value: bool| {
        typings().any(|typing| {
            matches!(&typing.type_, Type::Literal(literal)
                if matches!(&literal.literal, Literal::Boolean(flag) if flag.value == value))
        })
    };
    let boolean = matches!(subject, Type::Core(core) if core.name == CoreName::Boolean);
    if boolean && flagged(true) && flagged(false) {
        return Some("ほかのケースが、true と false を、どちらも書いていて、残りがない");
    }
    None
}

/// `as else` も、`as none` も書かないケース。
fn others(classify: &Classify) -> Vec<&ClassifyCase> {
    classify
        .cases
        .iter()
        .filter(|case| {
            !case
                .as_
                .iter()
                .any(|typing| matches!(typing.by, NarrowBy::Else | NarrowBy::None))
        })
        .collect()
}

/// `as none` を書ける classify か。
fn absent(classify: &Classify) -> bool {
    let others = others(classify);
    !matches!(classify.subject, ClassifySubject::States(_))
        && !others.is_empty()
        && others.iter().all(|case| {
            !case.as_.is_empty()
                && case
                    .as_
                    .iter()
                    .all(|typing| typing.by == NarrowBy::Presence)
        })
}

/// ANALYZER_REQ47、ANALYZER_REQ48
pub(crate) fn valid_remainder_cases(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let exprs = subjects(written.decl);
        if exprs.is_empty() {
            continue;
        }
        let classify = tables.classify(&written);
        let types: Vec<Type> = match &classify.subject {
            ClassifySubject::Type(of) => vec![of.type_.clone()],
            ClassifySubject::Op(of) => vec![of.type_.clone()],
            ClassifySubject::States(_) => exprs
                .iter()
                .map(|expr| tables.stated(expr, written.namespace).1)
                .collect(),
            ClassifySubject::Exception(_) => continue,
        };
        let typings = || classify.cases.iter().flat_map(|case| &case.as_);
        // 代わりの型と、対象を分けられないリテラルの型は、その元の誤りの診断に任せる
        let unknown = types.iter().any(missing) || typings().any(|typing| missing(&typing.type_));
        let undivided = typings().any(|typing| {
            typing.by == NarrowBy::Predicate && matches!(typing.type_, Type::Literal(_))
        });
        if unknown || undivided {
            continue;
        }
        let rest = unremaining(&tables, &classify, &types[0], types.len() > 1);
        let absent = absent(&classify);
        let name = &written.decl.name.text;
        for case in &written.decl.cases {
            for typing in &case.typings {
                let tree::CaseTyping::Value(typing) = typing else {
                    continue;
                };
                let TypeOrKeyword::Keyword(word) = &typing.type_ else {
                    continue;
                };
                let (rule, message) = match (word.text.as_str(), rest) {
                    ("none", _) if !absent => (
                        Rule::ClsReq8,
                        format!(
                            "classify {name} のケース {} の as none: 書けるのは、対象の型が T? で、ほかのケースが、どれも T? as T の、値か op の分類",
                            case.name.text
                        ),
                    ),
                    ("else", Some(reason)) => (
                        Rule::ClsReq7,
                        format!(
                            "classify {name} のケース {} の as else: {reason}",
                            case.name.text
                        ),
                    ),
                    _ => continue,
                };
                found.push((
                    written.order,
                    error(rule, written.file, word.clone(), message),
                ));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ50、ANALYZER_REQ51
pub(crate) fn valid_case_types(
    calls: &dyn ValidCaseTypesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        if subjects(written.decl).is_empty() {
            continue;
        }
        let subject = match tables.classify(&written).subject {
            ClassifySubject::Type(of) => Some(of.type_),
            ClassifySubject::Op(of) => Some(of.type_),
            ClassifySubject::States(_) => None,
            ClassifySubject::Exception(_) => continue,
        };
        let name = &written.decl.name.text;
        for case in &written.decl.cases {
            for typing in &case.typings {
                let tree::CaseTyping::Value(typing) = typing else {
                    continue;
                };
                let TypeOrKeyword::Typed(expr) = &typing.type_ else {
                    continue;
                };
                let to = lowered(names, expr, written.namespace, Place::Type, MISSING_TYPE);
                let subject = match &subject {
                    Some(subject) => subject.clone(),
                    None => tables.stated(&typing.subject, written.namespace).1,
                };
                let (rule, message) = if !calls.subset(names, &to, &subject)? {
                    (
                        Rule::ClsReq6,
                        format!(
                            "classify {name} のケース {} の as の後ろの型が、対象の型の部分集合でない",
                            case.name.text
                        ),
                    )
                } else if matches!(to, Type::Literal(_))
                    && !missing(&subject)
                    && tables.narrowed(&subject, &to) == NarrowBy::Predicate
                {
                    (
                        Rule::ClsReq11,
                        format!(
                            "classify {name} のケース {} の as の後ろのリテラルの型: リテラルの型で分けられるのは、対象が boolean か、その値のアームを持つ union のときだけ",
                            case.name.text
                        ),
                    )
                } else {
                    continue;
                };
                found.push((
                    written.order,
                    error(rule, written.file, first_token(expr).clone(), message),
                ));
            }
        }
    }
    Ok(ordered(found))
}

/// ANALYZER_REQ90
pub(crate) fn valid_exception_cases(names: &Names) -> Vec<ParseError> {
    let opened = Opened::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let decl = written.decl;
        let name = &decl.name.text;
        let exceptional = matches!(decl.subject, tree::ClassifySubject::AnyException(_));
        let mut seen: HashSet<String> = HashSet::new();
        for case in &decl.cases {
            let typed: Vec<&tree::ExceptionTyping> = case
                .typings
                .iter()
                .filter_map(|typing| match typing {
                    tree::CaseTyping::Exception(typing) => Some(typing),
                    tree::CaseTyping::Value(_) => None,
                })
                .collect();
            if !exceptional {
                for typing in typed {
                    let mut end = typing.range.start.clone();
                    end.col += "any".len() as i64;
                    let any = Token {
                        text: "any".to_string(),
                        range: Range {
                            start: typing.range.start.clone(),
                            end,
                        },
                    };
                    let message = format!(
                        "classify {name} は、例外の分類（of any exception）でないので、ケース {} に any exception as … は書けない",
                        case.name.text
                    );
                    found.push(error(Rule::ClsReq10, written.file, any, message));
                }
                continue;
            }
            if typed.len() != 1 || typed.len() != case.typings.len() {
                let message = format!(
                    "classify {name} は、例外の分類（of any exception）なので、ケース {} は、any exception as … を、ちょうど一つだけ持つ",
                    case.name.text
                );
                found.push(error(
                    Rule::ClsReq10,
                    written.file,
                    case.name.clone(),
                    message,
                ));
                continue;
            }
            for exception in &typed[0].exceptions {
                let pointed: Vec<String> = opened
                    .exceptions(exception, written.namespace)
                    .into_iter()
                    .filter(|pointed| pointed != MISSING_EXCEPTION)
                    .collect();
                if pointed.iter().any(|pointed| seen.contains(pointed)) {
                    let message = format!(
                        "classify {name} のケース {}: {} の指す例外は、前に書いた名前も指す（同じ例外は、二つの名前に書けない）",
                        case.name.text, exception.text
                    );
                    found.push(error(
                        Rule::ClsReq10,
                        written.file,
                        exception.clone(),
                        message,
                    ));
                }
                seen.extend(pointed);
            }
        }
    }
    found
}

/// ANALYZER_REQ105
pub(crate) fn valid_disjoint_cases(names: &Names) -> Vec<ParseError> {
    let tables = Subjects::new(names);
    let mut found = Vec::new();
    for written in written(names, classify_of) {
        let classify = tables.classify(&written);
        if classify.decided_by != DecidedBy::Type {
            continue;
        }
        let name = &written.decl.name.text;
        // 直前に書いた、「値がある」ケースと、値を細かく分けるケースの名前
        let (mut present, mut divided) = (None, None);
        for (case, built) in written.decl.cases.iter().zip(&classify.cases) {
            let typed = case.typings.iter().filter_map(|typing| match typing {
                tree::CaseTyping::Value(typing) => Some(&typing.type_),
                tree::CaseTyping::Exception(_) => None,
            });
            for (type_, typing) in typed.zip(&built.as_) {
                let TypeOrKeyword::Typed(expr) = type_ else {
                    continue;
                };
                let other = match typing.by {
                    NarrowBy::Presence => {
                        present = Some(&case.name.text);
                        divided
                    }
                    _ => {
                        divided = Some(&case.name.text);
                        present
                    }
                };
                let Some(other) = other else {
                    continue;
                };
                let message = format!(
                    "classify {name} のケース {} は、前に書いたケース {other} と、共通の値を持つ。型で決まる分類では、どの値も、当たるケースは一つまで。残りの値を受けるなら as else と書く",
                    case.name.text
                );
                let at = first_token(expr).clone();
                let error = error(Rule::ClsReq12, written.file, at, message);
                found.push((written.order, error));
            }
        }
    }
    ordered(found)
}
