use super::*;

impl<'a> Walk<'a> {
    /// 値を入れる文か、集める文。式は、代入が済む前に、読む。
    pub(super) fn entry(&mut self, collect: bool, name: &str, span: &Span, expr: &Expr) {
        let Some(at) = self.lookup(name) else {
            self.expr(expr);
            return;
        };
        let refused = self.refusal(collect, at);
        let passed = refused.is_none();
        self.body.entries.push(Entry {
            collect,
            name: name.to_string(),
            span: span.clone(),
            refused,
        });
        self.expr(expr);
        if !passed {
            return;
        }
        if let Some(val) = self.bindings[at].val {
            self.body.vals[val].entered = true;
        }
        if !collect {
            for rivals in &mut self.rivals {
                rivals.assigning.insert(at);
            }
            self.assigned(at);
            return;
        }
        for rivals in &mut self.rivals {
            rivals.collecting.insert(at);
        }
        let outside = self.bindings[at].loops;
        if !self.loops[outside].contains(&at) {
            self.loops[outside].push(at);
        }
    }

    pub(super) fn refusal(&self, collect: bool, at: usize) -> Option<Refusal> {
        let binding = &self.bindings[at];
        match binding.kind {
            NameKind::Param => return Some(Refusal::Param),
            NameKind::Loop => return Some(Refusal::Loop),
            NameKind::Caught => return Some(Refusal::Caught),
            NameKind::Val => {}
        }
        if binding.partial {
            return Some(Refusal::Partial);
        }
        if !binding.unassigned {
            return Some(Refusal::Assigned);
        }
        if !collect && self.loops.len() != binding.loops {
            return Some(Refusal::Looped);
        }
        if self.rivals.iter().any(|arms| arms.assigned.contains(&at)) {
            return Some(Refusal::RivalAssigned);
        }
        if !collect && self.rivals.iter().any(|arms| arms.collected.contains(&at)) {
            return Some(Refusal::RivalCollected);
        }
        if collect && self.loops.is_empty() {
            return Some(Refusal::Unlooped);
        }
        if collect && self.loops.len() <= binding.loops {
            return Some(Refusal::Inner);
        }
        None
    }

