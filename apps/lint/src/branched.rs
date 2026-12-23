//! 段 `branched`: op ごとに、受けた例外の `match` と、`disjoint` の材料を求めて、確かめる。

use hozo_ir::generated::{
    ArmBody, Atom, Call, Callee, Classify, ClassifySubject, Decl, EffectRef, Expr, Match,
    MatchSubject, Op, Operation, Program, StateShape, Statement, ThrowBody, Type,
};
use hozo_runtime::Error;

use crate::generated::{
    ArmUse, BranchedCalls, CaughtMatch, Disjointed, LintError, RowWrite, Rule, Written,
};
use crate::{error, find, walk};

/// 名前空間の順、その中は宣言の順に、op ごとに、材料を求めて、判定を呼ぶ（LINT_REQ3）。
pub(crate) fn branched(
    calls: &dyn BranchedCalls,
    program: &Program,
) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for decl in program.namespaces.iter().flat_map(|each| &each.decls) {
        let Decl::Op(unit) = decl else {
            continue;
        };
        let caught = calls.caught_matches(program, unit)?;
        errors.extend(calls.valid_caught_cases(&caught)?);
        let disjoints = calls.disjoints(program, unit)?;
        errors.extend(calls.valid_disjoint_throws(&disjoints)?);
        errors.extend(calls.valid_disjoint_reads(&disjoints)?);
        errors.extend(calls.valid_disjoint_rows(&disjoints)?);
    }
    Ok(errors)
}

fn statements(unit: &Op) -> &[Statement] {
    unit.body.as_ref().map_or(&[], |body| &body.statements)
}

fn classify<'a>(program: &'a Program, name: &str) -> Option<&'a Classify> {
    match find::decl(program, name)? {
        Decl::Classify(found) => Some(found),
        _ => None,
    }
}

/// MATCH_REQ9
pub(crate) fn unclassified(found: &[CaughtMatch]) -> Vec<LintError> {
    let leaking = found.iter().filter(|each| !each.unclassified.is_empty());
    leaking
        .map(|each| {
            let message = format!(
                "try のブロックが投げうる例外 {} が、分類 {} の、どのケースにも当たらない",
                each.unclassified.join("、"),
                each.classify
            );
            error(Rule::MatchReq9, &each.span, message)
        })
        .collect()
}

/// アームの組: `disjoint` は、別のアームどうしの、順のある組。`disjoint for` は、ブロックと、それ自身。
fn pairs(each: &Disjointed) -> Vec<(usize, &ArmUse, usize, &ArmUse)> {
    let arms = each.arms.iter().enumerate();
    let mut found = Vec::new();
    for (at, arm) in arms.clone() {
        for (other_at, other) in arms.clone() {
            if each.loop_.is_some() || at != other_at {
                found.push((at, arm, other_at, other));
            }
        }
    }
    found
}

/// DISJ_REQ1
pub(crate) fn throwing_arms(found: &[Disjointed]) -> Vec<LintError> {
    let mut errors = Vec::new();
    for each in found {
        for (_, arm, _, other) in pairs(each) {
            if arm.throwing && other.effectful {
                let message = match &each.loop_ {
                    Some(_) => "disjoint for のブロックが、例外を出しうるのに、効果を持つ",
                    None => "disjoint に、例外を出しうるアームと、効果を持つ、別のアームがある",
                };
                errors.push(error(Rule::DisjReq1, &each.span, message.to_string()));
            }
        }
    }
    errors
}

/// DISJ_REQ2
pub(crate) fn read_writes(found: &[Disjointed]) -> Vec<LintError> {
    let mut errors = Vec::new();
    for each in found {
        for (_, arm, _, other) in pairs(each) {
            let read = |written: &&Written| other.reads.contains(&written.state);
            for written in arm.written.iter().filter(read) {
                let message = match &each.loop_ {
                    Some(_) => format!(
                        "disjoint for のブロックが、効果で書く状態 {} を、読んでいる",
                        written.state
                    ),
                    None => format!(
                        "disjoint で、あるアームが効果で書く状態 {} を、別のアームが読んでいる",
                        written.state
                    ),
                };
                errors.push(error(Rule::DisjReq2, &each.span, message));
            }
        }
    }
    errors
}

/// 二つの値が、同じ名前か、同じ状態の、同じ要素か。
fn same(one: &Atom, other: &Atom) -> bool {
    match (one, other) {
        (Atom::Name(one), Atom::Name(other)) => one.path == other.path,
        (Atom::State(one), Atom::State(other)) => {
            one.state == other.state && one.path == other.path
        }
        _ => false,
    }
}

