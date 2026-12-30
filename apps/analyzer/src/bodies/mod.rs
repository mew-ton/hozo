//! 配線の本体の IR（ANALYZER_REQ64、ANALYZER_REQ66、ANALYZER_REQ67、ANALYZER_REQ68）と、引数と `return` の型の誤り
//! （ANALYZER_REQ74）。
mod body;
mod missing_param;

use body::*;
use missing_param::*;

mod arm_ref;
mod calls;
mod fitting;
mod matches;
mod naming;
mod statements;
mod types;
mod unsure;

use std::cell::RefCell;
use std::collections::HashMap;

use hozo_common::generated::Range;
use hozo_ir::generated::{
    AmbientAtom, Arm, ArmBody, ArmRef, ArrayType, AssignStmt, Atom, AtomExpr, Bind, BlockBody,
    BoundPosition, Call, CallArg, CallExpr, CallStmt, Callee, CaseType, Catch, CaughtAtom,
    CaughtSubject, ClassifyCase, ClassifyOwnedSubject, ClassifySubject, CoalesceAtom, CollectStmt,
    CoreName, CoreType, Decl, DirectEffect, DisjointStmt, DurationLiteral, EffectCallee, EffectRef,
    Expr, ForStmt, ListAtom, ListItem, Literal, LiteralAtom, LiteralType, Match, MatchArm,
    MatchExpr, MatchStmt, MatchSubject, Model, NameAtom, NamedEffect, Narrowing, NoneAtom,
    NoneBody, OpCallee, OpParam, Operation, OptionalType, ParamType, ProceedCallee, ReadCallee,
    RecordAtom, RecordField, RefType, ReturnStmt, Span, StateAtom, StateShape, Statement,
    ThrowBody, ThrowStmt, TryStmt, Type, Union, UnionArm, UnionVariant, ValStmt, ValueSubject,
    Wiring,
};
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree};
use crate::applied::applied_to_call;
use crate::binds::Binding;
use crate::built::{
    fqn, literal, lowered, missing, same, span, target, MISSING_MODEL, MISSING_TYPE,
};
use crate::effects::{operated, MISSING_CLASSIFY};
use crate::generated::{Declared, ParseError, Reference, Rule, Token};
use crate::headed::{Entry, Sort};
use crate::lexeme::{duration_nanos, elements, lexeme, piece, Lexeme};
use crate::message::error;
use crate::names::Names;
use crate::ops::MISSING_FN;
use crate::resolve::{Lookup, Place};
use crate::unions::MISSING_EXCEPTION;

/// 名前の指す宣言のうち、本体の IR を決めるのに要るもの。
pub(crate) enum Seen {
    /// 引数の名前と、`returns` が `NeverType` か。
    Op(Vec<String>, bool),
    /// read、効果、例外の、引数の名前。
    Taking(Vec<String>),
    /// ケースの名前と、その `exceptions`（宣言の順）。
    Classify(Vec<(String, Vec<String>)>),
    /// アームの名前と、型が `LiteralType` のアームの値。
    Arms(Vec<(String, Option<Literal>)>),
    Other,
}

pub(crate) fn seen(decls: &[(usize, &str, Decl)]) -> HashMap<String, Seen> {
    let mut firsts = HashMap::new();
    for (_, _, decl) in decls {
        let (name, seen) = match decl {
            Decl::Op(decl) => {
                let never = matches!(decl.returns, Some(Type::Never(_)));
                (&decl.name, Seen::Op(param_names(&decl.params), never))
            }
            Decl::Read(decl) => (&decl.name, Seen::Taking(param_names(&decl.params))),
            Decl::Effect(decl) => (&decl.name, Seen::Taking(param_names(&decl.params))),
            Decl::Exception(decl) => (&decl.name, Seen::Taking(param_names(&decl.params))),
            Decl::Classify(decl) => {
                let cases = decl.cases.iter().map(|case| {
                    let exceptions = case.exceptions.clone().unwrap_or_default();
                    (case.name.clone(), exceptions)
                });
                (&decl.name, Seen::Classify(cases.collect()))
            }
            Decl::Union(decl) if decl.variant == UnionVariant::Arms => {
                let arms = decl.arms.iter().map(|arm| {
                    let value = match &arm.type_ {
                        Type::Literal(type_) => Some(type_.literal.clone()),
                        _ => None,
                    };
                    (arm.name.clone(), value)
                });
                (&decl.name, Seen::Arms(arms.collect()))
            }
            Decl::Union(decl) => (&decl.name, Seen::Other),
            Decl::Scalar(decl) => (&decl.name, Seen::Other),
            Decl::Model(decl) => (&decl.name, Seen::Other),
            Decl::State(decl) => (&decl.name, Seen::Other),
            Decl::Ambient(decl) => (&decl.name, Seen::Other),
            Decl::Decorator(decl) => (&decl.name, Seen::Other),
        };
        firsts.entry(name.clone()).or_insert(seen);
    }
    firsts
}

pub(crate) fn standard_cases(classify: &str) -> Option<[&'static str; 2]> {
    match classify {
        "list" => Some(["Empty", "HasItems"]),
        "nullable" => Some(["None", "Some"]),
        _ => None,
    }
}

pub(crate) fn missing_type() -> Type {
    Type::Ref(RefType {
        target: MISSING_TYPE.to_string(),
    })
}

