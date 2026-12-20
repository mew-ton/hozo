//! 配線の本体の IR（ANALYZER_REQ64）。

use std::collections::HashMap;

use hozo_common::generated::Range;
use hozo_ir::generated::{
    AmbientAtom, Arm, ArmBody, AssignStmt, Atom, AtomExpr, BlockBody, Call, CallArg, CallExpr,
    CallStmt, Callee, Catch, CaughtAtom, CaughtSubject, ClassifyOwnedSubject, CoalesceAtom,
    CollectStmt, Decl, DirectEffect, DisjointStmt, DurationLiteral, EffectCallee, EffectRef, Expr,
    ForStmt, ListAtom, ListItem, Literal, LiteralAtom, Match, MatchArm, MatchExpr, MatchStmt,
    MatchSubject, NameAtom, NamedEffect, NoneAtom, NoneBody, OpCallee, OpParam, Operation,
    ProceedCallee, ReadCallee, RecordAtom, RecordField, RefType, ReturnStmt, Span, StateAtom,
    Statement, ThrowBody, ThrowStmt, TryStmt, Type, UnionVariant, ValStmt, ValueSubject, Wiring,
};

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree};
use crate::applied::owned;
use crate::built::{fqn, literal, lowered, span, target, MISSING_TYPE};
use crate::effects::{operated, MISSING_CLASSIFY};
use crate::generated::Token;
use crate::headed::Sort;
use crate::lexeme::{duration_nanos, elements, lexeme, Lexeme};
use crate::names::Names;
use crate::ops::MISSING_FN;
use crate::resolve::Place;
use crate::unions::MISSING_EXCEPTION;

const MISSING_PARAM: &str = "$missing:param";

