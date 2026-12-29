//! 配線の本体の IR（ANALYZER_REQ64、ANALYZER_REQ66、ANALYZER_REQ67、ANALYZER_REQ68）と、引数と `return` の型の誤り
//! （ANALYZER_REQ74）。

mod calls;
mod fitting;
mod matches;
mod naming;
mod statements;
mod types;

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

const MISSING_PARAM: &str = "$missing:param";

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

fn param_names(params: &[OpParam]) -> Vec<String> {
    params.iter().map(|param| param.name.clone()).collect()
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

/// 絞り込んだ型は、絞り込む前の型。ほかは、その型。
fn widened(type_: &Type) -> &Type {
    match type_ {
        Type::Case(narrowed) => widened(&narrowed.of),
        other => other,
    }
}

/// 外側の、省略できる型を、外した型。
pub(crate) fn bare(type_: &Type) -> &Type {
    match type_ {
        Type::Optional(inner) => &inner.of,
        other => other,
    }
}

/// 絞り込みを、どれも外した型（並びの中も）。
fn unnarrowed(type_: &Type) -> Type {
    match type_ {
        Type::Case(narrowed) => unnarrowed(&narrowed.of),
        Type::Array(inner) => Type::Array(Box::new(ArrayType {
            of: unnarrowed(&inner.of),
        })),
        other => other.clone(),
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

/// state の型 `type_` の、state の値の型: 並びの中の、省略できる型は、その中の型。
fn held(type_: &Type) -> Type {
    match type_ {
        Type::Array(rows) => Type::Array(Box::new(ArrayType {
            of: bare(&rows.of).clone(),
        })),
        other => other.clone(),
    }
}

/// 書いた値の、初めから終わりまでを、字句一つにしたもの。
fn value_token(atom: &tree::Atom) -> Token {
    let text = |primary: &tree::Primary| match primary {
        tree::Primary::Path(token) | tree::Primary::Literal(token) | tree::Primary::None(token) => {
            token.text.clone()
        }
        tree::Primary::Record(_) => "{…}".to_string(),
        tree::Primary::List(_) => "[…]".to_string(),
    };
    let texts: Vec<String> = atom.terms.iter().map(text).collect();
    let first = atom.terms.first().map(primary_range);
    let last = atom.terms.last().map(primary_range);
    match (first, last) {
        (Some(first), Some(last)) => Token {
            text: texts.join(" ?? "),
            range: Range {
                start: first.start.clone(),
                end: last.end.clone(),
            },
        },
        _ => unreachable!("an atom has a term"),
    }
}

/// 書いた式の、初めから終わりまでを、字句一つにしたもの。
fn expr_token(expr: &tree::Expr) -> Token {
    match expr {
        tree::Expr::Atom(atom) => value_token(atom),
        tree::Expr::Call(call) => Token {
            text: call.name.text.clone(),
            range: call.range.clone(),
        },
        tree::Expr::Match(found) => Token {
            text: "match".to_string(),
            range: found.range.clone(),
        },
    }
}

/// 受ける側の型の位置に書いた式と、その入るアームと、式の型。
type Placed = (Expr, Option<ArmRef>, Option<Type>);

/// 式が、値を持つか。
#[derive(PartialEq)]
enum Holds {
    Value,
    /// 値がない。
    Void,
    /// 返らない。
    Never,
    /// 決まらない: 代わりの名前の呼び出しと、包む相手の呼び出しと、返るブロック。
    Unsettled,
}

/// 型をそろえるときの、要素か、アームの本体の、数え方。
enum Part {
    Typed(Type),
    /// リテラル: その核の型。
    Plain(Type),
    Record,
    /// 型の決まらない並び。
    Loose(Atom),
    /// 値のない本体。
    Void,
    /// `none`: そろえた型を、省略できる型にする。
    Absent,
    /// 数えない。
    Skipped,
    /// 型を持たない: そろわない。
    Untyped,
}

/// リテラルの、核の型。
fn core(literal: &Literal) -> Type {
    let name = match literal {
        Literal::String(_) => CoreName::String,
        Literal::Int(_) => CoreName::Int,
        Literal::Float(_) => CoreName::Float,
        Literal::Boolean(_) => CoreName::Boolean,
        Literal::Duration(_) => CoreName::Duration,
    };
    Type::Core(CoreType { name })
}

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

/// 見えている名前。
#[derive(Clone)]
struct Local {
    name: String,
    /// `catch` の名前か。
    caught: bool,
    type_: Option<Type>,
    /// `val` の、そのブロックの文の中の番号。
    at: Option<usize>,
    /// 型を、集める文の式から決めたか。
    gathered: bool,
    /// 集める文の式の型が、等しくなかったか: そこから後ろでは、型を持たない。
    mixed: bool,
    /// 型を書いた `val` か。
    written: bool,
    /// 型を書かない `val` に入れる式のうち、比べる型を持つ、最初のものの、比べる型。
    first: Option<Type>,
    /// その名前を宣言した字句。
    declared: Option<Token>,
}

/// 名前の指す宣言。
struct Pointed {
    sort: Sort,
    name: String,
    /// 書いた所と、別の名前空間の宣言か。
    foreign: bool,
}

/// 名前を探した結果。
enum Looked {
    Decl(Pointed),
    /// 頭に誤りのある宣言を指すか、指す宣言が、一つに決まらない。
    Unsettled,
    Nothing,
}

/// 名前の、宣言の部分を探した結果。
enum Rooted {
    /// 宣言の部分が指す宣言と、その要素の数。
    Decl(Pointed, usize),
    /// 探す途中に、頭に誤りのある宣言を指すか、指す宣言が、一つに決まらない先頭がある。
    Unsettled,
    Nothing,
}

/// 値の、根: 見えている名前（`locals` の番号）か、state か、ambient。
#[derive(Clone, PartialEq)]
enum Root {
    Local(usize),
    State(String),
    Ambient(String),
}

/// 囲むアームが絞り込んだ対象と、アームの中の型。
struct Narrowed {
    root: Root,
    path: Vec<String>,
    type_: Type,
}

/// 囲む `catch` か、その名前を対象にした `match` のアームが、受ける例外。
struct Caught {
    name: String,
    exceptions: Vec<String>,
    /// アームが、残りのケースを含むか。
    rest: bool,
    /// 受ける例外が、決まらないか: 分類が、見つからないか、アームのケースに、分類にないものがある。
    unsettled: bool,
}

/// 絞り込める値の、根と要素。
type Key = (Root, Vec<String>);

/// `match` の対象。
enum Over {
    Caught(String),
    /// 値の対象の、絞り込める値と、外の型。
    Value(Option<Key>, Option<Type>),
    Owned,
}

fn primary_range(primary: &tree::Primary) -> &Range {
    match primary {
        tree::Primary::Path(token) | tree::Primary::Literal(token) | tree::Primary::None(token) => {
            &token.range
        }
        tree::Primary::Record(record) => &record.range,
        tree::Primary::List(list) => &list.range,
    }
}

/// `name` を左に書いた集める文が、文の並びにあるか。同じ名前を宣言し直した後ろは、見ない。
fn collects(name: &str, statements: &[tree::Stmt]) -> bool {
    let in_arms = |arms: &tree::MatchArms| {
        let bodies = arms.arms.iter().map(|arm| &arm.body);
        bodies.chain(arms.rest.iter().map(|arm| &arm.body)).any(
            |body| matches!(body, tree::ArmBody::Block(block) if collects(name, &block.statements)),
        )
    };
    let in_expr =
        |expr: &tree::Expr| matches!(expr, tree::Expr::Match(found) if in_arms(&found.body));
    for statement in statements {
        match &statement.form {
            tree::StmtForm::Val(decl) => {
                if decl.value.as_ref().is_some_and(in_expr) {
                    return true;
                }
                if decl.names.iter().any(|each| each.name.text == name) {
                    return false;
                }
            }
            tree::StmtForm::Collect(found) => {
                if found.name.text == name || in_expr(&found.value) {
                    return true;
                }
            }
            tree::StmtForm::Assign(found) => {
                if in_expr(&found.value) {
                    return true;
                }
            }
            tree::StmtForm::Return(expr) => {
                if in_expr(expr) {
                    return true;
                }
            }
            tree::StmtForm::Call(_) => {}
            tree::StmtForm::Match(found) => {
                if in_arms(&found.body) {
                    return true;
                }
            }
            tree::StmtForm::Disjoint(found) => {
                let found = found.arms.iter().any(|arm| match arm {
                    tree::Arm::Block(block) => collects(name, &block.statements),
                    tree::Arm::Single(single) => collects(name, std::slice::from_ref(single)),
                });
                if found {
                    return true;
                }
            }
            tree::StmtForm::For(found) => {
                if found.variable.text != name && collects(name, &found.body.statements) {
                    return true;
                }
            }
            tree::StmtForm::Try(found) => {
                let handled = found.caught.text != name
                    && match &found.handler {
                        tree::Handler::Block(block) => collects(name, &block.statements),
                        tree::Handler::Arms(arms) => in_arms(&arms.body),
                    };
                if collects(name, &found.body.statements) || handled {
                    return true;
                }
            }
        }
    }
    false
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

impl<'a> Body<'a> {
    /// `typed` を、見えている名前と、その型に持つ、文のない本体。
    pub(crate) fn new(
        names: &'a Names,
        seen: &'a HashMap<String, Seen>,
        (file, namespace): (&'a str, &'a str),
        firsts: &'a HashMap<String, Decl>,
        subset: Subset<'a>,
        typed: Vec<(String, Option<Type>)>,
    ) -> Body<'a> {
        let locals = typed.into_iter().map(|(name, type_)| Local {
            type_,
            name,
            caught: false,
            at: None,
            gathered: false,
            mixed: false,
            written: false,
            first: None,
            declared: None,
        });
        Body {
            names,
            seen,
            file,
            namespace,
            wrapped: None,
            untyped: Vec::new(),
            confined: 0,
            tries: Vec::new(),
            firsts,
            subset,
            failed: RefCell::new(None),
            locals: locals.collect(),
            caught: Vec::new(),
            narrowed: Vec::new(),
            returns: None,
            binding: None,
            subject: None,
            mistakes: RefCell::new(Vec::new()),
            referred: RefCell::new(Vec::new()),
        }
    }

    /// 見つけた型の誤り。`subset` が失敗していれば、その失敗。
    pub(crate) fn finished(self) -> Result<Vec<ParseError>, Error> {
        match self.failed.into_inner() {
            Some(error) => Err(error),
            None => Ok(self.mistakes.into_inner()),
        }
    }
}

impl Body<'_> {}

fn named(params: &[tree::Param]) -> Vec<&Token> {
    params.iter().map(|param| &param.name).collect()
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

fn wired(
    subset: Subset<'_>,
    names: &Names,
    binds: &[Bind],
    decls: &mut [(usize, &str, Decl)],
) -> Result<(Vec<ParseError>, Vec<Reference>), Error> {
    let mut mistakes = Vec::new();
    let mut referred = Vec::new();
    let seen = seen(decls);
    let firsts = firsts(decls);
    let spaces = spaces(decls);
    let trees: Vec<(&str, &Tree)> = names
        .trees()
        .map(|(file, placed)| (file, &placed.tree))
        .collect();
    for (order, namespace, decl) in decls.iter_mut() {
        let (file, tree) = trees[*order];
        let (block, tokens, wrapped): (_, Vec<&Token>, _) = match tree {
            Tree::Op(written) => (&written.body, named(&written.params), None),
            Tree::Exception(written) => (&written.body, named(&written.params), None),
            Tree::Decorator(DecoratorDecl::Fn(written)) => {
                let params = written.params.iter().chain(&written.rest);
                let own = params.map(|param| &param.name).collect();
                (&written.body, own, written.wrapped.as_ref())
            }
            _ => continue,
        };
        let own: Vec<String> = tokens.iter().map(|token| token.text.clone()).collect();
        let Some(block) = block else { continue };
        let typed = |params: &[OpParam], name: &str| {
            let found = params.iter().find(|param| param.name == name);
            found.map(|param| param.type_.clone())
        };
        let type_of = |name: &str| match &*decl {
            Decl::Op(decl) => typed(&decl.params, name),
            Decl::Exception(decl) => typed(&decl.params, name),
            Decl::Decorator(decl) => {
                let param = decl.params.iter().find(|param| param.name == name)?;
                match (&param.type_, param.rest) {
                    (ParamType::Type(taken), false) => match taken.types.as_slice() {
                        [type_] if param.optional => Some(optional(type_.clone())),
                        [type_] => Some(type_.clone()),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        };
        let typed: Vec<(String, Option<Type>)> = own
            .into_iter()
            .map(|name| {
                let type_ = type_of(&name);
                (name, type_)
            })
            .collect();
        let mut body = Body::new(
            names,
            &seen,
            (file, namespace),
            &firsts,
            subset,
            typed.clone(),
        );
        for (local, token) in body.locals.iter_mut().zip(tokens) {
            local.declared = Some(token.clone());
        }
        body.wrapped = wrapped.map(|name| name.text.as_str());
        if let Decl::Decorator(_) = &*decl {
            body.untyped = typed
                .iter()
                .filter(|(_, type_)| type_.is_none())
                .map(|(name, _)| name.clone())
                .collect();
        }
        body.returns = match &*decl {
            Decl::Op(decl) => decl.returns.clone(),
            Decl::Exception(decl) => decl.shape.as_ref().map(|shape| {
                Type::Ref(RefType {
                    target: shape.clone(),
                })
            }),
            _ => None,
        };
        body.binding = Some(Binding {
            binds,
            firsts: &firsts,
            spaces: &spaces,
        });
        let wiring = Some(Wiring {
            statements: body.statements(block),
        });
        referred.append(&mut body.referred());
        mistakes.append(&mut body.finished()?);
        match decl {
            Decl::Op(decl) => decl.body = wiring,
            Decl::Exception(decl) => decl.body = wiring,
            Decl::Decorator(decl) => decl.body = wiring,
            _ => {}
        }
    }
    Ok((mistakes, referred))
}
