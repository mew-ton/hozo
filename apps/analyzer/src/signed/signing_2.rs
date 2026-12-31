use super::*;

impl<'a> Signing<'a> {
    /// `own` に、op に運ぶものだけを当てた結果。
    pub(super) fn carried_outcome(
        &mut self,
        op: &Op,
        space: &str,
        cyclic: bool,
        own: &Outcome,
    ) -> Outcome {
        let callees = op.carried.calls.iter().map(|carried| &carried.callee);
        let callees = callees.filter(|callee| {
            !(cyclic && matches!(callee, Callee::Op(callee) if self.cyclic.contains(&callee.op)))
        });
        let callees: Vec<&Callee> = callees.collect();
        let mut found = own.clone();
        let said = |exception: &str| declared_state(op, exception);
        self.carries(&mut found, (&op.carried.effects, &callees), space, &said);
        found
    }

    /// `found` に、運ぶ効果 `effects` と、運ぶ呼び出しの相手 `callees` を当てる。`said` は、例外の、`Op.throws` の節の状態。
    pub(super) fn carries(
        &mut self,
        found: &mut Outcome,
        (effects, callees): (&[EffectRef], &[&Callee]),
        space: &str,
        said: &dyn Fn(&str) -> EffectState,
    ) {
        let none = Outcome::default();
        for effect in effects {
            let added = found.causes(effect);
            for exception in found.exceptions.clone() {
                let state = match added {
                    true => said(&exception),
                    false => meet(&found.relation(&exception, effect), &said(&exception)),
                };
                found.relate(&exception, effect, state);
            }
            let state = match added {
                true => EffectState::Kept,
                false => meet(&found.succeeded(effect), &EffectState::Kept),
            };
            found.succeeds(effect, state);
        }
        for effect in effects {
            for exception in self.effect_throws(effect) {
                found.thrown_by(exception, Some(effect));
            }
        }
        for callee in callees {
            let callee = self.callee_outcome(callee, space, &none);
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
    }

    /// `own` に、適用 `application` の運ぶ宣言 `carrier` だけを当てた結果。`seen` は、op の名前空間、外から見るか、本体を
    /// 辿らないか。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn applied_outcome(
        &mut self,
        application: &Application,
        carrier: &Decorator,
        seen: (&str, bool, bool),
        (own, inside): (&Outcome, &[String]),
    ) -> Outcome {
        let (space, outside, unwalked) = seen;
        let mut found = own.clone();
        match &carrier.body {
            Some(body) => {
                if !unwalked {
                    found = self.body_outcome(&body.statements, (space, inside), own);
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
    pub(super) fn named_pure(&mut self, op: &'a Op) -> bool {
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
    pub(super) fn op_pure(
        &mut self,
        op: &Op,
        reads: &[String],
        outcome: &Outcome,
        cyclic: bool,
    ) -> bool {
        if !op.decorators.is_empty() || !reads.is_empty() || !outcome.effects.is_empty() {
            return false;
        }
        if self.layered(op) {
            return false;
        }
        self.callees_pure(op, cyclic)
    }

    /// 本体と `calls` の指す op が、どれも、純粋か。循環の op は、真。
    pub(super) fn callees_pure(&mut self, op: &Op, cyclic: bool) -> bool {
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
    pub(super) fn inferred_reads(&mut self, op: &Op, cyclic: bool) -> Vec<String> {
        let mut found = Vec::new();
        if cyclic {
            return found;
        }
        match &op.body {
            Some(body) => self.statement_reads(&body.statements, &mut found, &[]),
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
    pub(super) fn listed_reads(&self, reads: &[ReadRef], found: &mut Vec<String>) {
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
    pub(super) fn named_reads(&mut self, op: &'a Op) -> Vec<String> {
        if let Some(found) = self.reads.get(&op.name) {
            return found.clone();
        }
        let found = self.op_reads(op, self.cyclic.contains(&op.name));
        self.reads.insert(op.name.clone(), found.clone());
        found
    }

    /// `cyclic` は、op が、循環の op か。
    pub(super) fn op_reads(&mut self, op: &Op, cyclic: bool) -> Vec<String> {
        let mut found = self.inferred_reads(op, cyclic);
        if !cyclic {
            for body in self.wrapping(op) {
                self.statement_reads(body, &mut found, &[]);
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
    pub(super) fn new(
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

/// 読む state、例外と効果、純粋かを、`Signature` にする。
pub(super) fn signature(reads: Vec<String>, outcome: Outcome, pure: bool) -> Signature {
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