/// 状態一つへの、二つのアームの書き込みが、別の行に書くと言えない理由。`looped` は、`disjoint for` の、回の変数。
fn clash(one: &Written, other: &Written, looped: Option<&String>) -> Option<&'static str> {
    if !one.listed {
        return Some("並びの状態でないので、行がない");
    }
    let rows = |written: &Written| -> Option<Vec<Atom>> {
        written.writes.iter().map(|each| each.row.clone()).collect()
    };
    let unrowed = "行を受け取らない呼び出しがある";
    let Some(ones) = rows(one) else {
        return Some(unrowed);
    };
    if let Some(looped) = looped {
        let turned = |row: &Atom| match row {
            Atom::Name(name) => name.path.first() == Some(looped),
            _ => false,
        };
        return (!ones.iter().all(turned)).then_some("渡した値が、回の変数から始まらない");
    }
    let Some(others) = rows(other) else {
        return Some(unrowed);
    };
    let shared = ones
        .iter()
        .any(|row| others.iter().any(|each| same(row, each)));
    shared.then_some("同じ値を渡している")
}

/// DISJ_REQ3
pub(crate) fn shared_rows(found: &[Disjointed]) -> Vec<LintError> {
    let mut errors = Vec::new();
    for each in found {
        for (at, arm, other_at, other) in pairs(each) {
            if at > other_at {
                continue;
            }
            for written in &arm.written {
                let both = other
                    .written
                    .iter()
                    .find(|each| each.state == written.state);
                let reason = both.and_then(|both| clash(written, both, each.loop_.as_ref()));
                if let Some(reason) = reason {
                    let message = format!(
                        "disjoint の、別々に走るものが、同じ状態 {} に、効果を持つ: {reason}",
                        written.state
                    );
                    errors.push(error(Rule::DisjReq3, &each.span, message));
                }
            }
        }
    }
    errors
}

/// 例外 `exception` が当たる、分類のケース。
fn case_of<'a>(decl: &'a Classify, exception: &str) -> Option<&'a str> {
    let names = |exceptions: &Option<Vec<String>>| {
        let mut names = exceptions.iter().flatten();
        names.any(|name| name == exception)
    };
    let named = decl.cases.iter().find(|case| names(&case.exceptions));
    let rest = || decl.cases.iter().find(|case| case.rest == Some(true));
    named.or_else(rest).map(|case| case.name.as_str())
}

fn merge(into: &mut Vec<String>, more: Vec<String>) {
    for each in more {
        if !into.contains(&each) {
            into.push(each);
        }
    }
}

/// 本体を一度辿って、外へ出うる例外を求めながら、受けた例外の `match` と、`disjoint` を集める。
struct Flow<'a> {
    program: &'a Program,
    /// 受けた例外の名前と、その名前で受けうる例外。内側が、後ろ。
    held: Vec<(String, Vec<String>)>,
    caught: Vec<CaughtMatch>,
    disjoints: Vec<Disjointed>,
}

impl<'a> Flow<'a> {
    fn of(program: &'a Program, unit: &Op) -> Self {
        let mut flow = Flow {
            program,
            held: Vec::new(),
            caught: Vec::new(),
            disjoints: Vec::new(),
        };
        flow.statements(statements(unit));
        flow
    }

    /// 文の並びから、外へ出うる例外。
    fn statements(&mut self, statements: &[Statement]) -> Vec<String> {
        let mut thrown = Vec::new();
        for statement in statements {
            let more = self.statement(statement);
            merge(&mut thrown, more);
        }
        thrown
    }

    fn statement(&mut self, statement: &Statement) -> Vec<String> {
        match statement {
            Statement::Val(x) => x.expr.as_ref().map_or(Vec::new(), |expr| self.expr(expr)),
            Statement::Assign(x) => self.expr(&x.expr),
            Statement::Collect(x) => self.expr(&x.expr),
            Statement::Return(x) => self.expr(&x.expr),
            Statement::Call(x) => self.call(&x.call),
            Statement::Match(x) => self.match_(&x.match_),
            Statement::Disjoint(x) => {
                let at = self.placed(&x.span, None);
                let mut thrown = Vec::new();
                for arm in &x.arms {
                    let more = self.arm(at, &arm.statements);
                    merge(&mut thrown, more);
                }
                thrown
            }
            Statement::For(x) if x.disjoint => {
                let at = self.placed(&x.span, Some(x.var.clone()));
                self.arm(at, &x.body)
            }
            Statement::For(x) => self.statements(&x.body),
            Statement::Try(x) => {
                let tried = self.statements(&x.body);
                self.held.push((x.catch.name.clone(), tried));
                let thrown = self.statements(&x.catch.body);
                self.held.pop();
                thrown
            }
            Statement::Throw(x) => self.thrown(&x.throw),
        }
    }

