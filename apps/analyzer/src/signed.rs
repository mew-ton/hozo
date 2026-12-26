//! op の `inferred` と `own` と `signature` の計算（ANALYZER_REQ70、ANALYZER_REQ71、ANALYZER_REQ72、ANALYZER_REQ73）。

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    Application, ArmBody, Atom, Call, Callee, CatchMode, ClassifySubject, Decl, Decorator,
    DecoratorTarget, EffectRef, EffectState, Expr, Inferred, Match, MatchSubject, NamedEffect, Op,
    Operation, ReadRef, RelationKind, Signature, SignatureRelation, Statement, SuccessEffect,
    ThrowBody, ThrowsClause, Type,
};

use crate::bodies::{firsts, name_of, spaces};
use crate::built::MISSING_PREFIX;
use crate::carried::{passed, Known};

/// 文の中に書いたもののうち、計算に要るもの。
enum Seen<'a> {
    /// 値の中の `StateAtom` の state。
    State(&'a str),
    /// 引数の値を見た後の、呼び出し。
    Call(&'a Call),
    /// 対象を書かない `match` の、classify。
    Owned(&'a str),
}

fn atom<'a>(value: &'a Atom, see: &mut dyn FnMut(Seen<'a>)) {
    match value {
        Atom::State(value) => see(Seen::State(&value.state)),
        Atom::Record(value) => {
            for field in &value.fields {
                atom(&field.value, see);
            }
        }
        Atom::List(value) => {
            for item in &value.items {
                atom(&item.value, see);
            }
        }
        Atom::Coalesce(value) => {
            atom(&value.value, see);
            atom(&value.fallback, see);
        }
        Atom::Name(_) | Atom::Literal(_) | Atom::None(_) | Atom::Ambient(_) | Atom::Caught(_) => {}
    }
}

fn call<'a>(called: &'a Call, see: &mut dyn FnMut(Seen<'a>)) {
    for arg in &called.args {
        atom(&arg.value, see);
    }
    see(Seen::Call(called));
}

fn matched<'a>(found: &'a Match, see: &mut dyn FnMut(Seen<'a>)) {
    match &found.subject {
        MatchSubject::Value(subject) => atom(&subject.atom, see),
        MatchSubject::Classify(_) => see(Seen::Owned(&found.classify)),
        MatchSubject::Caught(_) => {}
    }
    for arm in &found.arms {
        match &arm.body {
            ArmBody::Call(body) => call(&body.call, see),
            ArmBody::Atom(body) => atom(&body.atom, see),
            ArmBody::None(_) => {}
            ArmBody::Throw(body) => {
                for arg in &body.args {
                    atom(&arg.value, see);
                }
            }
            ArmBody::Block(body) => {
                statements(&body.statements, see);
                if let Some(value) = &body.value {
                    expr(value, see);
                }
            }
        }
    }
}

fn expr<'a>(written: &'a Expr, see: &mut dyn FnMut(Seen<'a>)) {
    match written {
        Expr::Call(written) => call(&written.call, see),
        Expr::Match(written) => matched(&written.match_, see),
        Expr::Atom(written) => atom(&written.atom, see),
    }
}

/// 文と、その中のブロックに書いたものを、書いた順に見る。
fn statements<'a>(written: &'a [Statement], see: &mut dyn FnMut(Seen<'a>)) {
    for statement in written {
        match statement {
            Statement::Val(statement) => {
                if let Some(value) = &statement.expr {
                    expr(value, see);
                }
            }
            Statement::Assign(statement) => expr(&statement.expr, see),
            Statement::Collect(statement) => expr(&statement.expr, see),
            Statement::Return(statement) => expr(&statement.expr, see),
            Statement::Call(statement) => call(&statement.call, see),
            Statement::Match(statement) => matched(&statement.match_, see),
            Statement::Disjoint(statement) => {
                for arm in &statement.arms {
                    statements(&arm.statements, see);
                }
            }
            Statement::For(statement) => {
                atom(&statement.of, see);
                statements(&statement.body, see);
            }
            Statement::Try(statement) => {
                statements(&statement.body, see);
                statements(&statement.catch.body, see);
            }
            Statement::Throw(statement) => {
                for arg in &statement.throw.args {
                    atom(&arg.value, see);
                }
            }
        }
    }
}

/// 同じ名前は、最初の一つだけ。代わりの名前は、入れない。
fn add(found: &mut Vec<String>, name: &str) {
    if !name.starts_with(MISSING_PREFIX) && !found.iter().any(|before| before == name) {
        found.push(name.to_string());
    }
}

/// 効果を見分ける綴り。
fn key(effect: &EffectRef) -> String {
    match effect {
        EffectRef::Named(effect) => format!("named {}", effect.effect),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("direct {} {operation}", effect.state)
        }
    }
}

/// 前の状態に、後ろの状態が続いたときの、状態。
fn then(before: &EffectState, after: &EffectState) -> EffectState {
    match (before, after) {
        (EffectState::Kept, _) | (_, EffectState::Kept) => EffectState::Kept,
        (EffectState::Prevented, EffectState::Prevented) => EffectState::Prevented,
        _ => EffectState::Unknown,
    }
}

/// 二つの道が合流したときの、状態。
fn meet(one: &EffectState, other: &EffectState) -> EffectState {
    match one == other {
        true => one.clone(),
        false => EffectState::Unknown,
    }
}

/// 効果の綴りから、今の状態。ないものは、起きていない。
type States = HashMap<String, EffectState>;

fn state_of(states: &States, effect: &str) -> EffectState {
    states
        .get(effect)
        .cloned()
        .unwrap_or(EffectState::Prevented)
}

fn meet_states(one: &States, other: &States) -> States {
    let effects = one.keys().chain(other.keys());
    effects
        .map(|effect| {
            let met = meet(&state_of(one, effect), &state_of(other, effect));
            (effect.clone(), met)
        })
        .collect()
}

/// 投げる例外と、起こす効果と、その状態。例外と効果は、同じものは、最初の一つだけ。代わりの名前は、入れない。
#[derive(Clone, Default)]
struct Outcome {
    exceptions: Vec<String>,
    effects: Vec<EffectRef>,
    /// 例外と、効果の綴りの組から、例外が起きたときの、効果の状態。ないものは、決まらない。
    relations: HashMap<(String, String), EffectState>,
    /// 効果の綴りから、成功したときの、効果の状態。ないものは、起きた。
    success: HashMap<String, EffectState>,
}

impl Outcome {
    /// 例外を足す。足したら、真。
    fn throws(&mut self, exception: &str) -> bool {
        let before = self.exceptions.len();
        add(&mut self.exceptions, exception);
        self.exceptions.len() > before
    }

    /// 効果を足す。足したら、真。
    fn causes(&mut self, effect: &EffectRef) -> bool {
        let name = match effect {
            EffectRef::Named(effect) => &effect.effect,
            EffectRef::Direct(effect) => &effect.state,
        };
        let adds = !name.starts_with(MISSING_PREFIX) && !self.effects.contains(effect);
        if adds {
            self.effects.push(effect.clone());
        }
        adds
    }

    fn joins(&mut self, other: &Outcome) {
        for exception in &other.exceptions {
            self.throws(exception);
        }
        for effect in &other.effects {
            self.causes(effect);
        }
    }

    fn relation(&self, exception: &str, effect: &EffectRef) -> EffectState {
        let found = self.relations.get(&(exception.to_string(), key(effect)));
        found.cloned().unwrap_or(EffectState::Unknown)
    }

    fn relate(&mut self, exception: &str, effect: &EffectRef, state: EffectState) {
        self.relations
            .insert((exception.to_string(), key(effect)), state);
    }

    fn succeeded(&self, effect: &EffectRef) -> EffectState {
        self.success
            .get(&key(effect))
            .cloned()
            .unwrap_or(EffectState::Kept)
    }

    fn succeeds(&mut self, effect: &EffectRef, state: EffectState) {
        self.success.insert(key(effect), state);
    }

    /// 例外を除く。
    fn drops(&mut self, exception: &str) {
        self.exceptions.retain(|thrown| thrown != exception);
        self.relations.retain(|(thrown, _), _| thrown != exception);
    }

    /// 例外と、どの効果との組も、同じ状態にする。
    fn relate_exception(&mut self, exception: &str, state: &EffectState) {
        for effect in self.effects.clone() {
            self.relate(exception, &effect, state.clone());
        }
    }

    /// 効果と、どの例外との組も、同じ状態にする。
    fn relate_effect(&mut self, effect: &EffectRef, state: &EffectState) {
        for exception in self.exceptions.clone() {
            self.relate(&exception, effect, state.clone());
        }
    }

    /// 効果 `own` の投げる例外を足す。`own` を持たなければ、どの効果も、ほかの効果。
    fn thrown_by(&mut self, exception: &str, own: Option<&EffectRef>) {
        let existed = self.exceptions.iter().any(|thrown| thrown == exception);
        self.throws(exception);
        for effect in self.effects.clone() {
            let state = match own == Some(&effect) {
                true => EffectState::Prevented,
                false => EffectState::Unknown,
            };
            let state = match existed {
                true => meet(&self.relation(exception, &effect), &state),
                false => state,
            };
            self.relate(exception, &effect, state);
        }
    }

    /// 節を足す: 節の例外と、どの効果との組も、その節一つの、節の状態。前からある例外は、違えば、決まらない。
    fn declares(&mut self, clauses: &[ThrowsClause], application: &Application) {
        for clause in clauses {
            let state = clause_state(std::slice::from_ref(clause));
            for exception in clause
                .exceptions
                .iter()
                .flat_map(|name| spelled(application, name))
            {
                let existed = self.exceptions.contains(&exception);
                self.throws(&exception);
                for effect in self.effects.clone() {
                    let state = match existed {
                        true => meet(&self.relation(&exception, &effect), &state),
                        false => state.clone(),
                    };
                    self.relate(&exception, &effect, state);
                }
            }
        }
    }
}

/// op の `throws` の節の言う、例外 `exception` が起きたときの、効果の状態。
fn declared_state(op: &Op, exception: &str) -> EffectState {
    let clauses = op.throws.iter();
    clause_state(clauses.filter(|clause| clause.exceptions.iter().any(|name| name == exception)))
}

/// 診断の文に書く、効果の名前: 効果の宣言の名前か、`state.操作`。
pub(crate) fn effect_name(effect: &EffectRef) -> String {
    match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    }
}

