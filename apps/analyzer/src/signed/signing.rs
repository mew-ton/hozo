use super::*;

impl<'a> Signing<'a> {
    pub(super) fn op(&self, name: &str) -> Option<&'a Op> {
        match self.firsts.get(name) {
            Some(Decl::Op(op)) => Some(op),
            _ => None,
        }
    }

    /// op に付けた、本体を持つデコレータの、本体の文。
    pub(super) fn wrapping(&self, op: &Op) -> Vec<&'a [Statement]> {
        let carriers = op
            .decorators
            .iter()
            .filter_map(|application| self.known.carrier(application, &DecoratorTarget::Op));
        let bodies = carriers.filter_map(|carrier| carrier.body.as_ref());
        bodies.map(|body| body.statements.as_slice()).collect()
    }

    /// 本体と、本体を持つデコレータの本体の、文。
    pub(super) fn bodies<'b>(&self, op: &'b Op) -> Vec<&'b [Statement]>
    where
        'a: 'b,
    {
        let own = op.body.iter().map(|body| body.statements.as_slice());
        own.chain(self.wrapping(op)).collect()
    }

    /// op から、呼び出しの辺で行ける op。
    pub(super) fn edges(&self, op: &Op) -> Vec<String> {
        let mut found = Vec::new();
        let mut reach = |name: &str| {
            if self.op(name).is_some() {
                add(&mut found, name);
            }
        };
        let mut bodies = self.bodies(op);
        let mut opened: Vec<&str> = Vec::new();
        let mut at = 0;
        while let Some(body) = bodies.get(at).copied() {
            statements(body, &mut |written| {
                let Seen::Call(call) = written else { return };
                if let Callee::Op(callee) = &call.callee {
                    reach(&callee.op);
                }
                for (_, carrier) in self.layers(call) {
                    let Some(inner) = &carrier.body else { continue };
                    if !opened.contains(&carrier.name.as_str()) {
                        opened.push(&carrier.name);
                        bodies.push(&inner.statements);
                    }
                }
            });
            at += 1;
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
    pub(super) fn cycles(&mut self) {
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

    pub(super) fn read_state(&self, read: &str) -> Option<&'a str> {
        match self.firsts.get(read) {
            Some(Decl::Read(read)) => read.state.as_deref(),
            _ => None,
        }
    }

    /// 相手の読む state。
    pub(super) fn callee_reads(&mut self, callee: &Callee) -> Vec<String> {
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

    /// 文の読む state。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn statement_reads(
        &mut self,
        written: &[Statement],
        found: &mut Vec<String>,
        inside: &[String],
    ) {
        let mut seen = Vec::new();
        statements(written, &mut |written| seen.push(written));
        for written in seen {
            match written {
                Seen::State(state) => add(found, state),
                Seen::Call(call) => {
                    for bound in &call.bound {
                        add(found, &bound.state);
                    }
                    for state in self.call_reads(call, inside) {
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
    pub(super) fn case_of(&self, classify: &str, exception: &str) -> Option<String> {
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
    pub(super) fn effect_throws(&self, effect: &EffectRef) -> &'a [String] {
        match effect {
            EffectRef::Named(effect) => match self.firsts.get(&effect.effect) {
                Some(Decl::Effect(effect)) => &effect.throws,
                _ => &[],
            },
            EffectRef::Direct(_) => &[],
        }
    }

    /// 名前空間 `space` に書いた相手の、例外と効果。
    pub(super) fn callee_outcome(
        &mut self,
        callee: &Callee,
        space: &str,
        proceed: &Outcome,
    ) -> Outcome {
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

    /// 文の例外と効果。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn body_outcome(
        &mut self,
        written: &[Statement],
        (space, inside): (&str, &[String]),
        proceed: &Outcome,
    ) -> Outcome {
        let mut flow = Flow {
            signing: self,
            space,
            inside,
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
            inside,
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
    pub(super) fn named_outcome(&mut self, op: &'a Op, outside: bool) -> Outcome {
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
    pub(super) fn op_outcome(
        &mut self,
        op: &Op,
        space: &str,
        outside: bool,
        cyclic: bool,
    ) -> Outcome {
        let own = self.own_outcome(op, space, cyclic).1;
        let mut results = vec![self.carried_outcome(op, space, cyclic, &own)];
        for application in op.decorators.iter().rev() {
            if let Some(carrier) = self.known.carrier(application, &DecoratorTarget::Op) {
                let seen = (space, outside, cyclic);
                results.push(self.applied_outcome(application, carrier, seen, (&own, &[])));
            }
        }
        merged(&own, &results)
    }

    /// デコレータを当てる前の、op の例外と効果と、その状態。一つめは、本体か `calls` から算出した効果。
    pub(super) fn own_outcome(
        &mut self,
        op: &Op,
        space: &str,
        cyclic: bool,
    ) -> (Vec<EffectRef>, Outcome) {
        let none = Outcome::default();
        let mut found = Outcome::default();
        if !cyclic {
            match &op.body {
                Some(body) => found = self.body_outcome(&body.statements, (space, &[]), &none),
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
}