    /// 外の `disjoint` を、中の `disjoint` より先に並べるために、アームを辿る前に、場所を取る。
    fn placed(&mut self, span: &hozo_ir::generated::Span, loop_: Option<String>) -> usize {
        self.disjoints.push(Disjointed {
            span: span.clone(),
            loop_,
            arms: Vec::new(),
        });
        self.disjoints.len() - 1
    }

    fn arm(&mut self, at: usize, statements: &[Statement]) -> Vec<String> {
        let thrown = self.statements(statements);
        let used = self.used(statements, !thrown.is_empty());
        self.disjoints[at].arms.push(used);
        thrown
    }

    fn expr(&mut self, expr: &Expr) -> Vec<String> {
        match expr {
            Expr::Call(x) => self.call(&x.call),
            Expr::Match(x) => self.match_(&x.match_),
            Expr::Atom(_) => Vec::new(),
        }
    }

    fn call(&self, call: &Call) -> Vec<String> {
        match &call.callee {
            Callee::Op(callee) => {
                let op = find::op(self.program, &callee.op);
                op.map_or(Vec::new(), |op| op.signature.exceptions.clone())
            }
            Callee::Effect(callee) => match &callee.effect {
                EffectRef::Named(named) => {
                    let effect = find::effect(self.program, &named.effect);
                    effect.map_or(Vec::new(), |effect| effect.throws.clone())
                }
                EffectRef::Direct(_) => Vec::new(),
            },
            Callee::Read(_) | Callee::Proceed(_) => Vec::new(),
        }
    }

    fn thrown(&self, throw: &ThrowBody) -> Vec<String> {
        match &throw.caught {
            Some(name) => self.holding(name),
            None if find::missing(&throw.exception) => Vec::new(),
            None => vec![throw.exception.clone()],
        }
    }

    fn holding(&self, name: &str) -> Vec<String> {
        let held = self.held.iter().rev().find(|(each, _)| each == name);
        held.map_or(Vec::new(), |(_, exceptions)| exceptions.clone())
    }

    fn match_(&mut self, match_: &Match) -> Vec<String> {
        let sorted = match &match_.subject {
            MatchSubject::Caught(subject) => classify(self.program, &match_.classify)
                .filter(|decl| matches!(decl.subject, ClassifySubject::Exception(_)))
                .map(|decl| (subject.name.clone(), decl, self.holding(&subject.name))),
            _ => None,
        };
        if let Some((_, decl, held)) = &sorted {
            let missed = held.iter().filter(|each| case_of(decl, each).is_none());
            self.caught.push(CaughtMatch {
                span: match_.span.clone(),
                classify: match_.classify.clone(),
                unclassified: missed.cloned().collect(),
            });
        }
        let mut thrown = Vec::new();
        for arm in &match_.arms {
            // アームの中で、投げ直す例外は、そのアームのケースに当たるものだけ。
            if let Some((name, decl, held)) = &sorted {
                let taken = |each: &&String| {
                    let case = case_of(decl, each);
                    case.is_some_and(|case| arm.cases.iter().any(|name| name == case))
                };
                let narrowed = held.iter().filter(taken).cloned().collect();
                self.held.push((name.clone(), narrowed));
            }
            let more = match &arm.body {
                ArmBody::Call(x) => self.call(&x.call),
                ArmBody::Throw(x) => self.thrown(x),
                ArmBody::Block(x) => {
                    let mut thrown = self.statements(&x.statements);
                    if let Some(value) = &x.value {
                        let more = self.expr(value);
                        merge(&mut thrown, more);
                    }
                    thrown
                }
                ArmBody::Atom(_) | ArmBody::None(_) => Vec::new(),
            };
            merge(&mut thrown, more);
            if sorted.is_some() {
                self.held.pop();
            }
        }
        thrown
    }