/// 診断の文に書く、効果の状態。
pub(crate) fn state_word(state: &EffectState) -> &'static str {
    match state {
        EffectState::Kept => "起きた（kept）",
        EffectState::Prevented => "起きていない（prevented）",
        EffectState::Unknown => "決まらない（unknown）",
    }
}

/// `throws` の節の言う状態と、`own` の状態が違う、最初の、例外と効果の組と、その二つの状態（ANALYZER_REQ97）。
pub(crate) fn contradicted(op: &Op) -> Option<(&str, &EffectRef, EffectState, &EffectState)> {
    let listed = op.throws.iter().flat_map(|clause| &clause.exceptions);
    listed.into_iter().find_map(|exception| {
        let said = declared_state(op, exception);
        if said == EffectState::Unknown {
            return None;
        }
        let pairs = op.own.relations.iter();
        let differs = pairs
            .filter(|pair| &pair.exception == exception)
            .find(|pair| pair.state != said)?;
        Some((exception.as_str(), &differs.effect, said, &differs.state))
    })
}

/// 元の例外と効果 `own` に、出どころごとの結果 `results` を合わせたもの。
fn merged(own: &Outcome, results: &[Outcome]) -> Outcome {
    let mut found = Outcome::default();
    let stays = |has: &dyn Fn(&Outcome) -> bool| results.iter().all(has);
    for exception in &own.exceptions {
        if stays(&|result| result.exceptions.contains(exception)) {
            found.exceptions.push(exception.clone());
        }
    }
    for effect in &own.effects {
        if stays(&|result| result.effects.contains(effect)) {
            found.effects.push(effect.clone());
        }
    }
    for result in results {
        for exception in &result.exceptions {
            if !own.exceptions.contains(exception) {
                found.throws(exception);
            }
        }
        for effect in &result.effects {
            if !own.effects.contains(effect) {
                found.causes(effect);
            }
        }
    }
    for effect in found.effects.clone() {
        let caused = own.effects.contains(&effect);
        for exception in found.exceptions.clone() {
            let was = (caused && own.exceptions.contains(&exception))
                .then(|| own.relation(&exception, &effect));
            let holds = |result: &&Outcome| {
                result.exceptions.contains(&exception) && result.effects.contains(&effect)
            };
            let states = results.iter().filter(holds);
            let states = states.map(|result| result.relation(&exception, &effect));
            found.relate(&exception, &effect, decided(was, states));
        }
        let was = caused.then(|| own.succeeded(&effect));
        let states = results
            .iter()
            .filter(|result| result.effects.contains(&effect));
        let states = states.map(|result| result.succeeded(&effect));
        found.succeeds(&effect, decided(was, states));
    }
    found
}