    pub(super) fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(x) => self.call(&x.call),
            Expr::Match(x) => self.match_(&x.match_, BlockKind::ValueArm),
            Expr::Atom(x) => self.atom(&x.atom),
        }
    }

    pub(super) fn call(&mut self, call: &Call) {
        self.site(&call.callee, &call.span);
        for arg in &call.args {
            self.atom(&arg.value);
        }
    }

    pub(super) fn site(&mut self, callee: &Callee, span: &Span) {
        let (target, op, shape) = match callee {
            Callee::Op(x) => (&x.op, find::op(self.program, &x.op), None),
            Callee::Read(x) => (&x.read, None, None),
            Callee::Effect(x) => match &x.effect {
                EffectRef::Named(named) => (&named.effect, None, None),
                EffectRef::Direct(direct) => {
                    let state = find::state(self.program, &direct.state);
                    (&direct.state, None, state.map(|state| state.shape.clone()))
                }
            },
            Callee::Proceed(_) => return,
        };
        if find::missing(target) {
            return;
        }
        let home = find::placed(self.program, target).map(|(namespace, _)| namespace);
        self.body.calls.push(CallSite {
            callee: callee.clone(),
            span: span.clone(),
            foreign: home.is_some_and(|home| home != self.namespace),
            exported: op.is_some_and(|op| op.exported),
            extern_: op.is_some_and(|op| op.extern_.is_some()),
            shape,
        });
    }

    pub(super) fn thrown(&mut self, throw: &ThrowBody) {
        for arg in &throw.args {
            self.atom(&arg.value);
        }
    }

    /// 値と、その中の値の、読み出し。
    pub(super) fn atom(&mut self, atom: &Atom) {
        match atom {
            Atom::Name(x) => {
                let head = x.path.first();
                let Some(at) = head.and_then(|head| self.lookup(head)) else {
                    return;
                };
                let binding = &self.bindings[at];
                if let Some(val) = binding.val {
                    self.body.vals[val].read = true;
                }
                if binding.unassigned {
                    self.body.early_reads.push(EarlyRead {
                        name: binding.name.clone(),
                        span: x.span.clone(),
                    });
                }
            }
            Atom::Record(x) => x.fields.iter().for_each(|each| self.atom(&each.value)),
            Atom::List(x) => x.items.iter().for_each(|each| self.atom(&each.value)),
            Atom::Coalesce(x) => {
                self.atom(&x.value);
                self.atom(&x.fallback);
            }
            Atom::State(_)
            | Atom::Literal(_)
            | Atom::None(_)
            | Atom::Ambient(_)
            | Atom::Caught(_) => {}
        }
    }

    /// アームは、どれも、`match` の前の代入から始める。合流の後は、返るアームが、どれも値を入れた名前だけが、代入の済んだ名前。
    pub(super) fn match_(&mut self, match_: &Match, blocks: BlockKind) {
        let judged = matches!(
            find::decl(self.program, &match_.classify),
            Some(Decl::Classify(classify)) if classify.decided_by == DecidedBy::Predicate
        );
        if judged {
            self.body.judged_matches.push(match_.span.clone());
        }
        if let MatchSubject::Value(subject) = &match_.subject {
            self.atom(&subject.atom);
        }
        self.sinks.push(Vec::new());
        let mut returning = Vec::new();
        for arm in &match_.arms {
            match &arm.body {
                ArmBody::Call(x) => self.call(&x.call),
                ArmBody::Atom(x) => self.atom(&x.atom),
                ArmBody::None(_) => {}
                ArmBody::Throw(x) => {
                    self.thrown(x);
                    self.body.arm_throws.push(x.span.clone());
                }
                ArmBody::Block(x) => {
                    self.block(blocks.clone(), &arm.span, &x.statements, x.value.as_ref())
                }
            }
            let entered = self.drained();
            self.unassigned(&entered);
            if !self.never_arm(&arm.body) {
                returning.push(entered.into_iter().collect::<HashSet<usize>>());
            }
        }
        self.sinks.pop();
        let mut entered: Vec<usize> = returning.iter().flatten().copied().collect();
        entered.sort_unstable();
        entered.dedup();
        for at in entered {
            if returning.iter().all(|arm| arm.contains(&at)) {
                self.assigned(at);
            } else {
                self.bindings[at].unassigned = true;
                self.bindings[at].partial = true;
            }
        }
    }

    pub(super) fn never_call(&self, call: &Call) -> bool {
        let Callee::Op(callee) = &call.callee else {
            return false;
        };
        let op = find::op(self.program, &callee.op);
        op.is_some_and(|op| matches!(op.returns, Some(Type::Never(_))))
    }

    pub(super) fn never_arm(&self, body: &ArmBody) -> bool {
        match body {
            ArmBody::Throw(_) => true,
            ArmBody::Call(x) => self.never_call(&x.call),
            ArmBody::Block(x) => x.never,
            ArmBody::Atom(_) | ArmBody::None(_) => false,
        }
    }

    pub(super) fn never_match(&self, match_: &Match) -> bool {
        !match_.arms.is_empty() && match_.arms.iter().all(|arm| self.never_arm(&arm.body))
    }
}

pub(super) fn expr_span(expr: &Expr) -> &Span {
    match expr {
        Expr::Call(x) => &x.call.span,
        Expr::Match(x) => &x.match_.span,
        Expr::Atom(x) => match &x.atom {
            Atom::Name(x) => &x.span,
            Atom::State(x) => &x.span,
            Atom::Literal(x) => &x.span,
            Atom::None(x) => &x.span,
            Atom::Record(x) => &x.span,
            Atom::List(x) => &x.span,
            Atom::Coalesce(x) => &x.span,
            Atom::Ambient(x) => &x.span,
            Atom::Caught(x) => &x.span,
        },
    }
}

/// 点数と、その道筋。同じ点数なら、先に書いた道筋。
pub(super) type Score = (i64, Vec<String>);

pub(super) fn deeper(best: &mut Score, head: &str, weight: i64, (score, path): Score) {
    if weight + score > best.0 {
        let mut whole = vec![head.to_string()];
        whole.extend(path);
        *best = (weight + score, whole);
    }
}
