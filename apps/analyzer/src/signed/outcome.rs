//! 一つの出どころの結果（起きうる例外と効果、その関係）と、その合わせ方。

use super::*;

/// 同じ名前は、最初の一つだけ。代わりの名前は、入れない。
pub(super) fn add(found: &mut Vec<String>, name: &str) {
    if !name.starts_with(MISSING_PREFIX) && !found.iter().any(|before| before == name) {
        found.push(name.to_string());
    }
}

/// 効果を見分ける綴り。
pub(super) fn key(effect: &EffectRef) -> String {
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
pub(super) fn then(before: &EffectState, after: &EffectState) -> EffectState {
    match (before, after) {
        (EffectState::Kept, _) | (_, EffectState::Kept) => EffectState::Kept,
        (EffectState::Prevented, EffectState::Prevented) => EffectState::Prevented,
        _ => EffectState::Unknown,
    }
}

/// 二つの道が合流したときの、状態。
pub(super) fn meet(one: &EffectState, other: &EffectState) -> EffectState {
    match one == other {
        true => one.clone(),
        false => EffectState::Unknown,
    }
}

/// 効果の綴りから、今の状態。ないものは、起きていない。
pub(super) type States = HashMap<String, EffectState>;

pub(super) fn state_of(states: &States, effect: &str) -> EffectState {
    states
        .get(effect)
        .cloned()
        .unwrap_or(EffectState::Prevented)
}

pub(super) fn meet_states(one: &States, other: &States) -> States {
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
pub(super) struct Outcome {
    pub(super) exceptions: Vec<String>,
    pub(super) effects: Vec<EffectRef>,
    /// 例外と、効果の綴りの組から、例外が起きたときの、効果の状態。ないものは、決まらない。
    pub(super) relations: HashMap<(String, String), EffectState>,
    /// 効果の綴りから、成功したときの、効果の状態。ないものは、起きた。
    pub(super) success: HashMap<String, EffectState>,
}

impl Outcome {
    /// 例外を足す。足したら、真。
    pub(super) fn throws(&mut self, exception: &str) -> bool {
        let before = self.exceptions.len();
        add(&mut self.exceptions, exception);
        self.exceptions.len() > before
    }

    /// 効果を足す。足したら、真。
    pub(super) fn causes(&mut self, effect: &EffectRef) -> bool {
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

    pub(super) fn joins(&mut self, other: &Outcome) {
        for exception in &other.exceptions {
            self.throws(exception);
        }
        for effect in &other.effects {
            self.causes(effect);
        }
    }

    pub(super) fn relation(&self, exception: &str, effect: &EffectRef) -> EffectState {
        let found = self.relations.get(&(exception.to_string(), key(effect)));
        found.cloned().unwrap_or(EffectState::Unknown)
    }

    pub(super) fn relate(&mut self, exception: &str, effect: &EffectRef, state: EffectState) {
        self.relations
            .insert((exception.to_string(), key(effect)), state);
    }

    pub(super) fn succeeded(&self, effect: &EffectRef) -> EffectState {
        self.success
            .get(&key(effect))
            .cloned()
            .unwrap_or(EffectState::Kept)
    }

    pub(super) fn succeeds(&mut self, effect: &EffectRef, state: EffectState) {
        self.success.insert(key(effect), state);
    }

    /// 例外を除く。
    pub(super) fn drops(&mut self, exception: &str) {
        self.exceptions.retain(|thrown| thrown != exception);
        self.relations.retain(|(thrown, _), _| thrown != exception);
    }

    /// 例外と、どの効果との組も、同じ状態にする。
    pub(super) fn relate_exception(&mut self, exception: &str, state: &EffectState) {
        for effect in self.effects.clone() {
            self.relate(exception, &effect, state.clone());
        }
    }

    /// 効果と、どの例外との組も、同じ状態にする。
    pub(super) fn relate_effect(&mut self, effect: &EffectRef, state: &EffectState) {
        for exception in self.exceptions.clone() {
            self.relate(&exception, effect, state.clone());
        }
    }

    /// 効果 `own` の投げる例外を足す。`own` を持たなければ、どの効果も、ほかの効果。
    pub(super) fn thrown_by(&mut self, exception: &str, own: Option<&EffectRef>) {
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
    pub(super) fn declares(&mut self, clauses: &[ThrowsClause], application: &Application) {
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
pub(super) fn declared_state(op: &Op, exception: &str) -> EffectState {
    let clauses = op.throws.iter();
    clause_state(clauses.filter(|clause| clause.exceptions.iter().any(|name| name == exception)))
}

/// 元の例外と効果 `own` に、出どころごとの結果 `results` を合わせたもの。
pub(super) fn merged(own: &Outcome, results: &[Outcome]) -> Outcome {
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
pub(super) fn clause_state<'c>(clauses: impl IntoIterator<Item = &'c ThrowsClause>) -> EffectState {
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