/// 元の状態 `was` と、出どころごとの結果の状態 `states` から、決まる状態。
fn decided(was: Option<EffectState>, states: impl Iterator<Item = EffectState>) -> EffectState {
    let mut changed = states.filter(|state| Some(state) != was.as_ref());
    match changed.next() {
        Some(first) => match changed.all(|state| state == first) {
            true => first,
            false => EffectState::Unknown,
        },
        None => was.unwrap_or(EffectState::Unknown),
    }
}

/// 節の `relations` の言う、状態。
fn clause_state<'c>(clauses: impl IntoIterator<Item = &'c ThrowsClause>) -> EffectState {
    let kinds: Vec<&RelationKind> = clauses
        .into_iter()
        .flat_map(|clause| clause.relations.iter().map(|relation| &relation.kind))
        .collect();
    let prevents = kinds.contains(&&RelationKind::Prevents);
    let keeps = kinds.contains(&&RelationKind::Keeps);
    match (prevents, keeps) {
        (true, false) => EffectState::Prevented,
        (false, true) => EffectState::Kept,
        _ => EffectState::Unknown,
    }
}

/// 文を囲む、`catch` のブロック。
struct Catching<'s> {
    name: &'s str,
    /// その try の受ける例外。
    caught: Vec<String>,
    /// ブロックの中で、同じ名前の受けた例外を対象にする `match` の、囲むアーム（内側が、後ろ）: classify と、受けるケース。
    arms: Vec<(&'s str, &'s [String])>,
}

/// 文の例外と効果を、書いた順に集める。
struct Flow<'s, 'a, 'g> {
    signing: &'g mut Signing<'a>,
    /// 例外と効果を決める op の、名前空間。
    space: &'s str,
    /// 包んだ関数の、例外と効果。
    proceed: &'s Outcome,
    effects: Outcome,
    /// 例外の行き先。先頭は、文の例外。後ろは、囲む try の受ける例外（内側が、後ろ）。
    sinks: Vec<Vec<String>>,
    catching: Vec<Catching<'s>>,
}

impl<'s> Flow<'s, '_, '_> {
    fn thrown(&mut self, exception: &str) {
        if let Some(sink) = self.sinks.last_mut() {
            add(sink, exception);
        }
    }

    fn call(&mut self, called: &Call) {
        let found = self
            .signing
            .callee_outcome(&called.callee, self.space, self.proceed);
        found
            .exceptions
            .iter()
            .for_each(|exception| self.thrown(exception));
        for effect in &found.effects {
            self.effects.causes(effect);
        }
    }

    fn throw(&mut self, body: &ThrowBody) {
        let Some(name) = &body.caught else {
            self.thrown(&body.exception);
            return;
        };
        let Some(catching) = self
            .catching
            .iter()
            .rev()
            .find(|catching| catching.name == name)
        else {
            return;
        };
        let rethrown: Vec<String> = catching
            .caught
            .iter()
            .filter(|exception| {
                catching.arms.last().is_none_or(|(classify, cases)| {
                    let hit = self.signing.case_of(classify, exception);
                    hit.is_some_and(|case| cases.contains(&case))
                })
            })
            .cloned()
            .collect();
        rethrown.iter().for_each(|exception| self.thrown(exception));
    }

    fn matched(&mut self, found: &'s Match) {
        let caught = match &found.subject {
            MatchSubject::Caught(subject) => Some(subject.name.as_str()),
            _ => None,
        };
        for arm in &found.arms {
            let entered = caught.and_then(|name| {
                let catching = self.catching.iter_mut().rev().find(|c| c.name == name)?;
                catching
                    .arms
                    .push((found.classify.as_str(), arm.cases.as_slice()));
                Some(name)
            });
            match &arm.body {
                ArmBody::Call(body) => self.call(&body.call),
                ArmBody::Throw(body) => self.throw(body),
                ArmBody::Block(body) => {
                    self.statements(&body.statements);
                    if let Some(value) = &body.value {
                        self.expr(value);
                    }
                }
                ArmBody::Atom(_) | ArmBody::None(_) => {}
            }
            if let Some(name) = entered {
                if let Some(catching) = self.catching.iter_mut().rev().find(|c| c.name == name) {
                    catching.arms.pop();
                }
            }
        }
    }

    fn expr(&mut self, written: &'s Expr) {
        match written {
            Expr::Call(written) => self.call(&written.call),
            Expr::Match(written) => self.matched(&written.match_),
            Expr::Atom(_) => {}
        }
    }

