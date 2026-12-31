//! 文を順にたどり、起きうる例外と、効果の状態の流れを集める。

use super::*;

/// 文を囲む、`catch` のブロック。
pub(super) struct Catching<'s> {
    pub(super) name: &'s str,
    /// その try の受ける例外。
    pub(super) caught: Vec<String>,
    /// ブロックの中で、同じ名前の受けた例外を対象にする `match` の、囲むアーム（内側が、後ろ）: classify と、受けるケース。
    pub(super) arms: Vec<(&'s str, &'s [String])>,
}

/// 文の例外と効果を、書いた順に集める。
pub(super) struct Flow<'s, 'a, 'g> {
    pub(super) signing: &'g mut Signing<'a>,
    /// 例外と効果を決める op の、名前空間。
    pub(super) space: &'s str,
    /// 本体を辿っている層の、デコレータ。
    pub(super) inside: &'s [String],
    /// 包んだ関数の、例外と効果。
    pub(super) proceed: &'s Outcome,
    pub(super) effects: Outcome,
    /// 例外の行き先。先頭は、文の例外。後ろは、囲む try の受ける例外（内側が、後ろ）。
    pub(super) sinks: Vec<Vec<String>>,
    pub(super) catching: Vec<Catching<'s>>,
}

impl<'s> Flow<'s, '_, '_> {
    pub(super) fn thrown(&mut self, exception: &str) {
        if let Some(sink) = self.sinks.last_mut() {
            add(sink, exception);
        }
    }

    pub(super) fn call(&mut self, called: &Call) {
        let found = self
            .signing
            .call_outcome(called, (self.space, self.inside), self.proceed);
        found
            .exceptions
            .iter()
            .for_each(|exception| self.thrown(exception));
        for effect in &found.effects {
            self.effects.causes(effect);
        }
    }

    pub(super) fn throw(&mut self, body: &ThrowBody) {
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

    pub(super) fn matched(&mut self, found: &'s Match) {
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

    pub(super) fn expr(&mut self, written: &'s Expr) {
        match written {
            Expr::Call(written) => self.call(&written.call),
            Expr::Match(written) => self.matched(&written.match_),
            Expr::Atom(_) => {}
        }
    }

    pub(super) fn statements(&mut self, written: &'s [Statement]) {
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
pub(super) struct Paths<'s, 'a, 'g> {
    pub(super) signing: &'g mut Signing<'a>,
    pub(super) space: &'s str,
    pub(super) inside: &'s [String],
    pub(super) proceed: &'s Outcome,
    /// 例外の出どころ: 例外と、そのときの状態。先頭は、文の出どころ。後ろは、囲む try の受ける例外の出どころ。
    pub(super) sinks: Vec<Vec<(String, States)>>,
    /// 囲む `catch` の名前と、辿っている受けた例外（内側が、後ろ）。
    pub(super) bound: Vec<(&'s str, String)>,
}

impl<'s> Paths<'s, '_, '_> {
    pub(super) fn thrown(&mut self, exception: &str, states: States) {
        if exception.starts_with(MISSING_PREFIX) {
            return;
        }
        if let Some(sink) = self.sinks.last_mut() {
            sink.push((exception.to_string(), states));
        }
    }

    pub(super) fn call(&mut self, called: &Call, mut now: States) -> Option<States> {
        let callee = self
            .signing
            .call_outcome(called, (self.space, self.inside), self.proceed);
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

    pub(super) fn throw(&mut self, body: &ThrowBody, now: States) -> Option<States> {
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

    pub(super) fn matched(&mut self, found: &'s Match, now: States) -> Option<States> {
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

    pub(super) fn expr(&mut self, written: &'s Expr, now: States) -> Option<States> {
        match written {
            Expr::Call(written) => self.call(&written.call, now),
            Expr::Match(written) => self.matched(&written.match_, now),
            Expr::Atom(_) => Some(now),
        }
    }

    pub(super) fn statements(
        &mut self,
        written: &'s [Statement],
        mut now: States,
    ) -> Option<States> {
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
