//! 単位一つの本体を、一度辿って、段 `wired` の材料を求める。

use std::collections::HashSet;

use hozo_ir::generated::{
    ArmBody, Atom, Call, Callee, DecidedBy, Decl, Decorator, EffectRef, Exception, Expr, Match,
    MatchSubject, Op, Program, Span, Statement, ThrowBody, TryStmt, Type,
};

use crate::find;
use crate::generated::{
    Block, BlockKind, Body, CallSite, Declared, EarlyRead, Entry, NameKind, PlacedStatement,
    Refusal, StatementKind, UnitKind, ValUse,
};

/// 見えている名前一つ。
struct Binding {
    name: String,
    kind: NameKind,
    /// `val` なら、`Body.vals` の添字。
    val: Option<usize>,
    /// 読めないか: 代入が、済んでいない。
    unassigned: bool,
    /// 分かれ道の、一部の道だけが、値を入れたか。
    partial: bool,
    collected: bool,
    /// 宣言を囲む `for` の数。
    loops: usize,
}

/// 囲む `disjoint` 一つの、アームの書き込み。断るのは、辿り終えたアームの書き込みだけ。
#[derive(Default)]
struct Rivals {
    /// 辿り終えたアームが、値を入れた名前。
    assigned: HashSet<usize>,
    /// 辿り終えたアームが、集めた名前。
    collected: HashSet<usize>,
    /// いまのアームが、値を入れた名前。
    assigning: HashSet<usize>,
    /// いまのアームが、集めた名前。
    collecting: HashSet<usize>,
}

struct Walk<'a> {
    program: &'a Program,
    /// 単位の名前空間。
    namespace: &'a str,
    /// 集める文、`disjoint`、`for`、`try`、`throw` の文の中を、辿らないか。
    shallow: bool,
    bindings: Vec<Binding>,
    /// 見えている名前の枠（外から）。中身は、`bindings` の添字。
    frames: Vec<Vec<usize>>,
    /// 囲む `for` ごとの、そこを抜けると、集め終わる名前（外から）。
    loops: Vec<Vec<usize>>,
    /// 囲む分かれ道ごとの、いまの道が、代入を済ませた名前（外から）。
    sinks: Vec<Vec<usize>>,
    rivals: Vec<Rivals>,
    body: Body,
}

/// op 一つの材料。`calls` の節の要素は、位置が単位の、呼び出し。
pub(crate) fn of_op(program: &Program, unit: &Op) -> Body {
    let valued = unit.returns.is_some();
    let mut walk = Walk::new(program, UnitKind::Op, &unit.name, &unit.span, valued);
    walk.body.extern_ = unit.extern_.is_some();
    walk.params(unit.params.iter().map(|param| &param.name));
    for callee in &unit.calls {
        walk.site(callee, &unit.span);
    }
    if let Some(body) = &unit.body {
        walk.outer(&body.statements);
    }
    walk.body
}

/// 例外一つの材料。
pub(crate) fn of_exception(program: &Program, unit: &Exception) -> Body {
    let mut walk = Walk::new(program, UnitKind::Exception, &unit.name, &unit.span, true);
    walk.shallow = true;
    walk.params(unit.params.iter().map(|param| &param.name));
    if let Some(body) = &unit.body {
        walk.outer(&body.statements);
    }
    walk.body
}

/// `decorator fn` 一つの材料。
pub(crate) fn of_decorator(program: &Program, unit: &Decorator) -> Body {
    let mut walk = Walk::new(program, UnitKind::Decorator, &unit.name, &unit.span, false);
    walk.params(unit.params.iter().map(|param| &param.name));
    if let Some(body) = &unit.body {
        walk.outer(&body.statements);
    }
    walk.body
}

impl<'a> Walk<'a> {
    fn new(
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

    fn params<'b>(&mut self, names: impl Iterator<Item = &'b String>) {
        for name in names {
            self.bind(name, NameKind::Param, None, false);
        }
    }

    fn outer(&mut self, statements: &[Statement]) {
        let (score, path) = nesting(statements);
        self.body.nesting = score;
        self.body.deepest = path;
        let span = self.body.span.clone();
        self.block(BlockKind::Outer, &span, statements, None);
    }

    /// 見えている名前 `name` の、`bindings` の添字。内側の枠が、先。
    fn lookup(&self, name: &str) -> Option<usize> {
        let visible = self.frames.iter().rev().flatten();
        visible.copied().find(|at| self.bindings[*at].name == name)
    }

    fn bind(&mut self, name: &str, kind: NameKind, val: Option<usize>, empty: bool) {
        self.bindings.push(Binding {
            name: name.to_string(),
            kind,
            val,
            unassigned: empty,
            partial: false,
            collected: false,
            loops: self.loops.len(),
        });
        let at = self.bindings.len() - 1;
        if let Some(frame) = self.frames.last_mut() {
            frame.push(at);
        }
    }