    fn statements(&mut self, written: &'s [Statement]) {
        for statement in written {
            match statement {
                Statement::Val(statement) => {
                    if let Some(value) = &statement.expr {
                        self.expr(value);
                    }
                }
                Statement::Assign(statement) => self.expr(&statement.expr),
                Statement::Collect(statement) => self.expr(&statement.expr),
                Statement::Return(statement) => self.expr(&statement.expr),
                Statement::Call(statement) => self.call(&statement.call),
                Statement::Match(statement) => self.matched(&statement.match_),
                Statement::Disjoint(statement) => {
                    for arm in &statement.arms {
                        self.statements(&arm.statements);
                    }
                }
                Statement::For(statement) => self.statements(&statement.body),
                Statement::Try(statement) => {
                    self.sinks.push(Vec::new());
                    self.statements(&statement.body);
                    let caught = self.sinks.pop().unwrap_or_default();
                    self.catching.push(Catching {
                        name: &statement.catch.name,
                        caught,
                        arms: Vec::new(),
                    });
                    self.statements(&statement.catch.body);
                    self.catching.pop();
                }
                Statement::Throw(statement) => self.throw(&statement.throw),
            }
        }
    }
}

/// 文を、書いた順に辿って、例外の出どころと、効果の状態を集める。
struct Paths<'s, 'a, 'g> {
    signing: &'g mut Signing<'a>,
    space: &'s str,
    proceed: &'s Outcome,
    /// 例外の出どころ: 例外と、そのときの状態。先頭は、文の出どころ。後ろは、囲む try の受ける例外の出どころ。
    sinks: Vec<Vec<(String, States)>>,
    /// 囲む `catch` の名前と、辿っている受けた例外（内側が、後ろ）。
    bound: Vec<(&'s str, String)>,
}

impl<'s> Paths<'s, '_, '_> {
    fn thrown(&mut self, exception: &str, states: States) {
        if exception.starts_with(MISSING_PREFIX) {
            return;
        }
        if let Some(sink) = self.sinks.last_mut() {
            sink.push((exception.to_string(), states));
        }
    }

    fn call(&mut self, called: &Call, mut now: States) -> Option<States> {
        let callee = self
            .signing
            .callee_outcome(&called.callee, self.space, self.proceed);
        for exception in &callee.exceptions {
            let mut states = now.clone();
            for effect in &callee.effects {
                let effect_key = key(effect);
                let state = then(
                    &state_of(&now, &effect_key),
                    &callee.relation(exception, effect),
                );
                states.insert(effect_key, state);
            }
            self.thrown(exception, states);
        }
        if let Callee::Op(op) = &called.callee {
            let returns = self.signing.op(&op.op).map(|op| &op.returns);
            if matches!(returns, Some(Some(Type::Never(_)))) {
                return None;
            }
        }
        for effect in &callee.effects {
            let effect_key = key(effect);
            let state = then(&state_of(&now, &effect_key), &callee.succeeded(effect));
            now.insert(effect_key, state);
        }
        Some(now)
    }

    fn throw(&mut self, body: &ThrowBody, now: States) -> Option<States> {
        let exception = match &body.caught {
            Some(name) => {
                let bound = self.bound.iter().rev().find(|(caught, _)| caught == name);
                bound.map(|(_, exception)| exception.clone())
            }
            None => Some(body.exception.clone()),
        };
        if let Some(exception) = exception {
            self.thrown(&exception, now);
        }
        None
    }

    fn matched(&mut self, found: &'s Match, now: States) -> Option<States> {
        let caught = match &found.subject {
            MatchSubject::Caught(subject) => {
                let bound = self
                    .bound
                    .iter()
                    .rev()
                    .find(|(name, _)| *name == subject.name);
                let case = bound
                    .and_then(|(_, exception)| self.signing.case_of(&found.classify, exception));
                Some(case)
            }
            _ => None,
        };
        let mut ends: Vec<States> = Vec::new();
        for arm in &found.arms {
            if let Some(case) = &caught {
                if !case.as_ref().is_some_and(|case| arm.cases.contains(case)) {
                    continue;
                }
            }
            let end = match &arm.body {
                ArmBody::Call(body) => self.call(&body.call, now.clone()),
                ArmBody::Throw(body) => self.throw(body, now.clone()),
                ArmBody::Block(body) => {
                    let end = self.statements(&body.statements, now.clone());
                    match (&body.value, end) {
                        (Some(value), Some(end)) => self.expr(value, end),
                        (_, end) => end,
                    }
                }
                ArmBody::Atom(_) | ArmBody::None(_) => Some(now.clone()),
            };
            ends.extend(end);
        }
        ends.into_iter()
            .reduce(|one, other| meet_states(&one, &other))
    }

    fn expr(&mut self, written: &'s Expr, now: States) -> Option<States> {
        match written {
            Expr::Call(written) => self.call(&written.call, now),
            Expr::Match(written) => self.matched(&written.match_, now),
            Expr::Atom(_) => Some(now),
        }
    }