/// 名前の指す宣言のうち、本体の IR を決めるのに要るもの。
enum Seen {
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

fn seen(decls: &[(usize, &str, Decl)]) -> HashMap<String, Seen> {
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

fn standard_cases(classify: &str) -> Option<[&'static str; 2]> {
    match classify {
        "list" => Some(["Empty", "HasItems"]),
        "nullable" => Some(["None", "Some"]),
        _ => None,
    }
}

fn missing_type() -> Type {
    Type::Ref(RefType {
        target: MISSING_TYPE.to_string(),
    })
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
struct Body<'a> {
    names: &'a Names,
    seen: &'a HashMap<String, Seen>,
    file: &'a str,
    namespace: &'a str,
    /// `decorator fn` の、包む相手を受ける引数の名前。
    wrapped: Option<&'a str>,
    /// 見えている名前（書いた順）と、`catch` の名前か。
    locals: Vec<(String, bool)>,
    /// 囲む `catch` と、その名前を対象にした `match` のアームの、名前と、受ける例外（外側から）。
    caught: Vec<(String, Vec<String>)>,
}

impl Body<'_> {
    fn span(&self, range: &Range) -> Span {
        span(self.file, &range.start, &range.end)
    }

    /// 見えている名前が、`catch` の名前か。見えていなければ、ない。
    fn local(&self, name: &str) -> Option<bool> {
        let found = self.locals.iter().rev().find(|(each, _)| each == name);
        found.map(|(_, caught)| *caught)
    }

    fn pointed(&self, name: &Token) -> Option<(Sort, String)> {
        let entry = target(self.names, name, self.namespace, Place::Unjudged)?;
        Some((entry.sort?, fqn(&entry.namespace, &entry.name.text)))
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
        match self.local(&path[0]) {
            Some(true) if path.len() > 1 => {
                let inner = self.caught.iter().rev().find(|(name, _)| name == &path[0]);
                return Atom::Caught(CaughtAtom {
                    name: path[0].clone(),
                    exceptions: inner.map(|(_, found)| found.clone()).unwrap_or_default(),
                    path: path[1..].to_vec(),
                    span,
                });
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
        match (sort, self.seen.get(&name)) {
            (Sort::State, _) => Atom::State(StateAtom {
                state: name,
                path: rest,
                span,
            }),
            (Sort::Ambient, _) => Atom::Ambient(AmbientAtom {
                ambient: name,
                path: rest,
                span,
            }),
            (Sort::Arms, Some(Seen::Arms(arms))) if rest.len() == 1 => {
                let arm = arms.iter().find(|(arm, _)| arm == &rest[0]);
                match arm.and_then(|(_, value)| value.clone()) {
                    Some(literal) => Atom::Literal(LiteralAtom { literal, span }),
                    None => written(path),
                }
            }
            _ => written(path),
        }
    }

    fn primary(&self, primary: &tree::Primary) -> Atom {
        match primary {
            tree::Primary::Path(token) => self.name_atom(token),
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
                            None => self.name_atom(&field.name),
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
        Atom::Coalesce(Box::new(CoalesceAtom {
            value: self.primary(first),
            fallback: self.terms(rest),
            arm: None,
            type_: missing_type(),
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

    fn args(&self, written: &[tree::Atom], params: &[String]) -> Vec<CallArg> {
        let mut params = params.iter();
        written
            .iter()
            .map(|value| CallArg {
                param: match params.next() {
                    Some(param) => param.clone(),
                    None => MISSING_PARAM.to_string(),
                },
                value: self.atom(value),
                arm: None,
            })
            .collect()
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
        let first = elements(&name.text).next().unwrap_or_default();
        if self.local(first).is_some() {
            return missing();
        }
        if let Some((sort, pointed)) = self.pointed(name) {
            let taken = match self.seen.get(&pointed) {
                Some(Seen::Op(params, _) | Seen::Taking(params)) => params.clone(),
                _ => Vec::new(),
            };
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
            if let Some(state) = target(self.names, &state, self.namespace, Place::State) {
                let taken = match operation {
                    Operation::Delete => Vec::new(),
                    _ => vec!["value".to_string()],
                };
                let state = fqn(&state.namespace, &state.name.text);
                let effect = EffectRef::Direct(DirectEffect { state, operation });
                return (Callee::Effect(EffectCallee { effect }), taken);
            }
        }
        missing()
    }

    fn call(&self, call: &tree::Call) -> Call {
        let (callee, params) = self.callee(&call.name);
        Call {
            callee,
            args: self.args(&call.args, &params),
            bound: Vec::new(),
            span: self.span(&call.range),
        }
    }

    fn throw(&self, throw: &tree::Throw) -> ThrowBody {
        let name = &throw.exception;
        let (exception, caught, params) = if self.local(&name.text) == Some(true) {
            (String::new(), Some(name.text.clone()), Vec::new())
        } else {
            match self.pointed(name) {
                Some((Sort::Exception, exception)) => {
                    let params = match self.seen.get(&exception) {
                        Some(Seen::Taking(params)) => params.clone(),
                        _ => Vec::new(),
                    };
                    (exception, None, params)
                }
                _ => (MISSING_EXCEPTION.to_string(), None, Vec::new()),
            }
        };
        ThrowBody {
            exception,
            args: self.args(&throw.args, &params),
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
        match self.pointed(name) {
            Some((Sort::Classify | Sort::Raised | Sort::States, classify)) => classify,
            _ => MISSING_CLASSIFY.to_string(),
        }
    }

    /// `valued` は、値の `match` か。`over` は、対象が `catch` の名前なら、その名前。
    fn arms(
        &mut self,
        classify: &str,
        over: Option<&str>,
        written: &tree::MatchArms,
        valued: bool,
    ) -> Vec<MatchArm> {
        let declared: Vec<(String, Vec<String>)> = match standard_cases(classify) {
            Some(cases) => cases.map(|case| (case.to_string(), Vec::new())).to_vec(),
            None => match self.seen.get(classify) {
                Some(Seen::Classify(cases)) => cases.clone(),
                _ => Vec::new(),
            },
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
        for (cases, else_, body, range) in parts {
            if let Some(name) = over {
                let received = declared.iter().filter(|(case, _)| cases.contains(case));
                let exceptions = received.flat_map(|(_, exceptions)| exceptions.clone());
                self.caught.push((name.to_string(), exceptions.collect()));
            }
            let body = self.arm_body(body, valued);
            if over.is_some() {
                self.caught.pop();
            }
            found.push(MatchArm {
                cases,
                else_,
                body,
                narrowed: Vec::new(),
                arm: None,
                span: self.span(range),
            });
        }
        found
    }

    fn matched(&mut self, written: &tree::Match, valued: bool) -> Match {
        let classify = self.classify(&written.classifier);
        let over = match &written.subject {
            Some(tree::Atom { terms }) => match terms.as_slice() {
                [tree::Primary::Path(name)] if self.local(&name.text) == Some(true) => {
                    Some(name.text.clone())
                }
                _ => None,
            },
            None => None,
        };
        let subject = match (&over, &written.subject) {
            (Some(name), _) => MatchSubject::Caught(CaughtSubject { name: name.clone() }),
            (None, Some(atom)) => MatchSubject::Value(ValueSubject {
                atom: self.atom(atom),
            }),
            (None, None) => MatchSubject::Classify(ClassifyOwnedSubject {}),
        };
        Match {
            subject,
            arms: self.arms(&classify, over.as_deref(), &written.body, valued),
            classify,
            span: self.span(&written.range),
        }
    }

    fn arm_body(&mut self, body: &tree::ArmBody, valued: bool) -> ArmBody {
        match body {
            tree::ArmBody::Call(call) => ArmBody::Call(CallExpr {
                call: self.call(call),
            }),
            tree::ArmBody::Atom(atom) => match atom.terms.as_slice() {
                [tree::Primary::None(_)] => ArmBody::None(NoneBody {}),
                _ => ArmBody::Atom(AtomExpr {
                    atom: self.atom(atom),
                }),
            },
            tree::ArmBody::Throw(throw) => ArmBody::Throw(self.throw(throw)),
            tree::ArmBody::Block(block) => {
                let (statements, value) = self.block(block, valued);
                let never = match &value {
                    Some(value) => self.never_expr(value),
                    None => self.never(&statements),
                };
                ArmBody::Block(BlockBody {
                    statements,
                    value,
                    never,
                })
            }
        }
    }

    fn expr(&mut self, expr: &tree::Expr) -> Expr {
        match expr {
            tree::Expr::Call(call) => Expr::Call(CallExpr {
                call: self.call(call),
            }),
            tree::Expr::Match(found) => Expr::Match(MatchExpr {
                match_: self.matched(found, true),
            }),
            tree::Expr::Atom(atom) => Expr::Atom(AtomExpr {
                atom: self.atom(atom),
            }),
        }
    }

    /// ブロックの文と、`valued` のブロックの、最後の `return` の式。
    fn block(&mut self, block: &tree::Block, valued: bool) -> (Vec<Statement>, Option<Expr>) {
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
        let value = returned.map(|expr| self.expr(expr));
        if let Some(throw) = &block.closing {
            let span = self.span(&throw.range);
            let throw = self.throw(throw);
            found.push(Statement::Throw(ThrowStmt { throw, span }));
        }
        self.locals.truncate(outer);
        (found, value)
    }

    fn statements(&mut self, block: &tree::Block) -> Vec<Statement> {
        self.block(block, false).0
    }

    /// `after` は、同じブロックの、後ろの文。
    fn statement(
        &mut self,
        written: &tree::Stmt,
        after: &[tree::Stmt],
        found: &mut Vec<Statement>,
    ) {
        let span = self.span(&written.range);
        match &written.form {
            tree::StmtForm::Val(decl) => {
                let expr = decl.value.as_ref().map(|value| self.expr(value));
                for each in &decl.names {
                    let type_ = each.type_.as_ref().map(|expr| {
                        lowered(self.names, expr, self.namespace, Place::Type, MISSING_TYPE)
                    });
                    found.push(Statement::Val(ValStmt {
                        name: each.name.text.clone(),
                        type_,
                        expr: expr.clone(),
                        arm: None,
                        collected: expr.is_none() && collects(&each.name.text, after),
                        span: span.clone(),
                    }));
                }
                let names = decl.names.iter();
                self.locals
                    .extend(names.map(|each| (each.name.text.clone(), false)));
            }
            tree::StmtForm::Assign(assign) => found.push(Statement::Assign(AssignStmt {
                name: assign.name.text.clone(),
                expr: self.expr(&assign.value),
                arm: None,
                span,
            })),
            tree::StmtForm::Collect(collect) => found.push(Statement::Collect(CollectStmt {
                name: collect.name.text.clone(),
                expr: self.expr(&collect.value),
                arm: None,
                span,
            })),
            tree::StmtForm::Return(expr) => found.push(Statement::Return(ReturnStmt {
                expr: self.expr(expr),
                arm: None,
                span,
            })),
            tree::StmtForm::Call(call) => found.push(Statement::Call(CallStmt {
                call: self.call(call),
                span,
            })),
            tree::StmtForm::Match(matched) => found.push(Statement::Match(MatchStmt {
                match_: self.matched(matched, false),
                span,
            })),
            tree::StmtForm::Disjoint(disjoint) => {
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
                found.push(Statement::Disjoint(DisjointStmt { arms, span }));
            }
            tree::StmtForm::For(looped) => {
                let of = self.atom(&looped.source);
                self.locals.push((looped.variable.text.clone(), false));
                let body = self.statements(&looped.body);
                self.locals.pop();
                found.push(Statement::For(ForStmt {
                    var: looped.variable.text.clone(),
                    var_type: missing_type(),
                    of,
                    body,
                    disjoint: looped.disjoint.is_some(),
                    span,
                }));
            }
            tree::StmtForm::Try(tried) => {
                let body = self.statements(&tried.body);
                let name = tried.caught.text.clone();
                let catching = self.span(&tried.catching);
                self.locals.push((name.clone(), true));
                self.caught.push((name.clone(), Vec::new()));
                let handled = match &tried.handler {
                    tree::Handler::Block(block) => self.statements(block),
                    tree::Handler::Arms(arms) => {
                        let classify = self.classify(&arms.classifier);
                        let match_ = Match {
                            subject: MatchSubject::Caught(CaughtSubject { name: name.clone() }),
                            arms: self.arms(&classify, Some(&name), &arms.body, false),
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

/// 本体を書いた op、例外、`decorator fn` の宣言に、本体の IR を入れる。
pub(crate) fn wire(names: &Names, decls: &mut [(usize, &str, Decl)]) {
    let seen = seen(decls);
    let trees: Vec<(&str, &Tree)> = names
        .trees()
        .map(|(file, placed)| (file, &placed.tree))
        .collect();
    for (order, namespace, decl) in decls.iter_mut() {
        let (file, tree) = trees[*order];
        let (block, own, wrapped): (_, Vec<String>, _) = match tree {
            Tree::Op(written) => (&written.body, owned(&written.params), None),
            Tree::Exception(written) => (&written.body, owned(&written.params), None),
            Tree::Decorator(DecoratorDecl::Fn(written)) => {
                let params = written.params.iter().chain(&written.rest);
                let own = params.map(|param| param.name.text.clone()).collect();
                (&written.body, own, written.wrapped.as_ref())
            }
            _ => continue,
        };
        let Some(block) = block else { continue };
        let mut body = Body {
            names,
            seen: &seen,
            file,
            namespace,
            wrapped: wrapped.map(|name| name.text.as_str()),
            locals: own.into_iter().map(|name| (name, false)).collect(),
            caught: Vec::new(),
        };
        let wiring = Some(Wiring {
            statements: body.statements(block),
        });
        match decl {
            Decl::Op(decl) => decl.body = wiring,
            Decl::Exception(decl) => decl.body = wiring,
            Decl::Decorator(decl) => decl.body = wiring,
            _ => {}
        }
    }
}