pub(crate) fn optional(of: Type) -> Type {
    Type::Optional(Box::new(OptionalType { of }))
}

/// 外側の、省略できる型を、外した型。
pub(crate) fn bare(type_: &Type) -> &Type {
    match type_ {
        Type::Optional(inner) => &inner.of,
        other => other,
    }
}

/// 位置に書いたもの: 値か、呼び出しの型。
pub(crate) enum Put<'a> {
    Atom(&'a Atom),
    Call(Option<Type>),
}

/// 型を確かめる位置。
#[derive(Clone, Copy)]
pub(crate) enum Position {
    /// 呼び出しの引数と、値の中の位置。
    Arg,
    /// アームの本体の呼び出しの引数で、値が、その `match` の対象。
    Subject,
    Return,
    /// 受ける側の型を持つ、`val` の式と、値を入れる文と、集める文の式。
    Entry,
    /// `??` の右。
    Fallback,
    /// 値の `match` の、アームの本体。
    Body,
}

/// 型の関係 `subset` の答え。
pub(crate) type Subset<'a> = &'a dyn Fn(&Type, &Type) -> Result<bool, Error>;

/// 宣言の名前。
pub(crate) fn name_of(decl: &Decl) -> &String {
    match decl {
        Decl::Op(decl) => &decl.name,
        Decl::Read(decl) => &decl.name,
        Decl::Effect(decl) => &decl.name,
        Decl::Exception(decl) => &decl.name,
        Decl::Classify(decl) => &decl.name,
        Decl::Union(decl) => &decl.name,
        Decl::Scalar(decl) => &decl.name,
        Decl::Model(decl) => &decl.name,
        Decl::State(decl) => &decl.name,
        Decl::Ambient(decl) => &decl.name,
        Decl::Decorator(decl) => &decl.name,
    }
}

/// 名前の指す宣言: 同じ名前の宣言のうち、先頭のもの。
pub(crate) fn firsts(decls: &[(usize, &str, Decl)]) -> HashMap<String, Decl> {
    let mut firsts = HashMap::new();
    for (_, _, decl) in decls {
        let name = name_of(decl).clone();
        firsts.entry(name).or_insert_with(|| decl.clone());
    }
    firsts
}

/// 名前の指す宣言の、名前空間。
pub(crate) fn spaces(decls: &[(usize, &str, Decl)]) -> HashMap<String, String> {
    let mut spaces = HashMap::new();
    for (_, namespace, decl) in decls {
        let name = name_of(decl).clone();
        spaces.entry(name).or_insert_with(|| namespace.to_string());
    }
    spaces
}

/// 本体一つを写す間の、見えている名前と、囲むアーム。
pub(crate) struct Body<'a> {
    names: &'a Names,
    seen: &'a HashMap<String, Seen>,
    file: &'a str,
    namespace: &'a str,
    /// `decorator fn` の、包む相手を受ける引数の名前。
    wrapped: Option<&'a str>,
    /// `decorator fn` の引数のうち、型を持たないもの（ANALYZER_REQ66）。
    untyped: Vec<String>,
    /// 囲む `for` の本体と、`disjoint` のアームの数。
    confined: usize,
    /// 囲む `try` ごとの、その `try` のブロックの最初の文が呼び出しなら、その範囲（外側から）。
    /// `catch` のブロックの呼び出しは、どれとも一致しない。
    tries: Vec<Option<Range>>,
    firsts: &'a HashMap<String, Decl>,
    subset: Subset<'a>,
    /// `subset` の、最初の失敗。
    failed: RefCell<Option<Error>>,
    /// 見えている名前（書いた順）。
    locals: Vec<Local>,
    /// 囲む `catch` と、その名前を対象にした `match` のアーム（外側から）。
    caught: Vec<Caught>,
    /// 囲むアームの絞り込み（外側から）。
    narrowed: Vec<Narrowed>,
    /// `return` の式の、受ける側の型。
    returns: Option<Type>,
    /// 配線の本体なら、`bind` の位置を決めるもの。
    binding: Option<Binding<'a>>,
    /// 本体を直に書いたアームの、`match` の対象（値の対象で、絞り込めるもの）。
    subject: Option<Key>,
    /// 型の誤り。
    mistakes: RefCell<Vec<ParseError>>,
    /// 宣言を指した名前（ANALYZER_REQ110）。同じ名前を、二度写すことがある。
    referred: RefCell<Vec<Reference>>,
}

/// 本体を書いた op、例外、`decorator fn` の宣言に、本体の IR を入れる。返すのは、引数と `return` の、型の誤り。
pub(crate) fn wire(
    subset: Subset<'_>,
    names: &Names,
    binds: &[Bind],
    decls: &mut [(usize, &str, Decl)],
) -> Result<Vec<ParseError>, Error> {
    let (mistakes, _) = wired(subset, names, binds, decls)?;
    Ok(mistakes)
}

/// 本体の中の、宣言を指した名前（ANALYZER_REQ110）。
pub(crate) fn referred(
    subset: Subset<'_>,
    names: &Names,
    binds: &[Bind],
    decls: &mut [(usize, &str, Decl)],
) -> Result<Vec<Reference>, Error> {
    let (_, referred) = wired(subset, names, binds, decls)?;
    Ok(referred)
}