    fn statements(&mut self, written: &'s [Statement], mut now: States) -> Option<States> {
        for statement in written {
            now = match statement {
                Statement::Val(statement) => match &statement.expr {
                    Some(value) => self.expr(value, now)?,
                    None => now,
                },
                Statement::Assign(statement) => self.expr(&statement.expr, now)?,
                Statement::Collect(statement) => self.expr(&statement.expr, now)?,
                Statement::Return(statement) => self.expr(&statement.expr, now)?,
                Statement::Call(statement) => self.call(&statement.call, now)?,
                Statement::Match(statement) => self.matched(&statement.match_, now)?,
                Statement::Disjoint(statement) => {
                    for arm in &statement.arms {
                        now = self.statements(&arm.statements, now)?;
                    }
                    now
                }
                Statement::For(statement) => {
                    // 状態は、効果ごとに、一度の合流で、変わらなくなる。一度目の出どころは、二度目の
                    // 出どころと合流しても、二度目の状態のまま。
                    let entry = match self.statements(&statement.body, now.clone()) {
                        Some(end) => meet_states(&now, &end),
                        None => now,
                    };
                    self.statements(&statement.body, entry.clone());
                    entry
                }
                Statement::Try(statement) => {
                    self.sinks.push(Vec::new());
                    let end = self.statements(&statement.body, now);
                    let mut caught: Vec<(String, States)> = Vec::new();
                    for (exception, states) in self.sinks.pop().unwrap_or_default() {
                        match caught.iter_mut().find(|(before, _)| *before == exception) {
                            Some((_, before)) => *before = meet_states(before, &states),
                            None => caught.push((exception, states)),
                        }
                    }
                    let mut ends: Vec<States> = end.into_iter().collect();
                    for (exception, states) in caught {
                        self.bound.push((&statement.catch.name, exception));
                        ends.extend(self.statements(&statement.catch.body, states));
                        self.bound.pop();
                    }
                    ends.into_iter()
                        .reduce(|one, other| meet_states(&one, &other))?
                }
                Statement::Throw(statement) => self.throw(&statement.throw, now)?,
            };
        }
        Some(now)
    }
}

/// 節に書いた例外の名前。`$param:名前` は、適用の引数の値の名前。
fn spelled(application: &Application, name: &str) -> Vec<String> {
    passed(application, name).unwrap_or_else(|| vec![name.to_string()])
}

struct Signing<'a> {
    /// 名前から、その名前の宣言へ。
    firsts: &'a HashMap<String, Decl>,
    /// 循環の op の名前。
    cyclic: HashSet<String>,
    /// 名前の指す op の、読む state。
    reads: HashMap<String, Vec<String>>,
    /// 名前の指す宣言の、名前空間。
    spaces: HashMap<String, String>,
    known: &'a Known,
    /// 名前の指す op の、内から見た（偽）、外から見た（真）、例外と効果。
    outcomes: HashMap<(String, bool), Outcome>,
    /// 名前の指す op が、純粋か。
    pure: HashMap<String, bool>,
}