    /// 本体で宣言した名前。見えている名前と同じ名前は、見える名前に、加えない。
    fn declare(&mut self, name: &str, kind: NameKind, span: &Span, empty: bool) {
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

    fn assigned(&mut self, at: usize) {
        self.bindings[at].unassigned = false;
        self.bindings[at].partial = false;
        if let Some(sink) = self.sinks.last_mut() {
            sink.push(at);
        }
    }

    fn unassigned(&mut self, names: &[usize]) {
        for at in names {
            self.bindings[*at].unassigned = true;
        }
    }

    fn block(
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

    fn statement(&mut self, statement: &Statement) -> PlacedStatement {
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
    fn drained(&mut self) -> Vec<usize> {
        self.sinks
            .last_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// `catch` は、`try` の前の代入から始める。合流の後は、`try` が値を入れ、`catch` も値を入れたか、`catch` が返らない名前だけが、代入の済んだ名前。
    fn try_(&mut self, x: &TryStmt) {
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

    /// 値を入れる文か、集める文。式は、代入が済む前に、読む。
    fn entry(&mut self, collect: bool, name: &str, span: &Span, expr: &Expr) {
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
        if !self.bindings[at].collected {
            self.bindings[at].collected = true;
            let outside = self.bindings[at].loops;
            self.loops[outside].push(at);
        }
    }

    fn refusal(&self, collect: bool, at: usize) -> Option<Refusal> {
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

    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(x) => self.call(&x.call),
            Expr::Match(x) => self.match_(&x.match_, BlockKind::ValueArm),
            Expr::Atom(x) => self.atom(&x.atom),
        }
    }

    fn call(&mut self, call: &Call) {
        self.site(&call.callee, &call.span);
        for arg in &call.args {
            self.atom(&arg.value);
        }
    }

    fn site(&mut self, callee: &Callee, span: &Span) {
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

    fn thrown(&mut self, throw: &ThrowBody) {
        for arg in &throw.args {
            self.atom(&arg.value);
        }
    }

    /// 値と、その中の値の、読み出し。
    fn atom(&mut self, atom: &Atom) {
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
    fn match_(&mut self, match_: &Match, blocks: BlockKind) {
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

    fn never_call(&self, call: &Call) -> bool {
        let Callee::Op(callee) = &call.callee else {
            return false;
        };
        let op = find::op(self.program, &callee.op);
        op.is_some_and(|op| matches!(op.returns, Some(Type::Never(_))))
    }

    fn never_arm(&self, body: &ArmBody) -> bool {
        match body {
            ArmBody::Throw(_) => true,
            ArmBody::Call(x) => self.never_call(&x.call),
            ArmBody::Block(x) => x.never,
            ArmBody::Atom(_) | ArmBody::None(_) => false,
        }
    }

    fn never_match(&self, match_: &Match) -> bool {
        !match_.arms.is_empty() && match_.arms.iter().all(|arm| self.never_arm(&arm.body))
    }
}

fn expr_span(expr: &Expr) -> &Span {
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
type Score = (i64, Vec<String>);

fn deeper(best: &mut Score, head: &str, weight: i64, (score, path): Score) {
    if weight + score > best.0 {
        let mut whole = vec![head.to_string()];
        whole.extend(path);
        *best = (weight + score, whole);
    }
}

/// 文の並びの、入れ子の点数と、その道筋。
fn nesting(statements: &[Statement]) -> Score {
    let mut best = (0, Vec::new());
    for statement in statements {
        match statement {
            Statement::For(x) if x.disjoint => {
                deeper(&mut best, "disjoint for", 2, nesting(&x.body))
            }
            Statement::For(x) => deeper(&mut best, "for", 1, nesting(&x.body)),
            Statement::Disjoint(x) => {
                for arm in &x.arms {
                    deeper(&mut best, "disjoint", 2, nesting(&arm.statements));
                }
            }
            Statement::Try(x) => {
                deeper(&mut best, "try", 2, nesting(&x.body));
                // 受けた例外の `match` だけの `catch` は、その `match` を、`try` の一部に数える
                let caught = match x.catch.body.as_slice() {
                    [Statement::Match(only)]
                        if matches!(only.match_.subject, MatchSubject::Caught(_)) =>
                    {
                        arms_nesting(&only.match_)
                    }
                    body => nesting(body),
                };
                deeper(&mut best, "try", 2, caught);
            }
            Statement::Match(x) => deeper(&mut best, "match", 2, arms_nesting(&x.match_)),
            Statement::Val(x) => {
                if let Some(expr) = &x.expr {
                    expr_nesting(&mut best, expr);
                }
            }
            Statement::Assign(x) => expr_nesting(&mut best, &x.expr),
            Statement::Collect(x) => expr_nesting(&mut best, &x.expr),
            Statement::Return(x) => expr_nesting(&mut best, &x.expr),
            Statement::Call(_) | Statement::Throw(_) => {}
        }
    }
    best
}

fn expr_nesting(best: &mut Score, expr: &Expr) {
    if let Expr::Match(x) = expr {
        deeper(best, "match", 2, arms_nesting(&x.match_));
    }
}

fn arms_nesting(match_: &Match) -> Score {
    let mut best = (0, Vec::new());
    for arm in &match_.arms {
        let ArmBody::Block(block) = &arm.body else {
            continue;
        };
        let inner = nesting(&block.statements);
        if inner.0 > best.0 {
            best = inner;
        }
        if let Some(value) = &block.value {
            let mut valued = (0, Vec::new());
            expr_nesting(&mut valued, value);
            if valued.0 > best.0 {
                best = valued;
            }
        }
    }
    best
}
