//! 式、ブロック、文を写す。

use super::*;

impl Body<'_> {
    /// 受ける側の型 `to` の位置に書いた式。
    pub(super) fn expr(&mut self, expr: &tree::Expr, to: Option<&Type>) -> Placed {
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
    pub(super) fn block(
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

    pub(super) fn statements(&mut self, block: &tree::Block) -> Vec<Statement> {
        self.block(block, false, None).0
    }

    /// `after` は、同じブロックの、後ろの文。
    #[allow(clippy::too_many_lines)]
    pub(super) fn statement(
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