impl<'a> Signing<'a> {
    fn op(&self, name: &str) -> Option<&'a Op> {
        match self.firsts.get(name) {
            Some(Decl::Op(op)) => Some(op),
            _ => None,
        }
    }

    /// op に付けた、本体を持つデコレータの、本体の文。
    fn wrapping(&self, op: &Op) -> Vec<&'a [Statement]> {
        let carriers = op
            .decorators
            .iter()
            .filter_map(|application| self.known.carrier(application, &DecoratorTarget::Op));
        let bodies = carriers.filter_map(|carrier| carrier.body.as_ref());
        bodies.map(|body| body.statements.as_slice()).collect()
    }

    /// 本体と、本体を持つデコレータの本体の、文。
    fn bodies<'b>(&self, op: &'b Op) -> Vec<&'b [Statement]>
    where
        'a: 'b,
    {
        let own = op.body.iter().map(|body| body.statements.as_slice());
        own.chain(self.wrapping(op)).collect()
    }

    /// op から、呼び出しの辺で行ける op。
    fn edges(&self, op: &Op) -> Vec<String> {
        let mut found = Vec::new();
        let mut reach = |name: &str| {
            if self.op(name).is_some() {
                add(&mut found, name);
            }
        };
        for body in self.bodies(op) {
            statements(body, &mut |written| {
                if let Seen::Call(Call {
                    callee: Callee::Op(callee),
                    ..
                }) = written
                {
                    reach(&callee.op);
                }
            });
        }
        let carried = op.carried.calls.iter().map(|carried| &carried.callee);
        for callee in op.calls.iter().chain(carried) {
            if let Callee::Op(callee) = callee {
                reach(&callee.op);
            }
        }
        found
    }

    /// 呼び出しの辺を、一つ以上辿って、自分に戻る op を、循環の op にする。
    fn cycles(&mut self) {
        let edges: HashMap<&String, Vec<String>> = self
            .firsts
            .iter()
            .filter_map(|(name, decl)| match decl {
                Decl::Op(op) => Some((name, self.edges(op))),
                _ => None,
            })
            .collect();
        for start in edges.keys() {
            let mut reached: HashSet<&String> = HashSet::new();
            let mut waiting: Vec<&String> = edges[*start].iter().collect();
            while let Some(next) = waiting.pop() {
                if reached.insert(next) {
                    waiting.extend(edges.get(next).into_iter().flatten());
                }
            }
            if reached.contains(*start) {
                self.cyclic.insert((*start).clone());
            }
        }
    }

    fn read_state(&self, read: &str) -> Option<&'a str> {
        match self.firsts.get(read) {
            Some(Decl::Read(read)) => read.state.as_deref(),
            _ => None,
        }
    }

    /// 相手の読む state。
    fn callee_reads(&mut self, callee: &Callee) -> Vec<String> {
        match callee {
            Callee::Op(callee) => match self.op(&callee.op) {
                Some(op) => self.named_reads(op),
                None => Vec::new(),
            },
            Callee::Read(callee) => self
                .read_state(&callee.read)
                .map(str::to_string)
                .into_iter()
                .collect(),
            _ => Vec::new(),
        }
    }

    /// 文の読む state。
    fn statement_reads(&mut self, written: &[Statement], found: &mut Vec<String>) {
        let mut seen = Vec::new();
        statements(written, &mut |written| seen.push(written));
        for written in seen {
            match written {
                Seen::State(state) => add(found, state),
                Seen::Call(call) => {
                    for bound in &call.bound {
                        add(found, &bound.state);
                    }
                    for state in self.callee_reads(&call.callee) {
                        add(found, &state);
                    }
                }
                Seen::Owned(classify) => {
                    if let Some(Decl::Classify(classify)) = self.firsts.get(classify) {
                        if let ClassifySubject::States(subject) = &classify.subject {
                            for state in &subject.states {
                                add(found, state);
                            }
                        }
                    }
                }
            }
        }
    }

    /// 例外 classify で、例外の当たるケース。
    fn case_of(&self, classify: &str, exception: &str) -> Option<String> {
        let Some(Decl::Classify(classify)) = self.firsts.get(classify) else {
            return None;
        };
        let holds = |exceptions: &Option<Vec<String>>| {
            exceptions
                .as_ref()
                .is_some_and(|names| names.iter().any(|name| name == exception))
        };
        let listed = classify.cases.iter().find(|case| holds(&case.exceptions));
        let rest = classify.cases.iter().find(|case| case.rest == Some(true));
        listed.or(rest).map(|case| case.name.clone())
    }

    /// 効果の投げる例外。
    fn effect_throws(&self, effect: &EffectRef) -> &'a [String] {
        match effect {
            EffectRef::Named(effect) => match self.firsts.get(&effect.effect) {
                Some(Decl::Effect(effect)) => &effect.throws,
                _ => &[],
            },
            EffectRef::Direct(_) => &[],
        }
    }

    /// 名前空間 `space` に書いた相手の、例外と効果。
    fn callee_outcome(&mut self, callee: &Callee, space: &str, proceed: &Outcome) -> Outcome {
        match callee {
            Callee::Op(callee) => match self.op(&callee.op) {
                Some(op) => {
                    let outside = self.spaces.get(&op.name).is_some_and(|own| own != space);
                    self.named_outcome(op, outside)
                }
                None => Outcome::default(),
            },
            Callee::Effect(callee) => {
                let mut found = Outcome::default();
                found.causes(&callee.effect);
                found.succeeds(&callee.effect, EffectState::Kept);
                for exception in self.effect_throws(&callee.effect) {
                    found.throws(exception);
                    found.relate(exception, &callee.effect, EffectState::Prevented);
                }
                found
            }
            Callee::Proceed(_) => proceed.clone(),
            Callee::Read(_) => Outcome::default(),
        }
    }

    /// 文の例外と効果。
    fn body_outcome(&mut self, written: &[Statement], space: &str, proceed: &Outcome) -> Outcome {
        let mut flow = Flow {
            signing: self,
            space,
            proceed,
            effects: Outcome::default(),
            sinks: vec![Vec::new()],
            catching: Vec::new(),
        };
        flow.statements(written);
        let mut found = Outcome::default();
        for exception in flow.sinks.concat() {
            found.throws(&exception);
        }
        found.joins(&flow.effects);
        let mut paths = Paths {
            signing: self,
            space,
            proceed,
            sinks: vec![Vec::new()],
            bound: Vec::new(),
        };
        let end = paths.statements(written, States::new());
        let sources = paths.sinks.concat();
        for effect in found.effects.clone() {
            let effect_key = key(&effect);
            for exception in found.exceptions.clone() {
                let states = sources.iter().filter(|(thrown, _)| *thrown == exception);
                let states = states.map(|(_, states)| state_of(states, &effect_key));
                if let Some(state) = states.reduce(|one, other| meet(&one, &other)) {
                    found.relate(&exception, &effect, state);
                }
            }
            let state = match &end {
                Some(end) => state_of(end, &effect_key),
                None => EffectState::Prevented,
            };
            found.succeeds(&effect, state);
        }
        found
    }

    /// 名前の指す op の、例外と効果。
    fn named_outcome(&mut self, op: &'a Op, outside: bool) -> Outcome {
        let key = (op.name.clone(), outside);
        if let Some(found) = self.outcomes.get(&key) {
            return found.clone();
        }
        let space = self.spaces.get(&op.name).cloned().unwrap_or_default();
        let found = self.op_outcome(op, &space, outside, self.cyclic.contains(&op.name));
        self.outcomes.insert(key, found.clone());
        found
    }

    /// 名前空間 `space` の op の、例外と効果と、その状態。`outside` は、外から見るか。`cyclic` は、op が、循環の op か。
    fn op_outcome(&mut self, op: &Op, space: &str, outside: bool, cyclic: bool) -> Outcome {
        let own = self.own_outcome(op, space, cyclic).1;
        let mut results = vec![self.carried_outcome(op, space, cyclic, &own)];
        for application in op.decorators.iter().rev() {
            if let Some(carrier) = self.known.carrier(application, &DecoratorTarget::Op) {
                let seen = (space, outside, cyclic);
                results.push(self.applied_outcome(application, carrier, seen, &own));
            }
        }
        merged(&own, &results)
    }

    /// デコレータを当てる前の、op の例外と効果と、その状態。一つめは、本体か `calls` から算出した効果。
    fn own_outcome(&mut self, op: &Op, space: &str, cyclic: bool) -> (Vec<EffectRef>, Outcome) {
        let none = Outcome::default();
        let mut found = Outcome::default();
        if !cyclic {
            match &op.body {
                Some(body) => found = self.body_outcome(&body.statements, space, &none),
                None => {
                    for callee in &op.calls {
                        found.joins(&self.callee_outcome(callee, space, &none));
                    }
                    for effect in found.effects.clone() {
                        found.succeeds(&effect, EffectState::Unknown);
                    }
                }
            }
        }
        let inferred = found.effects.clone();
        for exception in op.throws.iter().flat_map(|clause| &clause.exceptions) {
            if found.throws(exception) {
                found.relate_exception(exception, &declared_state(op, exception));
            }
        }
        for effect in &op.effects {
            if found.causes(effect) {
                for exception in found.exceptions.clone() {
                    found.relate(&exception, effect, declared_state(op, &exception));
                }
                found.succeeds(effect, EffectState::Kept);
            }
        }
        (inferred, found)
    }

    /// `own` に、op に運ぶものだけを当てた結果。
    fn carried_outcome(&mut self, op: &Op, space: &str, cyclic: bool, own: &Outcome) -> Outcome {
        let none = Outcome::default();
        let mut found = own.clone();
        for effect in &op.carried.effects {
            let added = found.causes(effect);
            for exception in found.exceptions.clone() {
                let state = match added {
                    true => declared_state(op, &exception),
                    false => meet(
                        &found.relation(&exception, effect),
                        &declared_state(op, &exception),
                    ),
                };
                found.relate(&exception, effect, state);
            }
            let state = match added {
                true => EffectState::Kept,
                false => meet(&found.succeeded(effect), &EffectState::Kept),
            };
            found.succeeds(effect, state);
        }
        for effect in &op.carried.effects {
            for exception in self.effect_throws(effect) {
                found.thrown_by(exception, Some(effect));
            }
        }
        for carried in &op.carried.calls {
            let waits = cyclic
                && matches!(&carried.callee, Callee::Op(callee) if self.cyclic.contains(&callee.op));
            if waits {
                continue;
            }
            let callee = self.callee_outcome(&carried.callee, space, &none);
            for exception in &callee.exceptions {
                found.throws(exception);
                found.relate_exception(exception, &EffectState::Unknown);
            }
            for effect in &callee.effects {
                found.causes(effect);
                found.relate_effect(effect, &EffectState::Unknown);
                found.succeeds(effect, EffectState::Unknown);
            }
        }
        found
    }

    /// `own` に、適用 `application` の運ぶ宣言 `carrier` だけを当てた結果。`seen` は、op の名前空間、外から見るか、op が、
    /// 循環の op か。
    fn applied_outcome(
        &mut self,
        application: &Application,
        carrier: &Decorator,
        seen: (&str, bool, bool),
        own: &Outcome,
    ) -> Outcome {
        let (space, outside, cyclic) = seen;
        let mut found = own.clone();
        match &carrier.body {
            Some(body) => {
                if !cyclic {
                    found = self.body_outcome(&body.statements, space, own);
                }
                for clause in &carrier.throws {
                    for exception in clause
                        .exceptions
                        .iter()
                        .flat_map(|name| spelled(application, name))
                    {
                        if found.throws(&exception) {
                            let clauses = carrier.throws.iter().filter(|clause| {
                                let names = clause.exceptions.iter();
                                names
                                    .flat_map(|name| spelled(application, name))
                                    .any(|name| name == exception)
                            });
                            found.relate_exception(&exception, &clause_state(clauses));
                        }
                    }
                }
            }
            None => {
                for clause in &carrier.catches {
                    for exception in clause
                        .exceptions
                        .iter()
                        .flat_map(|name| spelled(application, name))
                    {
                        if !found.exceptions.contains(&exception) {
                            continue;
                        }
                        if clause.mode != CatchMode::Halts {
                            for effect in found.effects.clone() {
                                if found.relation(&exception, &effect) != EffectState::Kept {
                                    found.succeeds(&effect, EffectState::Unknown);
                                }
                            }
                        }
                        found.drops(&exception);
                        let halts = clause
                            .halts
                            .iter()
                            .flat_map(|name| spelled(application, name));
                        for effect in halts.flat_map(|name| self.known.effects(&name)) {
                            let effect = EffectRef::Named(NamedEffect { effect });
                            let added = found.causes(&effect);
                            if added {
                                found.relate_effect(&effect, &EffectState::Prevented);
                                found.succeeds(&effect, EffectState::Prevented);
                            }
                            for exception in self.effect_throws(&effect) {
                                found.thrown_by(exception, added.then_some(&effect));
                            }
                        }
                    }
                }
                found.declares(&carrier.throws, application);
            }
        }
        if outside {
            found.declares(&carrier.outer_throws, application);
        }
        found
    }

    /// 名前の指す op が、純粋か。
    fn named_pure(&mut self, op: &'a Op) -> bool {
        if let Some(found) = self.pure.get(&op.name) {
            return *found;
        }
        let cyclic = self.cyclic.contains(&op.name);
        let reads = self.named_reads(op);
        let outcome = self.named_outcome(op, false);
        let found = self.op_pure(op, &reads, &outcome, cyclic);
        self.pure.insert(op.name.clone(), found);
        found
    }

    /// `reads` と `outcome` は、その op の、読む state と、内から見た例外と効果。
    fn op_pure(&mut self, op: &Op, reads: &[String], outcome: &Outcome, cyclic: bool) -> bool {
        if !op.decorators.is_empty() || !reads.is_empty() || !outcome.effects.is_empty() {
            return false;
        }
        self.callees_pure(op, cyclic)
    }

    /// 本体と `calls` の指す op が、どれも、純粋か。循環の op は、真。
    fn callees_pure(&mut self, op: &Op, cyclic: bool) -> bool {
        if cyclic {
            return true;
        }
        let mut called: Vec<&str> = Vec::new();
        if let Some(body) = &op.body {
            statements(&body.statements, &mut |seen| {
                if let Seen::Call(Call {
                    callee: Callee::Op(callee),
                    ..
                }) = seen
                {
                    called.push(&callee.op);
                }
            });
        }
        for callee in &op.calls {
            if let Callee::Op(callee) = callee {
                called.push(&callee.op);
            }
        }
        called.into_iter().all(|name| match self.op(name) {
            Some(callee) => self.named_pure(callee),
            None => true,
        })
    }

    /// 本体か `calls` から算出した、読む state。
    fn inferred_reads(&mut self, op: &Op, cyclic: bool) -> Vec<String> {
        let mut found = Vec::new();
        if cyclic {
            return found;
        }
        match &op.body {
            Some(body) => self.statement_reads(&body.statements, &mut found),
            None => {
                for callee in &op.calls {
                    for state in self.callee_reads(callee) {
                        add(&mut found, &state);
                    }
                }
            }
        }
        found
    }

    /// `reads` の state を、`found` に足す。
    fn listed_reads(&self, reads: &[ReadRef], found: &mut Vec<String>) {
        for read in reads {
            let state = match read {
                ReadRef::Direct(read) => Some(read.state.as_str()),
                ReadRef::Named(read) => self.read_state(&read.read),
            };
            if let Some(state) = state {
                add(found, state);
            }
        }
    }

    /// 名前の指す op の、読む state。
    fn named_reads(&mut self, op: &'a Op) -> Vec<String> {
        if let Some(found) = self.reads.get(&op.name) {
            return found.clone();
        }
        let found = self.op_reads(op, self.cyclic.contains(&op.name));
        self.reads.insert(op.name.clone(), found.clone());
        found
    }

    /// `cyclic` は、op が、循環の op か。
    fn op_reads(&mut self, op: &Op, cyclic: bool) -> Vec<String> {
        let mut found = self.inferred_reads(op, cyclic);
        if !cyclic {
            for body in self.wrapping(op) {
                self.statement_reads(body, &mut found);
            }
        }
        self.listed_reads(&op.reads, &mut found);
        self.listed_reads(&op.carried.reads, &mut found);
        for carried in &op.carried.calls {
            // 循環の op どうしは、互いの読む state を待つので、決まらない。
            let waits = cyclic
                && matches!(&carried.callee, Callee::Op(callee) if self.cyclic.contains(&callee.op));
            if !waits {
                for state in self.callee_reads(&carried.callee) {
                    add(&mut found, &state);
                }
            }
        }
        found
    }
}

