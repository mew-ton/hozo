//! 配線の本体の IR（ANALYZER_REQ64、ANALYZER_REQ66、ANALYZER_REQ67、ANALYZER_REQ68）と、引数と `return` の型の誤り
//! （ANALYZER_REQ74）。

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

impl Body<'_> {
    pub(crate) fn span(&self, range: &Range) -> Span {
        span(self.file, &range.start, &range.end)
    }

    /// 見えている名前が、`catch` の名前か。見えていなければ、ない。
    fn local(&self, name: &str) -> Option<bool> {
        self.at(name).map(|at| self.locals[at].caught)
    }

    /// 見えている名前の型。
    fn named(&self, name: &str) -> Option<Type> {
        self.at(name).and_then(|at| self.locals[at].type_.clone())
    }

    /// 見えている名前の、`locals` の番号。
    fn at(&self, name: &str) -> Option<usize> {
        self.locals.iter().rposition(|local| local.name == name)
    }

    fn subset(&self, part: &Type, whole: &Type) -> bool {
        match (self.subset)(part, whole) {
            Ok(found) => found,
            Err(error) => {
                self.failed.borrow_mut().get_or_insert(error);
                false
            }
        }
    }

    /// 型 `type_` から、要素 `field` を辿った型。
    fn step(&self, type_: &Type, field: &str) -> Option<Type> {
        match type_ {
            Type::Ref(pointed) => match self.firsts.get(&pointed.target) {
                Some(Decl::Model(model)) => {
                    let found = model.fields.iter().find(|each| each.name == field);
                    match found {
                        Some(found) => Some(found.type_.clone()),
                        None => self.open(model).then(missing_type),
                    }
                }
                _ => None,
            },
            Type::Case(narrowed) => self.step(&narrowed.of, field),
            Type::Optional(inner) => match self.step(&inner.of, field)? {
                found @ Type::Optional(_) => Some(found),
                found => Some(optional(found)),
            },
            _ => None,
        }
    }

    fn walk(&self, type_: Option<Type>, path: &[String]) -> Option<Type> {
        path.iter()
            .try_fold(type_?, |type_, field| self.step(&type_, field))
    }

    /// 根 `root` の型が `base` の、要素 `path` の値の型。囲むアームの絞り込みは、最も長い対象が、先。同じ長さなら、内側が、先。
    fn rooted(&self, root: &Root, base: Option<Type>, path: &[String]) -> Option<Type> {
        let mut inner: Option<&Narrowed> = None;
        for each in self.narrowed.iter().rev() {
            let longer = inner.is_none_or(|found| each.path.len() > found.path.len());
            if &each.root == root && path.starts_with(&each.path) && longer {
                inner = Some(each);
            }
        }
        match inner {
            Some(found) => self.walk(Some(found.type_.clone()), &path[found.path.len()..]),
            None => self.walk(base, path),
        }
    }

    /// 絞り込める値の、根と、根の型と、要素。
    fn rooting<'b>(&self, atom: &'b Atom) -> Option<(Root, Option<Type>, &'b [String])> {
        match atom {
            Atom::Name(atom) => {
                let at = self.at(&atom.path[0])?;
                let type_ = self.locals[at].type_.clone();
                Some((Root::Local(at), type_, &atom.path[1..]))
            }
            Atom::State(atom) => {
                let type_ = match self.firsts.get(&atom.state) {
                    Some(Decl::State(state)) => Some(held(&state.type_)),
                    _ => None,
                };
                Some((Root::State(atom.state.clone()), type_, &atom.path))
            }
            Atom::Ambient(atom) => {
                let type_ = match self.firsts.get(&atom.ambient) {
                    Some(Decl::Ambient(ambient)) => Some(ambient.type_.clone()),
                    _ => None,
                };
                Some((Root::Ambient(atom.ambient.clone()), type_, &atom.path))
            }
            _ => None,
        }
    }

    /// 受けた例外の値 `atom` の、形の要素 `param` の型: 受ける例外の、どれもが持ち、型が、どれも等しいもの。
    fn thrown(&self, atom: &CaughtAtom, param: &str) -> Option<Type> {
        let inner = self
            .caught
            .iter()
            .rev()
            .find(|each| each.name == atom.name)?;
        if inner.rest {
            return None;
        }
        let mut types = atom.exceptions.iter().map(|name| {
            let Some(Decl::Exception(exception)) = self.firsts.get(name) else {
                return None;
            };
            match &exception.shape {
                Some(shape) => {
                    let Some(Decl::Model(model)) = self.firsts.get(shape) else {
                        return None;
                    };
                    let found = model.fields.iter().find(|each| each.name == param)?;
                    Some(&found.type_)
                }
                None => {
                    let found = exception.params.iter().find(|each| each.name == param)?;
                    Some(&found.type_)
                }
            }
        });
        let type_ = types.next()??;
        for other in types {
            if !same(type_, other?) {
                return None;
            }
        }
        Some(type_.clone())
    }

    /// 値の位置に書いた名前 `written`（IR は `atom`）が、受けた例外の名前か、型の決まらない、その値である誤り
    /// （WIRE_REQ16）。
    fn unread(&self, written: &Token, atom: &Atom) {
        let atom = match atom {
            Atom::Caught(atom) => atom,
            Atom::Name(name) if self.local(&name.path[0]) == Some(true) => {
                let message = format!(
                    "受けた例外 {} は、型を持たないので、値に書けない",
                    name.path[0]
                );
                self.mistake(Rule::WireReq16, written.clone(), &message);
                return;
            }
            _ => return,
        };
        let Some(first) = atom.path.first() else {
            return;
        };
        let inner = self.caught.iter().rev().find(|each| each.name == atom.name);
        let shapeless = |name: &String| match self.firsts.get(name) {
            Some(Decl::Exception(exception)) => exception
                .shape
                .as_ref()
                .is_some_and(|shape| !matches!(self.firsts.get(shape), Some(Decl::Model(_)))),
            _ => true,
        };
        if inner.is_some_and(|found| found.unsettled) || atom.exceptions.iter().any(shapeless) {
            return;
        }
        if self.thrown(atom, first).is_none() {
            let message = format!(
                "受けた例外 {} の値 {} は、ここでは、型が決まらない",
                atom.name, first
            );
            self.mistake(Rule::WireReq16, written.clone(), &message);
        }
    }

    /// 名前の値 `atom` の、辿れない、最初の要素の誤り（RES_REQ3）。`written` は、その名前の字句。
    fn reach(&self, written: &Token, atom: &Atom) {
        let (path, types): (&[String], Vec<Option<Type>>) = match atom {
            Atom::Name(_) | Atom::State(_) | Atom::Ambient(_) => {
                let Some((root, base, path)) = self.rooting(atom) else {
                    return;
                };
                let types = (0..=path.len())
                    .map(|to| self.rooted(&root, base.clone(), &path[..to]))
                    .collect();
                (path, types)
            }
            Atom::Caught(caught) => {
                let Some((first, rest)) = caught.path.split_first() else {
                    return;
                };
                let base = self.thrown(caught, first);
                let types = (0..=rest.len())
                    .map(|to| self.walk(base.clone(), &rest[..to]))
                    .collect();
                (rest, types)
            }
            _ => return,
        };
        let Some(lost) = (0..path.len()).find(|&at| types[at + 1].is_none()) else {
            return;
        };
        if types[lost].as_ref().is_none_or(missing) {
            return;
        }
        let at = written.text.split('.').count() - path.len() + lost;
        let element = piece(written, at, at + 1);
        let message = format!(
            "{} の先に、要素 {} は、辿れない",
            piece(written, 0, at).text,
            element.text
        );
        self.mistake(Rule::ResReq3, element, &message);
    }

    /// 値の型。
    fn atom_type(&self, atom: &Atom) -> Option<Type> {
        match atom {
            Atom::Name(_) | Atom::State(_) | Atom::Ambient(_) => {
                let (root, base, path) = self.rooting(atom)?;
                self.rooted(&root, base, path)
            }
            Atom::Caught(atom) => {
                let (first, rest) = atom.path.split_first()?;
                self.walk(self.thrown(atom, first), rest)
            }
            Atom::Literal(atom) => Some(match &atom.literal {
                literal @ Literal::Duration(_) => core(literal),
                literal => Type::Literal(LiteralType {
                    literal: literal.clone(),
                }),
            }),
            Atom::Coalesce(atom) => Some(atom.type_.clone()),
            Atom::List(atom) => (!same(&atom.type_, &missing_type())).then(|| atom.type_.clone()),
            Atom::None(_) | Atom::Record(_) => None,
        }
    }

    /// 呼び出しの型。
    fn call_type(&self, call: &Call) -> Option<Type> {
        match &call.callee {
            Callee::Op(callee) => match self.firsts.get(&callee.op) {
                Some(Decl::Op(op)) => match &op.returns {
                    Some(Type::Never(_)) | None => None,
                    Some(returns) => Some(returns.clone()),
                },
                _ => None,
            },
            Callee::Read(callee) => match self.firsts.get(&callee.read) {
                Some(Decl::Read(read)) => Some(read.returns.clone()),
                _ => None,
            },
            Callee::Effect(_) | Callee::Proceed(_) => None,
        }
    }

    /// `extends` を辿った先に、代わりがある model か: どの名前の要素も持つ。
    fn open(&self, model: &Model) -> bool {
        let mut passed = vec![&model.name];
        let mut at = model;
        while let Some(extends) = &at.extends {
            if extends.base == MISSING_MODEL {
                return true;
            }
            match self.firsts.get(&extends.base) {
                Some(Decl::Model(base)) if !passed.contains(&&base.name) => {
                    passed.push(&base.name);
                    at = base;
                }
                _ => return false,
            }
        }
        false
    }

    /// 型 `type_` から、宣言の中の型を辿った先に、代わりがあるか。`passed` は、辿った宣言。
    fn unsure<'b>(&'b self, type_: &'b Type, passed: &mut Vec<&'b str>) -> bool {
        match type_ {
            _ if missing(type_) => true,
            Type::Optional(inner) => self.unsure(&inner.of, passed),
            Type::Array(inner) => self.unsure(&inner.of, passed),
            Type::Case(narrowed) => self.unsure(&narrowed.of, passed),
            Type::Ref(pointed) if !passed.contains(&pointed.target.as_str()) => {
                passed.push(&pointed.target);
                match self.firsts.get(&pointed.target) {
                    Some(Decl::Model(model)) => {
                        let mut fields = model.fields.iter();
                        let value = model.index.as_ref().map(|index| &index.value);
                        self.open(model)
                            || fields.any(|field| self.unsure(&field.type_, passed))
                            || value.is_some_and(|value| self.unsure(value, passed))
                    }
                    Some(Decl::Union(union)) => {
                        union.arms.iter().any(|arm| self.unsure(&arm.type_, passed))
                    }
                    Some(Decl::Scalar(scalar)) => {
                        let base = scalar.base.as_ref();
                        base.is_some_and(|base| self.unsure(base, passed))
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// `put` の型。代わりを含む型は、どの型の部分集合にもなり、アームを選べないので、ないものにする。
    fn known(&self, put: &Put<'_>) -> Option<Type> {
        let type_ = match put {
            Put::Atom(atom) => self.atom_type(atom),
            Put::Call(type_) => type_.clone(),
        };
        type_.filter(|type_| !missing(type_))
    }

    /// `val` に入れる式の型。`type_` は、式の型。
    fn entered(&self, expr: &Expr, type_: Option<Type>) -> Option<Type> {
        match expr {
            Expr::Atom(AtomExpr {
                atom: Atom::Literal(atom),
            }) => Some(core(&atom.literal)),
            _ => type_,
        }
    }

    /// 型を持つものの、数え方。
    fn typed(type_: Option<Type>) -> Part {
        match type_.filter(|type_| !missing(type_)) {
            Some(type_) => Part::Typed(type_),
            None => Part::Untyped,
        }
    }

    /// 型 `type_` の値の、数え方。
    fn part(atom: &Atom, type_: Option<Type>) -> Part {
        match atom {
            Atom::None(_) => Part::Absent,
            Atom::Literal(atom) => Part::Plain(core(&atom.literal)),
            Atom::Record(_) => Part::Record,
            _ => Self::typed(type_),
        }
    }

    /// 型のない `val` の名前 `name` に、型を持つ、最初の式を入れたら、その型を、その `val` の型にする。
    fn enter(&mut self, name: &str, type_: Option<Type>) {
        let Some(at) = self.at(name) else { return };
        let local = &mut self.locals[at];
        if local.at.is_some() && local.type_.is_none() && !local.mixed {
            local.type_ = type_;
        }
    }

    /// 値の `match` の、アームの本体の値の、数え方。
    fn body_part(&self, atom: &Atom, type_: Option<Type>) -> Part {
        if self.unsettled(atom) {
            Part::Loose(atom.clone())
        } else {
            Self::part(atom, type_)
        }
    }

    /// 値を持たない呼び出しか: `returns` を持たない op と、効果。
    fn valueless(&self, call: &Call) -> bool {
        match &call.callee {
            Callee::Op(callee) => {
                matches!(self.firsts.get(&callee.op), Some(Decl::Op(op)) if op.returns.is_none())
            }
            Callee::Effect(_) => true,
            Callee::Read(_) | Callee::Proceed(_) => false,
        }
    }

    /// 型の決まらない並びか。
    fn unsettled(&self, atom: &Atom) -> bool {
        let Atom::List(list) = atom else {
            return false;
        };
        let counted = |item: &ListItem| match &item.value {
            Atom::None(_) | Atom::Record(_) => true,
            value => self.unsettled(value) || self.known(&Put::Atom(value)).is_some(),
        };
        same(&list.type_, &missing_type()) && list.items.iter().all(counted)
    }

    /// 数えるアームの本体が、レコードの本体と、並びの本体と、`none` の本体だけで、レコードか並びの本体を持つか。
    fn recorded(&self, found: &Match) -> bool {
        let mut records = false;
        for arm in &found.arms {
            let value = match &arm.body {
                ArmBody::None(_) | ArmBody::Throw(_) => continue,
                ArmBody::Call(body) if self.never_call(&body.call) => continue,
                ArmBody::Block(body) if body.never => continue,
                ArmBody::Atom(body) => &body.atom,
                ArmBody::Block(BlockBody {
                    value: Some(Expr::Atom(body)),
                    ..
                }) => &body.atom,
                _ => return false,
            };
            match value {
                Atom::Record(_) => records = true,
                Atom::None(_) => {}
                value if self.unsettled(value) => records = true,
                _ => return false,
            }
        }
        records
    }

    /// 型を書かない `val` に入れる式 `placed` の、型の誤り。返すのは、比べる型。`collected` は、集める式か。
    fn loose(
        &self,
        written: &tree::Expr,
        placed: &Expr,
        type_: Option<Type>,
        collected: bool,
    ) -> Option<Type> {
        let (rule, message) = match placed {
            Expr::Atom(AtomExpr {
                atom: Atom::None(_),
            }) => (
                Rule::TypeReq23,
                "型を書かない `val` に、`none` を入れている",
            ),
            Expr::Atom(AtomExpr {
                atom: Atom::Record(_),
            }) => (Rule::TypeReq7, "レコードの、当てはめる先が決まらない"),
            Expr::Atom(AtomExpr { atom }) if self.unsettled(atom) => {
                (Rule::TypeReq7, "並びの型が決まらない")
            }
            Expr::Match(found) if self.recorded(&found.match_) => {
                (Rule::TypeReq7, "レコードの、当てはめる先が決まらない")
            }
            _ => {
                let type_ = self.entered(placed, type_).filter(|type_| !missing(type_));
                let boxed = |of| Type::Array(Box::new(ArrayType { of }));
                return match (collected, placed) {
                    (true, _) => type_.map(boxed),
                    (false, Expr::Atom(placed)) => self.known(&Put::Atom(&placed.atom)),
                    (false, _) => type_,
                };
            }
        };
        self.mistake(rule, expr_token(written), message);
        None
    }

    /// 型を書かない `val`（`locals` の番号 `at`）に入れる式の、比べる型 `compared` を、最初のものと比べる。
    fn compare(&mut self, at: usize, written: &tree::Expr, compared: Option<Type>) {
        let Some(compared) = compared else { return };
        match &self.locals[at].first {
            None => self.locals[at].first = Some(compared),
            Some(first) if !same(first, &compared) => {
                let message = "式の型が、前に入れた式の型と等しくない";
                self.mistake(Rule::TypeReq16, expr_token(written), message);
            }
            Some(_) => {}
        }
    }

    /// 受ける側の型 `to` を持つ、入れる位置の式の、型の誤り。
    fn tight(
        &self,
        written: &tree::Expr,
        placed: &Expr,
        type_: Option<Type>,
        to: &Type,
        position: Position,
    ) {
        match (written, placed) {
            (tree::Expr::Atom(written), Expr::Atom(placed)) => {
                self.check(written, &placed.atom, Some(to), position);
                self.filled(written, &placed.atom, Some(to));
            }
            (tree::Expr::Call(_), _) => {
                let at = || expr_token(written);
                self.judged(&Put::Call(type_), to, position, &at);
            }
            _ => {}
        }
    }

    /// 見えている名前が、型を書かない `val` なら、その `locals` の番号。
    fn plain(&self, name: &str) -> Option<usize> {
        let at = self.at(name)?;
        let local = &self.locals[at];
        (local.at.is_some() && !local.written).then_some(at)
    }

    fn model(&self, type_: &Type) -> Option<&Model> {
        match bare(type_) {
            Type::Ref(pointed) => match self.firsts.get(&pointed.target) {
                Some(Decl::Model(model)) => Some(model),
                _ => None,
            },
            _ => None,
        }
    }

    /// 型 `to`（省略できる型なら、その中の型）が、アームを持つ union を指すか。
    fn united(&self, to: &Type) -> bool {
        match bare(to) {
            Type::Ref(pointed) => matches!(self.firsts.get(&pointed.target), Some(Decl::Union(_))),
            _ => false,
        }
    }

    /// 受ける側の型 `to` の union と、`put` の当てはまるアーム。
    fn fitting(&self, put: &Put<'_>, to: Option<&Type>) -> Vec<(&Union, &UnionArm)> {
        let Some(Type::Ref(pointed)) = to.map(bare) else {
            return Vec::new();
        };
        let Some(Decl::Union(union)) = self.firsts.get(&pointed.target) else {
            return Vec::new();
        };
        // 型を持たない値は、どのアームにも当てはまるので、アームが一つの union に、入ってしまう。
        let typed = match put {
            Put::Atom(Atom::None(_)) => false,
            Put::Atom(Atom::Record(_) | Atom::List(_)) => true,
            _ => self.known(put).is_some(),
        };
        if !typed {
            return Vec::new();
        }
        let fitting = union
            .arms
            .iter()
            .filter(|arm| self.fits(put, &arm.type_, false));
        fitting.map(|arm| (union, arm)).collect()
    }

    /// 受ける側の型 `to` の union と、`put` の入るアーム。
    pub(crate) fn slot(&self, put: &Put<'_>, to: Option<&Type>) -> Option<(&Union, &UnionArm)> {
        match self.fitting(put, to).as_slice() {
            [found] => Some(*found),
            _ => None,
        }
    }

    pub(crate) fn mistake(&self, rule: Rule, at: Token, message: &str) {
        let found = error(rule, self.file, at, message.to_string());
        self.mistakes.borrow_mut().push(found);
    }

    /// 受ける側の型 `to` の位置 `position` に書いた `put` の、型の誤り。返すのは、中を確かめるか。
    pub(crate) fn judged(
        &self,
        put: &Put<'_>,
        to: &Type,
        position: Position,
        at: &dyn Fn() -> Token,
    ) -> bool {
        if missing(to) {
            return false;
        }
        if self.fitting(put, Some(to)).len() > 1 {
            // 代わりの型には、どの値も当てはまるので、アームが二つ以上に見える
            if self.unsure(to, &mut Vec::new()) {
                return false;
            }
            let message = "値が、union の二つ以上のアームに当てはまる";
            self.mistake(Rule::TypeReq19, at(), message);
            return false;
        }
        if self.fits(put, to, true) {
            return true;
        }
        if matches!(put, Put::Atom(Atom::Record(_))) && self.model(to).is_some() {
            return true;
        }
        let scalar = match bare(to) {
            Type::Ref(pointed) => matches!(self.firsts.get(&pointed.target), Some(Decl::Scalar(_))),
            _ => false,
        };
        let plain = matches!(self.known(put), Some(Type::Core(_) | Type::Literal(_)));
        match position {
            Position::Subject => {
                let message = "アームの中の型の値が、引数の型に当てはまらない";
                self.mistake(Rule::MatchReq4, at(), message);
            }
            Position::Return => {
                let message = "`return` の式が、返す型に当てはまらない";
                self.mistake(Rule::TypeReq3, at(), message);
            }
            Position::Arg | Position::Body if scalar && plain => {
                let message = "scalar の位置に、scalar でない型の値を書いている";
                self.mistake(Rule::TypeReq1, at(), message);
            }
            Position::Entry => {
                let message = "式が、入れる先の型に当てはまらない";
                self.mistake(Rule::TypeReq16, at(), message);
            }
            Position::Fallback => {
                let message = "`??` の右が、左の型に当てはまらない";
                self.mistake(Rule::TypeReq22, at(), message);
            }
            Position::Body => {
                let message = "アームの本体が、受ける側の型に当てはまらない";
                self.mistake(Rule::TypeReq8, at(), message);
            }
            Position::Arg => {
                let message = "値が、受ける側の型に当てはまらない";
                self.mistake(Rule::TypeReq4, at(), message);
            }
        }
        false
    }

    /// 型 `to` の位置に置いた値 `atom` の、欠けている道を、`found` に足す。`path` は、その値までの道。
    fn lacking(
        &self,
        atom: &Atom,
        to: &Type,
        path: &[String],
        bound: &[BoundPosition],
        found: &mut Vec<String>,
    ) {
        let target = match self.slot(&Put::Atom(atom), Some(to)) {
            Some((_, arm)) => &arm.type_,
            None => to,
        };
        match atom {
            Atom::Record(record) => {
                self.lacking_fields(&record.fields, target, path, bound, found);
            }
            Atom::List(list) => {
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (at, item) in list.items.iter().enumerate() {
                    let mut path = path.to_vec();
                    if let Some(last) = path.last_mut() {
                        last.push_str(&format!("[{at}]"));
                    }
                    self.lacking(&item.value, &inner.of, &path, bound, found);
                }
            }
            _ => {}
        }
    }

    /// 型 `to` の model の、項目 `given` を書いたレコードの、欠けている道を、`found` に足す。
    fn lacking_fields(
        &self,
        given: &[RecordField],
        to: &Type,
        path: &[String],
        bound: &[BoundPosition],
        found: &mut Vec<String>,
    ) {
        let Some(model) = self.model(to) else {
            return;
        };
        for field in &model.fields {
            let mut path = path.to_vec();
            path.push(field.name.clone());
            match given.iter().find(|each| each.name == field.name) {
                Some(given) => self.lacking(&given.value, &field.type_, &path, bound, found),
                None => self.unwritten(&field.type_, &path, bound, found),
            }
        }
    }

    /// 書いていない、型 `to` の引数か項目の、欠けている道を、`found` に足す。中を `bind` が埋める、省略可能なものは、
    /// 配線が値を作るので、空のレコードとして見る。
    fn unwritten(
        &self,
        to: &Type,
        path: &[String],
        bound: &[BoundPosition],
        found: &mut Vec<String>,
    ) {
        if bound.iter().any(|position| position.path == path) || missing(to) {
            return;
        }
        if !matches!(to, Type::Optional(_)) {
            found.push(path.join("."));
        } else if bound.iter().any(|position| position.path.starts_with(path)) {
            self.lacking_fields(&[], to, path, bound, found);
        }
    }

    /// 呼び出しの引数の外の値 `written`（IR は `atom`）の中の、最も外のレコードごとの、BIND_REQ4。
    fn filled(&self, written: &tree::Atom, atom: &Atom, to: Option<&Type>) {
        let Some(to) = to else { return };
        match (written.terms.as_slice(), atom) {
            ([tree::Primary::Record(_)], Atom::Record(_)) => {
                let mut found = Vec::new();
                self.lacking(atom, to, &[], &[], &mut found);
                if !found.is_empty() {
                    let message = format!("レコードの、必須の項目 {} が、ない", found.join("、"));
                    self.mistake(Rule::BindReq4, value_token(written), &message);
                }
            }
            ([tree::Primary::List(written)], Atom::List(list)) => {
                let target = match self.slot(&Put::Atom(atom), Some(to)) {
                    Some((_, arm)) => &arm.type_,
                    None => to,
                };
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (written, item) in written.items.iter().zip(&list.items) {
                    self.filled(written, &item.value, Some(&inner.of));
                }
            }
            _ => {}
        }
    }

    /// 相手の引数 `params`（型は `taken`）のうち、`args` でも `bound` でも埋まっていないものの、BIND_REQ4。
    fn unfilled(
        &self,
        params: &[String],
        taken: &dyn Fn(&str) -> Option<Type>,
        args: &[CallArg],
        bound: &[BoundPosition],
        at: Token,
    ) {
        let mut found = Vec::new();
        for param in params {
            let Some(type_) = taken(param) else { continue };
            let path = [param.clone()];
            match args.iter().find(|arg| &arg.param == param) {
                Some(arg) => self.lacking(&arg.value, &type_, &path, bound, &mut found),
                None => self.unwritten(&type_, &path, bound, &mut found),
            }
        }
        if !found.is_empty() {
            let message = format!(
                "必須の入力 {} が、明示でも `bind` でも、埋まっていない",
                found.join("、")
            );
            self.mistake(Rule::BindReq4, at, &message);
        }
    }

    /// 受ける側の型 `to` の位置 `position` に書いた値 `written`（IR は `atom`）と、その中の、型の誤り。
    fn check(&self, written: &tree::Atom, atom: &Atom, to: Option<&Type>, position: Position) {
        let Some(to) = to else { return };
        let put = Put::Atom(atom);
        if !self.judged(&put, to, position, &|| value_token(written)) {
            return;
        }
        let target = match self.slot(&put, Some(to)) {
            Some((_, arm)) => &arm.type_,
            None => to,
        };
        match (written.terms.as_slice(), atom) {
            ([tree::Primary::Record(written)], Atom::Record(record)) => {
                let Some(model) = self.model(target) else {
                    return;
                };
                let fields = written.fields.iter().zip(&record.fields);
                for (at, (written, field)) in fields.enumerate() {
                    let name = &field.name;
                    let earlier = record.fields[..at].iter().any(|each| &each.name == name);
                    let found = model.fields.iter().find(|each| &each.name == name);
                    match (earlier, found, &written.value) {
                        (true, ..) => {
                            let message = format!("項目 `{name}` を、二度書いている");
                            self.mistake(Rule::TypeReq6, written.name.clone(), &message);
                        }
                        (false, None, _) if self.open(model) => {}
                        (false, None, _) => {
                            let message =
                                format!("model `{}` に、項目 `{name}` がない", model.name);
                            self.mistake(Rule::TypeReq5, written.name.clone(), &message);
                        }
                        (false, Some(found), Some(value)) => {
                            self.check(value, &field.value, Some(&found.type_), Position::Arg);
                        }
                        (false, Some(found), None) => {
                            let at = || written.name.clone();
                            let put = Put::Atom(&field.value);
                            self.judged(&put, &found.type_, Position::Arg, &at);
                        }
                    }
                }
            }
            ([tree::Primary::List(written)], Atom::List(list)) => {
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (written, item) in written.items.iter().zip(&list.items) {
                    self.check(written, &item.value, Some(&inner.of), Position::Arg);
                }
            }
            _ => {}
        }
    }

    /// `put` が、型 `to` に当てはまるか。`nested` は、`to` の union のアームに、入れてよいか: アームの型そのものに
    /// 当てはめるときだけ、偽（union の中の union へは、`ArmRef` 一つで、入り方を書けない）。
    pub(crate) fn fits(&self, put: &Put<'_>, to: &Type, nested: bool) -> bool {
        if missing(to) {
            return true;
        }
        let entering = || nested && self.slot(put, Some(to)).is_some();
        match put {
            Put::Atom(Atom::None(_)) => matches!(to, Type::Optional(_)),
            Put::Atom(Atom::Record(record)) => match self.model(to) {
                Some(model) => record.fields.iter().all(|field| {
                    let found = model.fields.iter().find(|each| each.name == field.name);
                    match found {
                        Some(found) => self.fits(&Put::Atom(&field.value), &found.type_, true),
                        None => self.open(model),
                    }
                }),
                None => entering(),
            },
            Put::Atom(Atom::List(list)) => match bare(to) {
                Type::Array(inner) => list
                    .items
                    .iter()
                    .all(|item| self.fits(&Put::Atom(&item.value), &inner.of, true)),
                _ => entering(),
            },
            _ => match self.known(put) {
                // union の中の union へは、入らない: アームの型が union なら、等しい型の値だけが、当てはまる。
                Some(type_) if !nested && self.united(to) => {
                    same(widened(&type_), to) || same(widened(&type_), bare(to))
                }
                Some(type_) => self.subset(&type_, to) || entering(),
                None => true,
            },
        }
    }

    fn arm_ref(found: Option<(&Union, &UnionArm)>) -> Option<ArmRef> {
        found.map(|(union, arm)| ArmRef {
            union: union.name.clone(),
            arm: arm.name.clone(),
        })
    }

    /// 書いた順に、最初の、ほかのどの型も、その部分集合になる型。なければ、絞り込みを外して、同じ探し方。
    fn widest(&self, types: &[Type]) -> Option<Type> {
        let widest = |types: &[Type]| {
            let mut each = types.iter().enumerate();
            let found = each.find(|(at, whole)| {
                let mut others = types.iter().enumerate();
                others.all(|(other, part)| other == *at || self.subset(part, whole))
            });
            found.map(|(_, type_)| type_.clone())
        };
        let plain: Vec<Type> = types.iter().map(unnarrowed).collect();
        widest(types).or_else(|| widest(&plain))
    }

    /// `none` と並べた型 `found`。
    fn with_none(found: Type) -> Type {
        match &found {
            Type::Optional(_) => found,
            Type::Case(narrowed) if matches!(narrowed.of, Type::Optional(_)) => narrowed.of.clone(),
            _ => optional(found),
        }
    }

    /// 並びの要素の、そろえた型。
    fn aligned(&self, parts: Vec<Part>) -> Option<Type> {
        let mut absent = false;
        let mut types = Vec::new();
        for part in parts {
            match part {
                Part::Typed(type_) | Part::Plain(type_) => types.push(type_),
                Part::Absent => absent = true,
                Part::Record | Part::Loose(_) | Part::Void | Part::Untyped | Part::Skipped => {
                    return None
                }
            }
        }
        let found = self.widest(&types)?;
        Some(if absent {
            Self::with_none(found)
        } else {
            found
        })
    }

    /// 値の `match` の、アームの本体の型が、そろわないか。`placed` は、その `match` の位置が、受ける側の型を持つか。
    fn uneven(&self, parts: &[Part], placed: bool) -> bool {
        let (mut void, mut valued) = (false, false);
        let (mut typed, mut plain) = (Vec::new(), Vec::new());
        for part in parts {
            match part {
                Part::Untyped => return false,
                Part::Skipped => continue,
                Part::Void => void = true,
                Part::Typed(type_) => typed.push(type_.clone()),
                Part::Plain(type_) => plain.push(type_),
                Part::Record | Part::Loose(_) | Part::Absent => {}
            }
            valued |= !matches!(part, Part::Void);
        }
        if void || placed {
            return void && valued;
        }
        match (typed.is_empty(), plain.first()) {
            (false, _) => self.widest(&typed).is_none(),
            (true, Some(first)) => plain.iter().any(|each| !same(each, first)),
            (true, None) => false,
        }
    }

    /// 値の `match` の、アームの本体から決めた型。
    fn settled(&self, parts: Vec<Part>) -> Option<Type> {
        let (mut absent, mut records) = (false, false);
        let (mut typed, mut plain, mut loose) = (Vec::new(), Vec::new(), Vec::new());
        for part in parts {
            match part {
                Part::Typed(type_) => typed.push(type_),
                Part::Plain(type_) => plain.push(type_),
                Part::Record => records = true,
                Part::Loose(atom) => loose.push(atom),
                Part::Absent => absent = true,
                Part::Skipped => {}
                Part::Void | Part::Untyped => return None,
            }
        }
        let found = match (typed.is_empty(), plain.first()) {
            (false, _) => {
                let found = self.widest(&typed)?;
                let fit = |atom: &Atom| self.fits(&Put::Atom(atom), &found, true);
                if plain.is_empty() && !records && loose.iter().all(fit) {
                    found
                } else {
                    unnarrowed(&found)
                }
            }
            (true, Some(first)) => {
                if plain.iter().any(|each| !same(each, first)) {
                    return None;
                }
                first.clone()
            }
            (true, None) => return None,
        };
        Some(if absent {
            Self::with_none(found)
        } else {
            found
        })
    }

    /// 受ける側の型 `to` の位置の値に、並びの型と、中の `arm` を入れる。返すのは、その位置の、入るアーム。
    fn place(&self, atom: &mut Atom, to: Option<&Type>) -> Option<ArmRef> {
        let slot = self.slot(&Put::Atom(atom), to);
        let target = match slot {
            Some((_, arm)) => Some(&arm.type_),
            None => to,
        };
        match atom {
            Atom::Record(record) => {
                let model = target.and_then(|target| self.model(target));
                for field in &mut record.fields {
                    let found = model
                        .and_then(|model| model.fields.iter().find(|each| each.name == field.name));
                    field.arm = self.place(&mut field.value, found.map(|found| &found.type_));
                }
            }
            Atom::List(list) => match target.map(bare) {
                Some(array @ Type::Array(inner)) => {
                    for item in &mut list.items {
                        item.arm = self.place(&mut item.value, Some(&inner.of));
                    }
                    list.type_ = array.clone();
                }
                _ => {
                    // 要素の型をそろえる前に、中の並びの型を決める。
                    for item in &mut list.items {
                        self.place(&mut item.value, None);
                    }
                    let parts = list
                        .items
                        .iter()
                        .map(|item| Self::part(&item.value, self.atom_type(&item.value)));
                    let of = self.aligned(parts.collect());
                    let array = of.map(|of| Type::Array(Box::new(ArrayType { of })));
                    list.type_ = array.unwrap_or_else(missing_type);
                }
            },
            _ => {}
        }
        Self::arm_ref(slot)
    }

    /// `??` の左の、省略できる型の、中の型。
    fn present(&self, value: &Atom) -> Option<Type> {
        match self.atom_type(value).as_ref().map(widened) {
            Some(Type::Optional(inner)) => Some(inner.of.clone()),
            _ => None,
        }
    }

    /// `??` の型。`inner` は、左の、中の型。
    fn coalesced(&self, inner: Option<Type>, fallback: &Atom) -> Type {
        let Some(inner) = inner else {
            return missing_type();
        };
        let absent = matches!(fallback, Atom::None(_))
            || matches!(
                self.atom_type(fallback).as_ref().map(widened),
                Some(Type::Optional(_))
            );
        if absent {
            optional(inner)
        } else {
            inner
        }
    }

    /// アームの中の型を持つ対象ごとの、state と、絞り込める値と、アームの中の型。
    fn arm_types(
        &self,
        classify: &str,
        cases: &[String],
        else_: bool,
        over: &Over,
    ) -> Vec<(Option<String>, Option<Key>, Type)> {
        if cases.is_empty() {
            return Vec::new();
        }
        if classify == "nullable" {
            let (Over::Value(key, Some(outer)), [case]) = (over, cases) else {
                return Vec::new();
            };
            return match (case.as_str(), widened(outer)) {
                ("Some", Type::Optional(inner)) => vec![(None, key.clone(), inner.of.clone())],
                _ => Vec::new(),
            };
        }
        let Some(Decl::Classify(declared)) = self.firsts.get(classify) else {
            return Vec::new();
        };
        let received: Option<Vec<&ClassifyCase>> = cases
            .iter()
            .map(|case| declared.cases.iter().find(|each| &each.name == case))
            .collect();
        // どのケースも持つ、同じ型。`state` は、状態の分類の、その state。
        let aligned = |state: Option<&String>| -> Option<Type> {
            if else_ && cases.len() > 1 {
                return None;
            }
            let mut found: Option<&Type> = None;
            for case in received.as_ref()? {
                let mut typings = case.as_.iter().filter(|each| each.state.as_ref() == state);
                let first = typings.next()?;
                let all = std::iter::once(first).chain(typings);
                for typing in all {
                    if found.is_some_and(|found| !same(found, &typing.type_)) {
                        return None;
                    }
                    found = Some(&typing.type_);
                }
            }
            found.cloned()
        };
        match (&declared.subject, over) {
            (ClassifySubject::States(subject), Over::Owned) => {
                let mut found = Vec::new();
                for state in &subject.states {
                    let Some(Decl::State(decl)) = self.firsts.get(state) else {
                        continue;
                    };
                    let root = Root::State(state.clone());
                    let Some(outer) = self.rooted(&root, Some(held(&decl.type_)), &[]) else {
                        continue;
                    };
                    let Some(type_) = aligned(Some(state)) else {
                        continue;
                    };
                    if same(&outer, &type_) || self.subset(&outer, &type_) {
                        continue;
                    }
                    found.push((Some(state.clone()), Some((root, Vec::new())), type_));
                }
                found
            }
            (ClassifySubject::Type(_) | ClassifySubject::Op(_), Over::Value(key, Some(outer))) => {
                let wide = widened(outer);
                let cased = |of: Type| {
                    Type::Case(Box::new(CaseType {
                        classify: classify.to_string(),
                        cases: cases.to_vec(),
                        of,
                    }))
                };
                let inner = match aligned(None) {
                    Some(type_ @ Type::Case(_)) => type_,
                    Some(type_) if missing(&type_) => cased(type_),
                    Some(type_) if self.subset(wide, &type_) => cased(wide.clone()),
                    Some(type_) => cased(type_),
                    None => cased(wide.clone()),
                };
                if same(outer, &inner) {
                    Vec::new()
                } else {
                    vec![(None, key.clone(), inner)]
                }
            }
            _ => Vec::new(),
        }
    }

    /// 宣言 `entry` を指す名前 `name` を、参照にする。
    fn refer(&self, name: Token, entry: &Entry) {
        self.referred.borrow_mut().push(Reference {
            file: self.file.to_string(),
            name,
            target: Declared {
                file: entry.file.clone(),
                namespace: entry.namespace.clone(),
                name: entry.name.clone(),
            },
            local: false,
        });
    }

    /// 見えている名前 `name` を、それを宣言した字句への参照にする（ANALYZER_REQ111）。
    fn refer_local(&self, name: Token) {
        let local = self.at(&name.text).map(|at| &self.locals[at]);
        if let Some(declared) = local.and_then(|local| local.declared.clone()) {
            self.referred.borrow_mut().push(Reference {
                file: self.file.to_string(),
                name,
                target: Declared {
                    file: self.file.to_string(),
                    namespace: self.namespace.to_string(),
                    name: declared,
                },
                local: true,
            });
        }
    }

    /// 名前 `name` の全体が指す宣言を、参照にする。
    fn refer_whole(&self, name: Token) {
        if let Lookup::Found(entry) = self.names.index().lookup(&name, self.namespace) {
            self.refer(name, entry);
        }
    }

    /// 書いた順の、宣言を指した名前。
    fn referred(&self) -> Vec<Reference> {
        let mut found = self.referred.take();
        let place = |each: &Reference| (each.name.range.start.line, each.name.range.start.col);
        found.sort_by_key(place);
        found.dedup_by_key(|each| place(each));
        found
    }

    /// 名前 `name` の全体が指す宣言。
    fn looked(&self, name: &Token) -> Looked {
        match self.names.index().lookup(name, self.namespace) {
            Lookup::Found(entry) if self.names.hidden_from(self.file, entry) => Looked::Nothing,
            Lookup::Found(entry) => match entry.sort {
                Some(sort) => Looked::Decl(Pointed {
                    sort,
                    name: fqn(&entry.namespace, &entry.name.text),
                    foreign: entry.namespace != self.namespace,
                }),
                None => Looked::Unsettled,
            },
            Lookup::Ambiguous => Looked::Unsettled,
            _ => Looked::Nothing,
        }
    }

    /// 名前の、宣言の部分: 宣言を指す先頭のうち、いちばん短いもの。
    fn declared(&self, token: &Token, path: &[String]) -> Rooted {
        // 修飾した名前の、最初の要素は、名前空間の名前として先に読むので、同じ名前の宣言を、指さない。
        let spaced = path.len() > 1 && self.names.index().is_namespace(&path[0]);
        for taken in usize::from(spaced) + 1..=path.len() {
            match self.looked(&piece(token, 0, taken)) {
                Looked::Decl(pointed) => return Rooted::Decl(pointed, taken),
                Looked::Unsettled => return Rooted::Unsettled,
                Looked::Nothing => {}
            }
        }
        Rooted::Nothing
    }

    /// 宣言 `pointed` の先の、最初の要素 `first` が、辿れるか。
    fn stepped(&self, pointed: &Pointed, first: &str) -> bool {
        match (pointed.sort, self.seen.get(&pointed.name)) {
            (Sort::Arms, Some(Seen::Arms(arms))) => arms.iter().any(|(arm, _)| arm == first),
            (Sort::Classify | Sort::Raised | Sort::States, Some(Seen::Classify(cases))) => {
                cases.iter().any(|(case, _)| case == first)
            }
            (Sort::State, _) => matches!(first, "post" | "put" | "delete"),
            _ => false,
        }
    }

    /// 名前 `token` の、要素 `taken` 個の宣言の部分の後ろにある、辿れない最初の要素の診断。返すのは、診断にしたか。
    fn untraversed(&self, token: &Token, pointed: &Pointed, taken: usize) -> bool {
        let rest = token.text.split('.').count() - taken;
        let first = token.text.split('.').nth(taken);
        let lost = match first {
            None => return false,
            Some(first) if !self.stepped(pointed, first) => taken,
            Some(_) if rest > 1 => taken + 1,
            Some(_) => return false,
        };
        let element = piece(token, lost, lost + 1);
        let message = format!(
            "{} の先に、要素 {} は、辿れない",
            piece(token, 0, lost).text,
            element.text
        );
        self.mistake(Rule::ResReq3, element, &message);
        true
    }

    fn unfound(&self, token: &Token) {
        let message = format!("{} が、見つからない", token.text);
        self.mistake(Rule::ResReq1, token.clone(), &message);
    }

    fn unaccepted(&self, token: &Token) {
        let message = format!("この位置に、{} は、書けない", token.text);
        self.mistake(Rule::ResReq4, token.clone(), &message);
    }

    /// DEC_REQ19: 型を持たない `decorator fn` の引数で始まる名前か。
    fn untyped(&self, head: &str, token: &Token) -> bool {
        if !self.untyped.iter().any(|name| name == head) {
            return false;
        }
        let message = format!(
            "デコレータの引数 {head} は、型を一つ書いた値の引数でないので、本体では読めない"
        );
        self.mistake(Rule::DecReq19, piece(token, 0, 1), &message);
        true
    }

    /// ANALYZER_REQ92: 包む相手の呼び出しの、引数と、書いた所。
    fn proceeded(&self, call: &tree::Call) {
        if let Some(first) = call.args.first() {
            let message = format!(
                "包んだ関数の呼び出し {}() に、引数は書かない",
                call.name.text
            );
            self.mistake(Rule::DecReq15, value_token(first), &message);
        }
        let at = Token {
            text: call.name.text.clone(),
            range: call.range.clone(),
        };
        if self.confined > 0 {
            let message = format!(
                "包んだ関数の呼び出し {}() は、for と disjoint の中には書けない",
                call.name.text
            );
            return self.mistake(Rule::DecReq15, at, &message);
        }
        let misplaced = self
            .tries
            .iter()
            .any(|first| first.as_ref() != Some(&call.range));
        if misplaced {
            let message = format!(
                "包んだ関数の呼び出し {}() は、catch のブロックには書けず、try のブロックなら、その最初の文",
                call.name.text
            );
            self.mistake(Rule::DecReq15, at, &message);
        }
    }

    /// ANALYZER_REQ81 の、値の位置の名前。
    fn value_name(&self, token: &Token) {
        let path: Vec<String> = elements(&token.text).map(str::to_string).collect();
        if self.wrapped == Some(path[0].as_str()) {
            let message = format!("包んだ関数の引数 {} は、呼び出しとしてだけ書ける", path[0]);
            return self.mistake(Rule::DecReq15, piece(token, 0, 1), &message);
        }
        if self.untyped(&path[0], token) {
            return;
        }
        if self.local(&path[0]).is_some() {
            return;
        }
        let (pointed, taken) = match self.declared(token, &path) {
            Rooted::Unsettled => return,
            Rooted::Nothing => return self.unfound(token),
            Rooted::Decl(pointed, taken) => (pointed, taken),
        };
        match pointed.sort {
            Sort::State | Sort::Ambient => {
                if pointed.foreign {
                    let (rule, kind) = match pointed.sort {
                        Sort::State => (Rule::ResReq5, "state"),
                        _ => (Rule::ResReq10, "ambient の値"),
                    };
                    let message = format!("別の名前空間の{kind} {} は、読めない", pointed.name);
                    self.mistake(rule, piece(token, 0, taken), &message);
                }
                return;
            }
            _ => {}
        }
        if self.untraversed(token, &pointed, taken) {
            return;
        }
        if let (Sort::Arms, Some(Seen::Arms(arms)), Some(last)) =
            (pointed.sort, self.seen.get(&pointed.name), path.get(taken))
        {
            let valued = arms
                .iter()
                .any(|(arm, value)| arm == last && value.is_some());
            if !valued {
                let message = format!(
                    "アーム {} は、型が、リテラルの型でないので、値にならない",
                    token.text
                );
                self.mistake(Rule::ResReq9, token.clone(), &message);
            }
            return;
        }
        self.unaccepted(token);
    }

    /// ANALYZER_REQ81 の、呼び出しの名前。
    fn called_name(&self, token: &Token) {
        let path: Vec<String> = elements(&token.text).map(str::to_string).collect();
        if self.wrapped == Some(path[0].as_str()) || self.untyped(&path[0], token) {
            return;
        }
        if self.local(&path[0]).is_some() {
            let atom = self.name_atom(token);
            self.reach(token, &atom);
            if self.atom_type(&atom).is_some_and(|found| !missing(&found)) {
                self.unaccepted(token);
            }
            return;
        }
        let (pointed, taken) = match self.declared(token, &path) {
            Rooted::Unsettled => return,
            Rooted::Nothing => return self.unfound(token),
            Rooted::Decl(pointed, taken) => (pointed, taken),
        };
        if self.untraversed(token, &pointed, taken) {
            return;
        }
        let rest = path.len() - taken;
        match pointed.sort {
            Sort::Op | Sort::Read | Sort::Effect => {
                let implicit = match self.firsts.get(&pointed.name) {
                    Some(Decl::Op(decl)) => decl.implicit,
                    Some(Decl::Read(decl)) => decl.implicit,
                    Some(Decl::Effect(decl)) => decl.implicit,
                    _ => false,
                };
                if implicit {
                    self.unaccepted(token);
                }
            }
            Sort::State if rest == 1 => {
                if pointed.foreign {
                    let message =
                        format!("別の名前空間の state {} の操作は、呼べない", pointed.name);
                    self.mistake(Rule::ResReq5, token.clone(), &message);
                }
            }
            _ => self.unaccepted(token),
        }
    }

    fn pointed(&self, name: &Token) -> Option<(Sort, String)> {
        match self.looked(name) {
            Looked::Decl(pointed) => Some((pointed.sort, pointed.name)),
            _ => None,
        }
    }

    fn name_atom(&self, token: &Token) -> Atom {
        let path: Vec<String> = elements(&token.text).map(str::to_string).collect();
        let span = self.span(&token.range);
        let written = |path| {
            Atom::Name(NameAtom {
                path,
                span: span.clone(),
            })
        };
        if self.local(&path[0]).is_some() {
            self.refer_local(piece(token, 0, 1));
        }
        match self.local(&path[0]) {
            Some(true) if path.len() > 1 => {
                let inner = self.caught.iter().rev().find(|each| each.name == path[0]);
                let atom = CaughtAtom {
                    name: path[0].clone(),
                    exceptions: inner
                        .map(|found| found.exceptions.clone())
                        .unwrap_or_default(),
                    path: path[1..].to_vec(),
                    span,
                };
                return Atom::Caught(atom);
            }
            Some(_) => return written(path),
            None => {}
        }
        let spaced = path.len() > 1 && self.names.index().is_namespace(&path[0]);
        let declared = (usize::from(spaced) + 1..=path.len()).find_map(|taken| {
            let head = Token {
                text: path[..taken].join("."),
                ..token.clone()
            };
            Some((self.pointed(&head)?, taken))
        });
        let Some(((sort, name), taken)) = declared else {
            return written(path);
        };
        let rest = path[taken..].to_vec();
        let part = || piece(token, 0, taken);
        match (sort, self.seen.get(&name)) {
            (Sort::State, _) => {
                self.refer_whole(part());
                Atom::State(StateAtom {
                    state: name,
                    path: rest,
                    span,
                })
            }
            (Sort::Ambient, _) => {
                self.refer_whole(part());
                Atom::Ambient(AmbientAtom {
                    ambient: name,
                    path: rest,
                    span,
                })
            }
            (Sort::Arms, Some(Seen::Arms(arms))) if rest.len() == 1 => {
                let arm = arms.iter().find(|(arm, _)| arm == &rest[0]);
                match arm.and_then(|(_, value)| value.clone()) {
                    Some(literal) => {
                        self.refer_whole(part());
                        Atom::Literal(LiteralAtom { literal, span })
                    }
                    None => written(path),
                }
            }
            _ => written(path),
        }
    }

    fn primary(&self, primary: &tree::Primary) -> Atom {
        match primary {
            tree::Primary::Path(token) => {
                self.value_name(token);
                let atom = self.name_atom(token);
                self.unread(token, &atom);
                self.reach(token, &atom);
                atom
            }
            tree::Primary::Literal(token) => Atom::Literal(LiteralAtom {
                literal: if lexeme(&token.text) == Lexeme::Duration {
                    Literal::Duration(DurationLiteral {
                        value: duration_nanos(&token.text),
                    })
                } else {
                    literal(token)
                },
                span: self.span(&token.range),
            }),
            tree::Primary::None(token) => Atom::None(NoneAtom {
                span: self.span(&token.range),
            }),
            tree::Primary::Record(record) => Atom::Record(RecordAtom {
                fields: record
                    .fields
                    .iter()
                    .map(|field| RecordField {
                        name: field.name.text.clone(),
                        value: match &field.value {
                            Some(value) => self.atom(value),
                            None => {
                                self.value_name(&field.name);
                                let atom = self.name_atom(&field.name);
                                self.unread(&field.name, &atom);
                                atom
                            }
                        },
                        arm: None,
                    })
                    .collect(),
                span: self.span(&record.range),
            }),
            tree::Primary::List(list) => Atom::List(ListAtom {
                type_: missing_type(),
                items: list
                    .items
                    .iter()
                    .map(|item| ListItem {
                        value: self.atom(item),
                        arm: None,
                    })
                    .collect(),
                span: self.span(&list.range),
            }),
        }
    }

    fn terms(&self, terms: &[tree::Primary]) -> Atom {
        let [first, rest @ ..] = terms else {
            unreachable!("an atom has a term")
        };
        let Some(last) = rest.last() else {
            return self.primary(first);
        };
        let mut value = self.primary(first);
        self.place(&mut value, None);
        let inner = self.present(&value);
        if inner.is_none() && self.known(&Put::Atom(&value)).is_some() {
            let at = value_token(&tree::Atom {
                terms: vec![first.clone()],
            });
            self.mistake(Rule::TypeReq22, at, "`??` の左が、省略できる型でない");
        }
        let mut fallback = self.terms(rest);
        let arm = self.place(&mut fallback, inner.as_ref());
        if let Some(inner) = &inner {
            let written = tree::Atom {
                terms: rest.to_vec(),
            };
            let to = optional(inner.clone());
            self.check(&written, &fallback, Some(&to), Position::Fallback);
            self.filled(&written, &fallback, Some(&to));
        }
        Atom::Coalesce(Box::new(CoalesceAtom {
            type_: self.coalesced(inner, &fallback),
            value,
            fallback,
            arm,
            span: span(
                self.file,
                &primary_range(first).start,
                &primary_range(last).end,
            ),
        }))
    }

    fn atom(&self, atom: &tree::Atom) -> Atom {
        self.terms(&atom.terms)
    }

    /// 受ける側の型 `to` の位置に書いた値と、その入るアーム。
    fn put(&self, atom: &tree::Atom, to: Option<&Type>) -> (Atom, Option<ArmRef>) {
        let mut atom = self.atom(atom);
        let arm = self.place(&mut atom, to);
        (atom, arm)
    }

    /// `taken` は、相手の引数の型。`checked` は、引数の型と数を、確かめるか。
    fn args(
        &self,
        written: &[tree::Atom],
        params: &[String],
        taken: &dyn Fn(&str) -> Option<Type>,
        checked: bool,
    ) -> Vec<CallArg> {
        let extra = written.get(params.len());
        let mut params = params.iter();
        let found = written
            .iter()
            .map(|written| {
                let param = params.next();
                let to = param.and_then(|param| taken(param));
                let (value, arm) = self.put(written, to.as_ref());
                let key = self.rooting(&value);
                let key = key.map(|(root, _, path)| (root, path.to_vec()));
                let position = match (&self.subject, key) {
                    (Some(subject), Some(key)) if subject == &key => Position::Subject,
                    _ => Position::Arg,
                };
                if checked {
                    self.check(written, &value, to.as_ref(), position);
                }
                CallArg {
                    param: match param {
                        Some(param) => param.clone(),
                        None => MISSING_PARAM.to_string(),
                    },
                    value,
                    arm,
                }
            })
            .collect();
        if let (true, Some(extra)) = (checked, extra) {
            let message = "引数が、相手の引数より多い";
            self.mistake(Rule::TypeReq4, value_token(extra), message);
        }
        found
    }

    /// 宣言 `name` の、引数 `param` の型。
    fn taken(&self, name: &str, param: &str) -> Option<Type> {
        let params = match self.firsts.get(name)? {
            Decl::Op(decl) => &decl.params,
            Decl::Read(decl) => &decl.params,
            Decl::Effect(decl) => &decl.params,
            Decl::Exception(decl) => &decl.params,
            _ => return None,
        };
        let found = params.iter().find(|each| each.name == param)?;
        Some(found.type_.clone())
    }

    /// 呼び出し先と、相手の引数の名前。
    fn callee(&self, name: &Token) -> (Callee, Vec<String>) {
        let missing = || {
            let op = MISSING_FN.to_string();
            (Callee::Op(OpCallee { op }), Vec::new())
        };
        if self.wrapped == Some(name.text.as_str()) {
            return (Callee::Proceed(ProceedCallee {}), Vec::new());
        }
        self.called_name(name);
        let first = elements(&name.text).next().unwrap_or_default();
        if self.local(first).is_some() {
            return missing();
        }
        if let Some((sort, pointed)) = self.pointed(name) {
            let taken = match self.seen.get(&pointed) {
                Some(Seen::Op(params, _) | Seen::Taking(params)) => params.clone(),
                _ => Vec::new(),
            };
            if matches!(sort, Sort::Op | Sort::Read | Sort::Effect) {
                self.refer_whole(name.clone());
            }
            match sort {
                Sort::Op => return (Callee::Op(OpCallee { op: pointed }), taken),
                Sort::Read => return (Callee::Read(ReadCallee { read: pointed }), taken),
                Sort::Effect => {
                    let effect = EffectRef::Named(NamedEffect { effect: pointed });
                    return (Callee::Effect(EffectCallee { effect }), taken);
                }
                _ => {}
            }
        }
        if let (state, Some(operation)) = operated(name) {
            let shown = |entry: &&crate::headed::Entry| !self.names.hidden_from(self.file, entry);
            let found = target(self.names, &state, self.namespace, Place::State);
            if let Some(state) = found.filter(shown) {
                let taken = match operation {
                    Operation::Delete => Vec::new(),
                    _ => vec!["value".to_string()],
                };
                let before = elements(&name.text).count() - 1;
                self.refer(piece(name, 0, before), state);
                let state = fqn(&state.namespace, &state.name.text);
                let effect = EffectRef::Direct(DirectEffect { state, operation });
                return (Callee::Effect(EffectCallee { effect }), taken);
            }
        }
        missing()
    }

    fn call(&self, call: &tree::Call) -> Call {
        let (callee, params) = self.callee(&call.name);
        if matches!(callee, Callee::Proceed(_)) {
            self.proceeded(call);
        }
        let taken = |param: &str| match &callee {
            Callee::Op(callee) => self.taken(&callee.op, param),
            Callee::Read(callee) => self.taken(&callee.read, param),
            Callee::Effect(callee) => match &callee.effect {
                EffectRef::Named(effect) => self.taken(&effect.effect, param),
                EffectRef::Direct(effect) => match self.firsts.get(&effect.state) {
                    Some(Decl::State(state)) => Some(state.element.clone()),
                    _ => None,
                },
            },
            Callee::Proceed(_) => None,
        };
        let checked = match &callee {
            Callee::Op(callee) => callee.op != MISSING_FN,
            Callee::Read(_) => true,
            Callee::Effect(callee) => match &callee.effect {
                EffectRef::Named(_) => true,
                // list の state の `put` と `delete` は、直には呼べない: 引数を、確かめない。
                EffectRef::Direct(effect) => !matches!(
                    (self.firsts.get(&effect.state), &effect.operation),
                    (Some(Decl::State(state)), Operation::Put | Operation::Delete)
                        if state.shape == StateShape::List
                ),
            },
            Callee::Proceed(_) => false,
        };
        let args = self.args(&call.args, &params, &taken, checked);
        let bound = match (&self.binding, &callee) {
            (Some(binding), Callee::Op(callee)) => binding.bound(self.namespace, &callee.op, &args),
            _ => Vec::new(),
        };
        if checked {
            let at = Token {
                text: call.name.text.clone(),
                range: call.range.clone(),
            };
            self.unfilled(&params, &taken, &args, &bound, at);
        }
        Call {
            callee,
            args,
            bound,
            span: self.span(&call.range),
        }
    }

    fn throw(&self, throw: &tree::Throw) -> ThrowBody {
        let name = &throw.exception;
        let (exception, caught, params) = if self.local(&name.text) == Some(true) {
            self.refer_local(name.clone());
            (String::new(), Some(name.text.clone()), Vec::new())
        } else {
            match self.looked(name) {
                Looked::Decl(pointed) if pointed.sort == Sort::Exception => {
                    let params = match self.seen.get(&pointed.name) {
                        Some(Seen::Taking(params)) => params.clone(),
                        _ => Vec::new(),
                    };
                    self.refer_whole(name.clone());
                    (pointed.name, None, params)
                }
                looked => {
                    match looked {
                        Looked::Nothing => self.unfound(name),
                        Looked::Decl(_) => self.unaccepted(name),
                        Looked::Unsettled => {}
                    }
                    (MISSING_EXCEPTION.to_string(), None, Vec::new())
                }
            }
        };
        let checked = caught.is_none() && exception != MISSING_EXCEPTION;
        let taken = |param: &str| self.taken(&exception, param);
        if caught.is_some() && !throw.args.is_empty() {
            let message = format!("受けた例外 {} の throw に、引数は、書けない", name.text);
            self.mistake(Rule::WireReq16, name.clone(), &message);
        }
        let args = self.args(&throw.args, &params, &taken, checked);
        if checked {
            let at = Token {
                text: "throw".to_string(),
                range: throw.range.clone(),
            };
            self.unfilled(&params, &taken, &args, &[], at);
        }
        ThrowBody {
            exception,
            args,
            caught,
            span: self.span(&throw.range),
        }
    }

    fn never_call(&self, call: &Call) -> bool {
        match &call.callee {
            Callee::Op(callee) => matches!(self.seen.get(&callee.op), Some(Seen::Op(_, true))),
            _ => false,
        }
    }

    fn call_holds(&self, call: &Call) -> Holds {
        match &call.callee {
            Callee::Op(callee) => match self.firsts.get(&callee.op) {
                Some(Decl::Op(op)) => match &op.returns {
                    None => Holds::Void,
                    Some(Type::Never(_)) => Holds::Never,
                    Some(_) => Holds::Value,
                },
                _ => Holds::Unsettled,
            },
            Callee::Effect(_) => Holds::Void,
            Callee::Read(_) => Holds::Value,
            Callee::Proceed(_) => Holds::Unsettled,
        }
    }

    fn match_holds(&self, found: &Match) -> Holds {
        let arms: Vec<Holds> = found
            .arms
            .iter()
            .map(|arm| match &arm.body {
                ArmBody::Throw(_) => Holds::Never,
                ArmBody::Call(body) => self.call_holds(&body.call),
                ArmBody::Atom(_) | ArmBody::None(_) => Holds::Value,
                ArmBody::Block(body) if body.never => Holds::Never,
                // `return` の、値のない式は、その式の誤り。`return` で終わらないブロックは、ブロックの形の誤り。
                ArmBody::Block(_) => Holds::Unsettled,
            })
            .collect();
        let has = |holds: Holds| arms.contains(&holds);
        if has(Holds::Value) {
            Holds::Value
        } else if has(Holds::Unsettled) {
            Holds::Unsettled
        } else if has(Holds::Void) {
            Holds::Void
        } else {
            Holds::Never
        }
    }

    fn holds(&self, expr: &Expr) -> Holds {
        match expr {
            Expr::Call(expr) => self.call_holds(&expr.call),
            Expr::Match(expr) => self.match_holds(&expr.match_),
            Expr::Atom(_) => Holds::Value,
        }
    }

    /// ANALYZER_REQ99: `into` は、値を受ける先の呼び名。返らない式は、`rejects_never` が真のときだけ、誤り。
    fn valued(&self, written: &tree::Expr, placed: &Expr, into: &str, rejects_never: bool) {
        let reason = match self.holds(placed) {
            Holds::Void => "値を持たない",
            Holds::Never if rejects_never => "決して返らない",
            _ => return,
        };
        let message = format!("{into}式は、{reason}");
        self.mistake(Rule::WireReq2, expr_token(written), &message);
    }

    fn never_match(&self, found: &Match) -> bool {
        !found.arms.is_empty()
            && found.arms.iter().all(|arm| match &arm.body {
                ArmBody::Throw(_) => true,
                ArmBody::Call(body) => self.never_call(&body.call),
                ArmBody::Block(body) => body.never,
                ArmBody::Atom(_) | ArmBody::None(_) => false,
            })
    }

    fn never_expr(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Call(expr) => self.never_call(&expr.call),
            Expr::Match(expr) => self.never_match(&expr.match_),
            Expr::Atom(_) => false,
        }
    }

    fn never(&self, statements: &[Statement]) -> bool {
        match statements.last() {
            Some(Statement::Throw(_)) => true,
            Some(Statement::Call(last)) => self.never_call(&last.call),
            Some(Statement::Match(last)) => self.never_match(&last.match_),
            _ => false,
        }
    }

    fn classify(&self, name: &Token) -> String {
        if standard_cases(&name.text).is_some() {
            return name.text.clone();
        }
        match self.looked(name) {
            Looked::Decl(pointed)
                if matches!(pointed.sort, Sort::Classify | Sort::Raised | Sort::States) =>
            {
                if pointed.sort == Sort::States && pointed.foreign {
                    let message = format!("別の名前空間の状態の分類 {} は、読めない", pointed.name);
                    self.mistake(Rule::ResReq5, name.clone(), &message);
                }
                self.refer_whole(name.clone());
                return pointed.name;
            }
            Looked::Decl(_) => self.unaccepted(name),
            Looked::Nothing => self.unfound(name),
            Looked::Unsettled => {}
        }
        MISSING_CLASSIFY.to_string()
    }

    /// 分類 `classify` のケースの名前と、その `exceptions`（宣言の順）。
    fn cases(&self, classify: &str) -> Vec<(String, Vec<String>)> {
        match standard_cases(classify) {
            Some(cases) => cases.map(|case| (case.to_string(), Vec::new())).to_vec(),
            None => match self.seen.get(classify) {
                Some(Seen::Classify(cases)) => cases.clone(),
                _ => Vec::new(),
            },
        }
    }

    /// アームが、分類のケースと合うかを確かめる（ANALYZER_REQ101）。
    fn covered(&self, classifier: &Token, classify: &str, written: &tree::MatchArms) {
        if classify == MISSING_CLASSIFY {
            return;
        }
        let declared: Vec<String> = self
            .cases(classify)
            .into_iter()
            .map(|each| each.0)
            .collect();
        let mut taken: Vec<&str> = Vec::new();
        let mut extra: Vec<&str> = Vec::new();
        for case in written.arms.iter().flat_map(|arm| &arm.cases) {
            let known = declared.contains(&case.text);
            if known && !taken.contains(&case.text.as_str()) {
                taken.push(&case.text);
            } else {
                extra.push(&case.text);
            }
        }
        let left = declared
            .iter()
            .filter(|case| !taken.contains(&case.as_str()));
        let left: Vec<&str> = left.map(String::as_str).collect();
        let open = written.rest.is_none() && written.unread.is_empty();
        let mut problems = Vec::new();
        if open && !left.is_empty() {
            problems.push(format!("足りないケース: {}", left.join("、")));
        }
        if !extra.is_empty() {
            problems.push(format!(
                "分類にないか、二度目のケース: {}",
                extra.join("、")
            ));
        }
        if !problems.is_empty() {
            let message = format!(
                "match のアームが、分類 {} のケース（{}）と合わない。{}",
                classifier.text,
                declared.join("、"),
                problems.join("。")
            );
            self.mistake(Rule::MatchReq2, classifier.clone(), &message);
        }
        if let Some(rest) = written.rest.as_ref().filter(|_| left.is_empty()) {
            let at = Token {
                text: "else".to_string(),
                range: rest.range.clone(),
            };
            let message = format!(
                "else のアームが受けるケースがない: ほかのアームが、分類 {} のケースを、すべて並べている",
                classifier.text
            );
            self.mistake(Rule::MatchReq8, at, &message);
        }
    }

    /// `valued` は、値の `match` か。`to` は、その受ける側の型（文の `match` は、持たない）。
    fn arms(
        &mut self,
        classify: &str,
        over: &Over,
        written: &tree::MatchArms,
        valued: bool,
        to: Option<&Type>,
    ) -> (Vec<MatchArm>, Vec<Part>) {
        let declared = self.cases(classify);
        let rests: Vec<&str> = match self.firsts.get(classify) {
            Some(Decl::Classify(decl)) => {
                let rests = decl.cases.iter().filter(|case| case.rest == Some(true));
                rests.map(|case| case.name.as_str()).collect()
            }
            _ => Vec::new(),
        };
        let listed: Vec<&str> = written
            .arms
            .iter()
            .flat_map(|arm| arm.cases.iter().map(|case| case.text.as_str()))
            .collect();
        let rest = declared.iter().map(|(case, _)| case.clone());
        let rest: Vec<String> = rest
            .filter(|case| !listed.contains(&case.as_str()))
            .collect();
        let named = written.arms.iter().map(|arm| {
            let cases = arm.cases.iter().map(|case| case.text.clone()).collect();
            (cases, false, &arm.body, &arm.range)
        });
        let other = written
            .rest
            .iter()
            .map(|arm| (rest.clone(), true, &arm.body, &arm.range));
        let parts: Vec<(Vec<String>, bool, &tree::ArmBody, &Range)> = named.chain(other).collect();
        let mut found = Vec::new();
        let mut bodies = Vec::new();
        for (cases, else_, body, range) in parts {
            if let Over::Caught(name) = over {
                let received = declared.iter().filter(|(case, _)| cases.contains(case));
                let exceptions = received.flat_map(|(_, exceptions)| exceptions.clone());
                self.caught.push(Caught {
                    name: name.clone(),
                    exceptions: exceptions.collect(),
                    rest: cases.iter().any(|case| rests.contains(&case.as_str())),
                    unsettled: classify == MISSING_CLASSIFY
                        || cases
                            .iter()
                            .any(|case| !declared.iter().any(|(known, _)| known == case)),
                });
            }
            let outer = self.narrowed.len();
            let mut narrowed = Vec::new();
            for (state, key, type_) in self.arm_types(classify, &cases, else_, over) {
                narrowed.push(Narrowing {
                    state,
                    type_: type_.clone(),
                });
                if let Some((root, path)) = key {
                    self.narrowed.push(Narrowed { root, path, type_ });
                }
            }
            let direct = matches!(body, tree::ArmBody::Call(_) | tree::ArmBody::Throw(_));
            self.subject = match over {
                Over::Value(Some(key), _) if direct => Some(key.clone()),
                _ => None,
            };
            let (body, arm, part) = self.arm_body(body, valued, to);
            self.subject = None;
            bodies.push(part);
            self.narrowed.truncate(outer);
            if matches!(over, Over::Caught(_)) {
                self.caught.pop();
            }
            found.push(MatchArm {
                cases,
                else_,
                body,
                narrowed,
                arm,
                span: self.span(range),
            });
        }
        (found, bodies)
    }

    /// `match` と、値の `match` の、式の型。`to` は、値の `match` を書いた位置の、受ける側の型。
    fn matched(
        &mut self,
        written: &tree::Match,
        valued: bool,
        to: Option<&Type>,
    ) -> (Match, Option<Type>) {
        let classify = self.classify(&written.classifier);
        let caught = match &written.subject {
            Some(tree::Atom { terms }) => match terms.as_slice() {
                [tree::Primary::Path(name)] if self.local(&name.text) == Some(true) => {
                    self.refer_local(name.clone());
                    Some(name.text.clone())
                }
                _ => None,
            },
            None => None,
        };
        let (subject, over) = match (caught, &written.subject) {
            (Some(name), _) => {
                let subject = MatchSubject::Caught(CaughtSubject { name: name.clone() });
                (subject, Over::Caught(name))
            }
            (None, Some(atom)) => {
                let (atom, _) = self.put(atom, None);
                let key = self.rooting(&atom);
                let key = key.map(|(root, _, path)| (root, path.to_vec()));
                let over = Over::Value(key, self.atom_type(&atom));
                (MatchSubject::Value(ValueSubject { atom }), over)
            }
            (None, None) => (MatchSubject::Classify(ClassifyOwnedSubject {}), Over::Owned),
        };
        self.suited(
            &written.classifier,
            written.subject.as_ref(),
            &classify,
            &subject,
        );
        self.covered(&written.classifier, &classify, &written.body);
        let before = self.locals.clone();
        let judged = self.mistakes.borrow().len();
        let (mut arms, bodies) = self.arms(&classify, &over, &written.body, valued, to);
        if valued && self.uneven(&bodies, to.is_some()) {
            let at = Token {
                text: "match".to_string(),
                range: written.range.clone(),
            };
            let message = "アームの本体の型が、そろわない";
            let found = error(Rule::TypeReq8, self.file, at, message.to_string());
            self.mistakes.borrow_mut().insert(judged, found);
        }
        let type_ = if valued { self.settled(bodies) } else { None };
        // 受ける側の型がなければ、式の型が、アームの本体の、受ける側の型: 式の型が決まってから、写し直す。
        if let (None, Some(type_)) = (to, &type_) {
            // アームの中で変えた、見えている名前の型と、最初の比べる型を、戻す: 二度目に、同じ診断を、出さない。
            self.locals = before;
            self.mistakes.borrow_mut().truncate(judged);
            (arms, _) = self.arms(&classify, &over, &written.body, valued, Some(type_));
        }
        let found = Match {
            subject,
            arms,
            classify,
            span: self.span(&written.range),
        };
        (found, type_)
    }

    /// ANALYZER_REQ100: `match` の対象が、分類に合うか。
    fn suited(
        &self,
        classifier: &Token,
        written: Option<&tree::Atom>,
        classify: &str,
        subject: &MatchSubject,
    ) {
        let standard = standard_cases(classify).is_some();
        let kind = match self.firsts.get(classify) {
            Some(Decl::Classify(decl)) => Some(&decl.subject),
            _ => None,
        };
        if !standard && kind.is_none() {
            return;
        }
        let named = || classifier.clone();
        let value = match (subject, written) {
            (MatchSubject::Caught(_), _) => {
                if !matches!(kind, Some(ClassifySubject::Exception(_))) {
                    let message = "受けた例外の match に書ける分類は、例外の分類だけ";
                    self.mistake(Rule::MatchReq7, named(), message);
                }
                return;
            }
            (MatchSubject::Value(value), Some(atom)) => Some((&value.atom, value_token(atom))),
            _ => None,
        };
        let want = match kind {
            Some(ClassifySubject::Exception(_)) => {
                let message = "例外の分類は、受けた例外の match にだけ書ける";
                return self.mistake(Rule::MatchReq7, named(), message);
            }
            Some(ClassifySubject::Type(of)) if matches!(of.type_, Type::Never(_)) => {
                let message = "対象のない分類は、match に書けない";
                return self.mistake(Rule::MatchReq7, named(), message);
            }
            Some(ClassifySubject::States(_)) => {
                if let Some((_, at)) = value {
                    let message = "状態の分類の match に、対象は書けない";
                    self.mistake(Rule::MatchReq7, at, message);
                }
                return;
            }
            Some(ClassifySubject::Type(of)) => Some(&of.type_),
            Some(ClassifySubject::Op(of)) => Some(&of.type_),
            None => None,
        };
        let Some((atom, at)) = value else {
            return self.mistake(Rule::MatchReq7, named(), "match に、対象が要る");
        };
        match want {
            Some(want) => {
                if !self.fits(&Put::Atom(atom), want, true) {
                    let message =
                        format!("match の対象が、分類 {classify} の対象の型に当てはまらない");
                    self.mistake(Rule::MatchReq6, at, &message);
                }
            }
            None => {
                let optional = classify == "nullable";
                let suits = match (atom, self.known(&Put::Atom(atom))) {
                    (Atom::None(_), _) => optional,
                    (_, Some(type_)) => match widened(&type_) {
                        Type::Array(_) => !optional,
                        Type::Optional(_) => optional,
                        _ => false,
                    },
                    (_, None) => true,
                };
                if !suits {
                    let message = format!("match の対象の型が、分類 {classify} に合わない");
                    self.mistake(Rule::MatchReq7, at, &message);
                }
            }
        }
    }

    /// アームの本体と、その値の、入るアームと、数え方。
    fn arm_body(
        &mut self,
        body: &tree::ArmBody,
        valued: bool,
        to: Option<&Type>,
    ) -> (ArmBody, Option<ArmRef>, Part) {
        match body {
            tree::ArmBody::Call(call) => {
                let written = call;
                let (call, arm) = self.called(call, to);
                let type_ = self.call_type(&call.call);
                let part = if self.never_call(&call.call) {
                    Part::Skipped
                } else if self.valueless(&call.call) {
                    Part::Void
                } else {
                    if let Some(to) = to {
                        let at = || Token {
                            text: written.name.text.clone(),
                            range: written.range.clone(),
                        };
                        self.judged(&Put::Call(type_.clone()), to, Position::Body, &at);
                    }
                    Self::typed(type_)
                };
                (ArmBody::Call(call), arm, part)
            }
            tree::ArmBody::Atom(atom) => match atom.terms.as_slice() {
                [tree::Primary::None(_)] => {
                    let (none, _) = self.put(atom, to);
                    self.check(atom, &none, to, Position::Body);
                    (ArmBody::None(NoneBody {}), None, Part::Absent)
                }
                _ => {
                    let written = atom;
                    let (atom, arm) = self.put(atom, to);
                    self.check(written, &atom, to, Position::Body);
                    self.filled(written, &atom, to);
                    let part = self.body_part(&atom, self.atom_type(&atom));
                    (ArmBody::Atom(AtomExpr { atom }), arm, part)
                }
            },
            tree::ArmBody::Throw(throw) => (ArmBody::Throw(self.throw(throw)), None, Part::Skipped),
            tree::ArmBody::Block(block) => {
                let (statements, value) = self.block(block, valued, to);
                let (value, arm, part) = match value {
                    Some((Expr::Atom(value), arm, type_)) => {
                        let part = self.body_part(&value.atom, type_);
                        (Some(Expr::Atom(value)), arm, part)
                    }
                    Some((Expr::Call(value), arm, None)) if self.valueless(&value.call) => {
                        (Some(Expr::Call(value)), arm, Part::Void)
                    }
                    Some((value, arm, type_)) => (Some(value), arm, Self::typed(type_)),
                    None => (None, None, Part::Void),
                };
                let never = match &value {
                    Some(value) => self.never_expr(value),
                    None => self.never(&statements),
                };
                let part = if never { Part::Skipped } else { part };
                let body = BlockBody {
                    statements,
                    value,
                    never,
                };
                (ArmBody::Block(body), arm, part)
            }
        }
    }

    /// 式として書いた呼び出しと、その入るアーム。
    fn called(&self, call: &tree::Call, to: Option<&Type>) -> (CallExpr, Option<ArmRef>) {
        let call = self.call(call);
        let arm = Self::arm_ref(self.slot(&Put::Call(self.call_type(&call)), to));
        (CallExpr { call }, arm)
    }

    /// 受ける側の型 `to` の位置に書いた式。
    fn expr(&mut self, expr: &tree::Expr, to: Option<&Type>) -> Placed {
        match expr {
            tree::Expr::Call(call) => {
                let (call, arm) = self.called(call, to);
                let type_ = self.call_type(&call.call);
                (Expr::Call(call), arm, type_)
            }
            tree::Expr::Match(found) => {
                let (match_, type_) = self.matched(found, true, to);
                (Expr::Match(MatchExpr { match_ }), None, type_)
            }
            tree::Expr::Atom(atom) => {
                let (atom, arm) = self.put(atom, to);
                let type_ = self.atom_type(&atom);
                (Expr::Atom(AtomExpr { atom }), arm, type_)
            }
        }
    }

    /// ブロックの文と、`valued` のブロックの、最後の `return` の式（入るアームと、式の型も）。`to` は、その式の、受ける側の型。
    fn block(
        &mut self,
        block: &tree::Block,
        valued: bool,
        to: Option<&Type>,
    ) -> (Vec<Statement>, Option<Placed>) {
        let outer = self.locals.len();
        let mut written = block.statements.as_slice();
        let mut returned = None;
        if let (true, None, Some((last, before))) = (valued, &block.closing, written.split_last()) {
            if let tree::StmtForm::Return(expr) = &last.form {
                (written, returned) = (before, Some(expr));
            }
        }
        let mut found = Vec::new();
        for (at, statement) in written.iter().enumerate() {
            self.statement(statement, &block.statements[at + 1..], &mut found);
        }
        let value = returned.map(|expr| {
            let (placed, arm, type_) = self.expr(expr, to);
            self.valued(expr, &placed, "return の", false);
            if let Some(to) = to {
                self.tight(expr, &placed, type_.clone(), to, Position::Body);
            }
            (placed, arm, type_)
        });
        if let Some(throw) = &block.closing {
            let span = self.span(&throw.range);
            let throw = self.throw(throw);
            found.push(Statement::Throw(ThrowStmt { throw, span }));
        }
        for local in self.locals.drain(outer..) {
            if let Some(Statement::Val(declared)) = local.at.and_then(|at| found.get_mut(at)) {
                declared.type_ = local.type_;
            }
        }
        (found, value)
    }

    fn statements(&mut self, block: &tree::Block) -> Vec<Statement> {
        self.block(block, false, None).0
    }

    /// `after` は、同じブロックの、後ろの文。
    #[allow(clippy::too_many_lines)]
    fn statement(
        &mut self,
        written: &tree::Stmt,
        after: &[tree::Stmt],
        found: &mut Vec<Statement>,
    ) {
        let span = self.span(&written.range);
        match &written.form {
            tree::StmtForm::Val(decl) => {
                let types: Vec<Option<Type>> = decl
                    .names
                    .iter()
                    .map(|each| {
                        each.type_.as_ref().map(|expr| {
                            lowered(self.names, expr, self.namespace, Place::Type, MISSING_TYPE)
                        })
                    })
                    .collect();
                let to = types.first().and_then(|type_| type_.as_ref());
                let (expr, arm, entered, first) = match &decl.value {
                    Some(value) => {
                        let (expr, arm, type_) = self.expr(value, to);
                        self.valued(value, &expr, "val に入れる", true);
                        let first = match to {
                            Some(to) => {
                                self.tight(value, &expr, type_.clone(), to, Position::Entry);
                                None
                            }
                            None => self.loose(value, &expr, type_.clone(), false),
                        };
                        let entered = self.entered(&expr, type_);
                        (Some(expr), arm, entered, first)
                    }
                    None => (None, None, None, None),
                };
                let mut declared = Vec::new();
                for (each, written) in decl.names.iter().zip(types) {
                    let typed = written.is_some();
                    let type_ = written.or_else(|| entered.clone());
                    declared.push(Local {
                        name: each.name.text.clone(),
                        caught: false,
                        type_: type_.clone(),
                        at: Some(found.len()),
                        gathered: false,
                        mixed: false,
                        written: typed,
                        first: first.clone().filter(|_| !typed),
                        declared: Some(each.name.clone()),
                    });
                    found.push(Statement::Val(ValStmt {
                        name: each.name.text.clone(),
                        type_,
                        expr: expr.clone(),
                        arm: arm.clone(),
                        collected: expr.is_none() && collects(&each.name.text, after),
                        span: span.clone(),
                    }));
                }
                self.locals.extend(declared);
            }
            tree::StmtForm::Assign(assign) => {
                if self.at(&assign.name.text).is_none() {
                    self.unfound(&assign.name);
                }
                self.refer_local(assign.name.clone());
                let plain = self.plain(&assign.name.text);
                let to = self.named(&assign.name.text).filter(|_| plain.is_none());
                let (expr, arm, type_) = self.expr(&assign.value, to.as_ref());
                self.valued(&assign.value, &expr, "val に入れる", true);
                match (plain, &to) {
                    (Some(at), _) => {
                        let compared = self.loose(&assign.value, &expr, type_.clone(), false);
                        self.compare(at, &assign.value, compared);
                    }
                    (None, Some(to)) => {
                        self.tight(&assign.value, &expr, type_.clone(), to, Position::Entry);
                    }
                    (None, None) => {}
                }
                self.enter(&assign.name.text, self.entered(&expr, type_));
                found.push(Statement::Assign(AssignStmt {
                    name: assign.name.text.clone(),
                    expr,
                    arm,
                    span,
                }));
            }
            tree::StmtForm::Collect(collect) => {
                if self.at(&collect.name.text).is_none() {
                    self.unfound(&collect.name);
                }
                self.refer_local(collect.name.clone());
                let plain = self.plain(&collect.name.text);
                let target = self.named(&collect.name.text).filter(|_| plain.is_none());
                let to = match &target {
                    Some(Type::Array(inner)) => Some(inner.of.clone()),
                    _ => None,
                };
                let (expr, arm, type_) = self.expr(&collect.value, to.as_ref());
                self.valued(&collect.value, &expr, "集める", true);
                match (plain, &to, &target) {
                    (Some(at), ..) => {
                        let compared = self.loose(&collect.value, &expr, type_.clone(), true);
                        self.compare(at, &collect.value, compared);
                    }
                    (None, Some(to), _) => {
                        self.tight(&collect.value, &expr, type_.clone(), to, Position::Entry);
                    }
                    (None, None, Some(target)) if !missing(target) => {
                        let message = "集める先が、並びでない";
                        self.mistake(Rule::TypeReq16, expr_token(&collect.value), message);
                    }
                    (None, None, _) => {}
                }
                let of = self.entered(&expr, type_);
                let type_ = of.map(|of| Type::Array(Box::new(ArrayType { of })));
                let at = self.at(&collect.name.text);
                if let (Some(local), Some(type_)) = (at.map(|at| &mut self.locals[at]), type_) {
                    match &local.type_ {
                        None if local.at.is_some() && !local.mixed => {
                            (local.type_, local.gathered) = (Some(type_), true);
                        }
                        Some(had) if local.gathered && !same(had, &type_) => {
                            (local.type_, local.mixed) = (None, true);
                        }
                        _ => {}
                    }
                }
                found.push(Statement::Collect(CollectStmt {
                    name: collect.name.text.clone(),
                    expr,
                    arm,
                    span,
                }));
            }
            tree::StmtForm::Return(expr) => {
                let to = self.returns.clone();
                let (placed, arm, type_) = self.expr(expr, to.as_ref());
                self.valued(expr, &placed, "return の", false);
                match (expr, &placed, &to) {
                    (tree::Expr::Atom(written), Expr::Atom(placed), _) => {
                        self.check(written, &placed.atom, to.as_ref(), Position::Return);
                        self.filled(written, &placed.atom, to.as_ref());
                    }
                    (tree::Expr::Call(written), _, Some(to)) => {
                        let at = || Token {
                            text: written.name.text.clone(),
                            range: written.range.clone(),
                        };
                        self.judged(&Put::Call(type_), to, Position::Return, &at);
                    }
                    _ => {}
                }
                let expr = placed;
                found.push(Statement::Return(ReturnStmt { expr, arm, span }));
            }
            tree::StmtForm::Call(call) => found.push(Statement::Call(CallStmt {
                call: self.call(call),
                span,
            })),
            tree::StmtForm::Match(matched) => found.push(Statement::Match(MatchStmt {
                match_: self.matched(matched, false, None).0,
                span,
            })),
            tree::StmtForm::Disjoint(disjoint) => {
                self.confined += 1;
                let arms = disjoint.arms.iter().map(|arm| match arm {
                    tree::Arm::Block(block) => Arm {
                        block: true,
                        statements: self.statements(block),
                        span: self.span(&block.range),
                    },
                    tree::Arm::Single(single) => {
                        let outer = self.locals.len();
                        let mut statements = Vec::new();
                        self.statement(single, &[], &mut statements);
                        self.locals.truncate(outer);
                        Arm {
                            block: false,
                            statements,
                            span: self.span(&single.range),
                        }
                    }
                });
                let arms = arms.collect();
                self.confined -= 1;
                found.push(Statement::Disjoint(DisjointStmt { arms, span }));
            }
            tree::StmtForm::For(looped) => {
                let (of, _) = self.put(&looped.source, None);
                let looped_type = self.known(&Put::Atom(&of));
                if self.unsettled(&of) {
                    let message = "並びの型が決まらない";
                    self.mistake(Rule::TypeReq7, value_token(&looped.source), message);
                } else if looped_type.is_some_and(|type_| !matches!(type_, Type::Array(_))) {
                    let message = "`for` の `of` の値が、並びでない";
                    self.mistake(Rule::TypeReq16, value_token(&looped.source), message);
                }
                let var_type = match self.atom_type(&of) {
                    Some(Type::Array(inner)) => inner.of,
                    _ => missing_type(),
                };
                self.locals.push(Local {
                    name: looped.variable.text.clone(),
                    caught: false,
                    type_: Some(var_type.clone()),
                    at: None,
                    gathered: false,
                    mixed: false,
                    written: false,
                    first: None,
                    declared: Some(looped.variable.clone()),
                });
                self.confined += 1;
                let body = self.statements(&looped.body);
                self.confined -= 1;
                self.locals.pop();
                found.push(Statement::For(ForStmt {
                    var: looped.variable.text.clone(),
                    var_type,
                    of,
                    body,
                    disjoint: looped.disjoint.is_some(),
                    span,
                }));
            }
            tree::StmtForm::Try(tried) => {
                let first = match tried.body.statements.first().map(|first| &first.form) {
                    Some(tree::StmtForm::Call(call)) => Some(call.range.clone()),
                    _ => None,
                };
                self.tries.push(first);
                let body = self.statements(&tried.body);
                let name = tried.caught.text.clone();
                let catching = self.span(&tried.catching);
                self.locals.push(Local {
                    name: name.clone(),
                    caught: true,
                    type_: None,
                    at: None,
                    gathered: false,
                    mixed: false,
                    written: false,
                    first: None,
                    declared: Some(tried.caught.clone()),
                });
                self.caught.push(Caught {
                    name: name.clone(),
                    exceptions: Vec::new(),
                    rest: false,
                    unsettled: false,
                });
                let handled = match &tried.handler {
                    tree::Handler::Block(block) => self.statements(block),
                    tree::Handler::Arms(arms) => {
                        let classify = self.classify(&arms.classifier);
                        let subject = MatchSubject::Caught(CaughtSubject { name: name.clone() });
                        self.suited(&arms.classifier, None, &classify, &subject);
                        self.covered(&arms.classifier, &classify, &arms.body);
                        let match_ = Match {
                            subject,
                            arms: self
                                .arms(
                                    &classify,
                                    &Over::Caught(name.clone()),
                                    &arms.body,
                                    false,
                                    None,
                                )
                                .0,
                            classify,
                            span: catching.clone(),
                        };
                        vec![Statement::Match(MatchStmt {
                            match_,
                            span: catching.clone(),
                        })]
                    }
                };
                self.caught.pop();
                self.locals.pop();
                self.tries.pop();
                let catch = Catch {
                    name,
                    never: self.never(&handled),
                    body: handled,
                    span: catching,
                };
                found.push(Statement::Try(TryStmt { body, catch, span }));
            }
        }
    }
}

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