    /// 効果 `effect` が書く状態。
    fn writes(&self, effect: &EffectRef) -> Vec<String> {
        match effect {
            EffectRef::Named(named) => {
                let effect = find::effect(self.program, &named.effect);
                effect
                    .and_then(|effect| effect.writes.clone())
                    .unwrap_or_default()
            }
            EffectRef::Direct(direct) => vec![direct.state.clone()],
        }
    }

    /// 呼び出し `call` が、状態 `state` の行を受け取る引数に、渡した値。
    fn row(&self, call: &Call, state: &str) -> Option<Atom> {
        let element = &find::state(self.program, state)?.element;
        let bare = |type_: &'a Type| match type_ {
            Type::Case(narrowed) => &narrowed.of,
            other => other,
        };
        let rows = |params: &'a [hozo_ir::generated::OpParam]| -> Vec<&'a str> {
            let rows = params.iter().filter(|param| bare(&param.type_) == element);
            rows.map(|param| param.name.as_str()).collect()
        };
        let names = match &call.callee {
            Callee::Op(callee) => rows(&find::op(self.program, &callee.op)?.params),
            Callee::Effect(callee) => match &callee.effect {
                EffectRef::Named(named) => rows(&find::effect(self.program, &named.effect)?.params),
                EffectRef::Direct(direct) if direct.operation == Operation::Delete => Vec::new(),
                EffectRef::Direct(_) => vec!["value"],
            },
            Callee::Read(_) | Callee::Proceed(_) => Vec::new(),
        };
        let [name] = names.as_slice() else {
            return None;
        };
        let arg = call.args.iter().find(|arg| arg.param == *name);
        arg.map(|arg| arg.value.clone())
    }

    /// アーム一つの文の並びの、呼び出しのまとめ。`throwing` は、外へ、例外を出しうるか。
    fn used(&self, statements: &[Statement], throwing: bool) -> ArmUse {
        let seen = walk::seen(statements);
        let mut used = ArmUse {
            throwing,
            effectful: false,
            written: Vec::new(),
            reads: Vec::new(),
        };
        for call in &seen.calls {
            let bound = call.bound.iter().map(|bound| bound.state.clone());
            merge(&mut used.reads, bound.collect());
            let effects: Vec<&EffectRef> = match &call.callee {
                Callee::Op(callee) => {
                    let Some(op) = find::op(self.program, &callee.op) else {
                        continue;
                    };
                    merge(&mut used.reads, op.signature.reads.clone());
                    op.signature.effects.iter().collect()
                }
                Callee::Effect(callee) => vec![&callee.effect],
                Callee::Read(callee) => {
                    let read = find::read(self.program, &callee.read);
                    merge(
                        &mut used.reads,
                        read.and_then(|read| read.state.clone())
                            .into_iter()
                            .collect(),
                    );
                    Vec::new()
                }
                Callee::Proceed(_) => Vec::new(),
            };
            used.effectful |= !effects.is_empty();
            for state in effects.into_iter().flat_map(|effect| self.writes(effect)) {
                let known = used.written.iter().position(|each| each.state == state);
                let at = known.unwrap_or_else(|| {
                    let shape = find::state(self.program, &state).map(|found| &found.shape);
                    used.written.push(Written {
                        listed: shape == Some(&StateShape::List),
                        state: state.clone(),
                        writes: Vec::new(),
                    });
                    used.written.len() - 1
                });
                let writes = &mut used.written[at].writes;
                if !writes.iter().any(|each| each.span == call.span) {
                    writes.push(RowWrite {
                        span: call.span.clone(),
                        row: self.row(call, &state),
                    });
                }
            }
        }
        for atom in &seen.atoms {
            let states = walk::states(atom).into_iter().map(str::to_string);
            merge(&mut used.reads, states.collect());
        }
        for match_ in &seen.matches {
            let owned = matches!(match_.subject, MatchSubject::Classify(_));
            let decl = classify(self.program, &match_.classify).filter(|_| owned);
            if let Some(ClassifySubject::States(subject)) = decl.map(|decl| &decl.subject) {
                merge(&mut used.reads, subject.states.clone());
            }
        }
        used
    }
}

pub(crate) fn caught_matches(program: &Program, unit: &Op) -> Vec<CaughtMatch> {
    Flow::of(program, unit).caught
}

pub(crate) fn disjoints(program: &Program, unit: &Op) -> Vec<Disjointed> {
    Flow::of(program, unit).disjoints
}