impl<'a> Signing<'a> {
    fn new(
        decls: &[(usize, &str, Decl)],
        firsts: &'a HashMap<String, Decl>,
        known: &'a Known,
    ) -> Signing<'a> {
        let mut signing = Signing {
            firsts,
            cyclic: HashSet::new(),
            reads: HashMap::new(),
            spaces: spaces(decls),
            known,
            outcomes: HashMap::new(),
            pure: HashMap::new(),
        };
        signing.cycles();
        signing
    }
}

/// op の宣言の番号ごとの、op の名前空間でない名前空間から見た、その宣言の例外。
pub(crate) fn thrown_outside(decls: &[(usize, &str, Decl)]) -> HashMap<usize, Vec<String>> {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing::new(decls, &firsts, &known);
    let mut first = HashSet::new();
    let mut found = HashMap::new();
    for (order, space, decl) in decls {
        let leading = first.insert(name_of(decl).clone());
        let Decl::Op(op) = decl else { continue };
        let outcome = match (leading, signing.op(&op.name)) {
            (true, Some(pointed)) => signing.named_outcome(pointed, true),
            _ => signing.op_outcome(op, space, true, false),
        };
        found.insert(*order, outcome.exceptions);
    }
    found
}

/// 名前空間 `viewer` から見た、名前の指す op の `Signature`（ANALYZER_REQ106）。
pub(crate) fn seen_from(decls: &[(usize, &str, Decl)], viewer: &str) -> HashMap<String, Signature> {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing::new(decls, &firsts, &known);
    let mut found = HashMap::new();
    for (name, decl) in &firsts {
        let (Decl::Op(_), Some(op)) = (decl, signing.op(name)) else {
            continue;
        };
        let outside = signing
            .spaces
            .get(name)
            .is_some_and(|space| space != viewer);
        let reads = signing.named_reads(op);
        let outcome = signing.named_outcome(op, outside);
        let pure = signing.named_pure(op);
        found.insert(name.clone(), signature(reads, outcome, pure));
    }
    found
}

