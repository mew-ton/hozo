use super::*;

impl<'a> Walk<'a> {
    pub(super) fn new(
        program: &'a Program,
        unit: UnitKind,
        name: &str,
        span: &Span,
        valued: bool,
    ) -> Walk<'a> {
        let home = find::placed(program, name).map(|(namespace, _)| namespace);
        Walk {
            program,
            namespace: home.unwrap_or_default(),
            shallow: false,
            bindings: Vec::new(),
            frames: vec![Vec::new()],
            loops: Vec::new(),
            sinks: Vec::new(),
            rivals: Vec::new(),
            body: Body {
                unit,
                name: name.to_string(),
                span: span.clone(),
                valued,
                extern_: false,
                blocks: Vec::new(),
                declared: Vec::new(),
                vals: Vec::new(),
                entries: Vec::new(),
                early_reads: Vec::new(),
                calls: Vec::new(),
                arm_throws: Vec::new(),
                judged_matches: Vec::new(),
                nesting: 0,
                deepest: Vec::new(),
            },
        }
    }

    pub(super) fn params<'b>(&mut self, names: impl Iterator<Item = &'b String>) {
        for name in names {
            self.bind(name, NameKind::Param, None, false);
        }
    }

    pub(super) fn outer(&mut self, statements: &[Statement]) {
        let (score, path) = nesting(statements);
        self.body.nesting = score;
        self.body.deepest = path;
        let span = self.body.span.clone();
        self.block(BlockKind::Outer, &span, statements, None);
    }

    /// 見えている名前 `name` の、`bindings` の添字。内側の枠が、先。
    pub(super) fn lookup(&self, name: &str) -> Option<usize> {
        let visible = self.frames.iter().rev().flatten();
        visible.copied().find(|at| self.bindings[*at].name == name)
    }

    pub(super) fn bind(&mut self, name: &str, kind: NameKind, val: Option<usize>, empty: bool) {
        self.bindings.push(Binding {
            name: name.to_string(),
            kind,
            val,
            unassigned: empty,
            partial: false,
            loops: self.loops.len(),
        });
        let at = self.bindings.len() - 1;
        if let Some(frame) = self.frames.last_mut() {
            frame.push(at);
        }
    }

    /// 本体で宣言した名前。見えている名前と同じ名前は、見える名前に、加えない。
    pub(super) fn declare(&mut self, name: &str, kind: NameKind, span: &Span, empty: bool) {
        let shadows = self.lookup(name).map(|at| self.bindings[at].kind.clone());
        let shadowing = shadows.is_some();
        self.body.declared.push(Declared {
            name: name.to_string(),
            kind: kind.clone(),
            span: span.clone(),
            shadows,
        });
        if shadowing {
            return;
        }
        let mut val = None;
        if kind == NameKind::Val {
            val = Some(self.body.vals.len());
            self.body.vals.push(ValUse {
                name: name.to_string(),
                span: span.clone(),
                empty,
                entered: false,
                read: false,
            });
        }
        self.bind(name, kind, val, empty);
    }

    pub(super) fn assigned(&mut self, at: usize) {
        self.bindings[at].unassigned = false;
        self.bindings[at].partial = false;
        if let Some(sink) = self.sinks.last_mut() {
            sink.push(at);
        }
    }

    pub(super) fn unassigned(&mut self, names: &[usize]) {
        for at in names {
            self.bindings[*at].unassigned = true;
        }
    }

    pub(super) fn block(
        &mut self,
        kind: BlockKind,
        span: &Span,
        statements: &[Statement],
        value: Option<&Expr>,
    ) {
        let at = self.body.blocks.len();
        self.body.blocks.push(Block {
            kind,
            span: span.clone(),
            statements: Vec::new(),
        });
        self.frames.push(Vec::new());
        for statement in statements {
            let placed = self.statement(statement);
            self.body.blocks[at].statements.push(placed);
        }
        if let Some(value) = value {
            self.expr(value);
            self.body.blocks[at].statements.push(PlacedStatement {
                kind: StatementKind::Return,
                span: expr_span(value).clone(),
                never: false,
            });
        }
        self.frames.pop();
    }

    pub(super) fn statement(&mut self, statement: &Statement) -> PlacedStatement {
        let mut never = false;
        let (kind, span) = match statement {
            Statement::Val(x) => {
                if let Some(expr) = &x.expr {
                    self.expr(expr);
                }
                self.declare(&x.name, NameKind::Val, &x.span, x.expr.is_none());
                (StatementKind::Val, &x.span)
            }
            Statement::Assign(x) => {
                self.entry(false, &x.name, &x.span, &x.expr);
                (StatementKind::Assign, &x.span)
            }
            Statement::Collect(x) => {
                if !self.shallow {
                    self.entry(true, &x.name, &x.span, &x.expr);
                }
                (StatementKind::Collect, &x.span)
            }
            Statement::Return(x) => {
                self.expr(&x.expr);
                (StatementKind::Return, &x.span)
            }
            Statement::Call(x) => {
                self.call(&x.call);
                never = self.never_call(&x.call);
                (StatementKind::Call, &x.span)
            }
            Statement::Match(x) => {
                self.match_(&x.match_, BlockKind::StatementArm);
                never = self.never_match(&x.match_);
                (StatementKind::Match, &x.span)
            }
            Statement::Disjoint(x) => {
                if !self.shallow {
                    self.rivals.push(Rivals::default());
                    self.sinks.push(Vec::new());
                    let mut all = Vec::new();
                    for arm in &x.arms {
                        self.block(BlockKind::Inner, &arm.span, &arm.statements, None);
                        let entered = self.drained();
                        self.unassigned(&entered);
                        all.extend(entered);
                        if let Some(rivals) = self.rivals.last_mut() {
                            let assigning = std::mem::take(&mut rivals.assigning);
                            rivals.assigned.extend(assigning);
                            let collecting = std::mem::take(&mut rivals.collecting);
                            rivals.collected.extend(collecting);
                        }
                    }
                    self.sinks.pop();
                    self.rivals.pop();
                    for at in all {
                        self.assigned(at);
                    }
                }
                (StatementKind::Disjoint, &x.span)
            }
            Statement::For(x) => {
                if !self.shallow {
                    self.atom(&x.of);
                    self.loops.push(Vec::new());
                    self.frames.push(Vec::new());
                    self.declare(&x.var, NameKind::Loop, &x.span, false);
                    self.block(BlockKind::Inner, &x.span, &x.body, None);
                    self.frames.pop();
                    for at in self.loops.pop().unwrap_or_default() {
                        self.assigned(at);
                    }
                }
                (StatementKind::For, &x.span)
            }
            Statement::Try(x) => {
                if !self.shallow {
                    self.try_(x);
                }
                (StatementKind::Try, &x.span)
            }
            Statement::Throw(x) => {
                if !self.shallow {
                    self.thrown(&x.throw);
                }
                (StatementKind::Throw, &x.span)
            }
        };
        PlacedStatement {
            kind,
            span: span.clone(),
            never,
        }
    }

    /// いまの道が、代入を済ませた名前を、取り出す。
    pub(super) fn drained(&mut self) -> Vec<usize> {
        self.sinks
            .last_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// `catch` は、`try` の前の代入から始める。合流の後は、`try` が値を入れ、`catch` も値を入れたか、`catch` が返らない名前だけが、代入の済んだ名前。
    pub(super) fn try_(&mut self, x: &TryStmt) {
        self.sinks.push(Vec::new());
        self.block(BlockKind::Inner, &x.span, &x.body, None);
        let tried = self.drained();
        self.unassigned(&tried);
        self.frames.push(Vec::new());
        self.declare(&x.catch.name, NameKind::Caught, &x.catch.span, false);
        self.block(BlockKind::Catch, &x.catch.span, &x.catch.body, None);
        self.frames.pop();
        let caught = self.sinks.pop().unwrap_or_default();
        let mut seen = HashSet::new();
        for at in tried.iter().chain(&caught) {
            if !seen.insert(*at) {
                continue;
            }
            if tried.contains(at) && (x.catch.never || caught.contains(at)) {
                self.assigned(*at);
            } else {
                self.bindings[*at].unassigned = true;
                self.bindings[*at].partial = true;
            }
        }
    }
}