/// 読む state、例外と効果、純粋かを、`Signature` にする。
fn signature(reads: Vec<String>, outcome: Outcome, pure: bool) -> Signature {
    let relations = outcome.exceptions.iter().flat_map(|exception| {
        outcome.effects.iter().map(|effect| SignatureRelation {
            exception: exception.clone(),
            effect: effect.clone(),
            state: outcome.relation(exception, effect),
        })
    });
    let relations = relations.collect();
    let success = outcome.effects.iter().map(|effect| SuccessEffect {
        effect: effect.clone(),
        state: outcome.succeeded(effect),
    });
    Signature {
        relations,
        success_effects: success.collect(),
        exceptions: outcome.exceptions,
        effects: outcome.effects,
        reads,
        pure,
    }
}

/// op の宣言に、`inferred` と `own` と `signature` を入れる。
pub(crate) fn sign(decls: &mut [(usize, &str, Decl)]) {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing::new(decls, &firsts, &known);
    let mut first = HashSet::new();
    for (_, space, decl) in decls.iter_mut() {
        let leading = first.insert(name_of(decl).clone());
        let Decl::Op(op) = decl else { continue };
        // 同じ名前の、後ろの宣言は、名前の指す先でない: 呼び出しの辺で戻れないので、循環の op でない。
        let pointed = signing.op(&op.name).filter(|_| leading);
        let cyclic = pointed.is_some() && signing.cyclic.contains(&op.name);
        let (reads, outcome, pure) = match pointed {
            Some(pointed) => (
                signing.named_reads(pointed),
                signing.named_outcome(pointed, false),
                signing.named_pure(pointed),
            ),
            None => {
                let reads = signing.op_reads(op, false);
                let outcome = signing.op_outcome(op, space, false, false);
                let pure = signing.op_pure(op, &reads, &outcome, false);
                (reads, outcome, pure)
            }
        };
        let inferred_reads = signing.inferred_reads(op, cyclic);
        let (inferred, own) = signing.own_outcome(op, space, cyclic);
        let mut own_reads = inferred_reads.clone();
        signing.listed_reads(&op.reads, &mut own_reads);
        let own_pure =
            own_reads.is_empty() && own.effects.is_empty() && signing.callees_pure(op, cyclic);
        op.inferred = Inferred {
            effects: inferred,
            reads: inferred_reads,
        };
        op.own = signature(own_reads, own, own_pure);
        op.signature = signature(reads, outcome, pure);
    }
}
