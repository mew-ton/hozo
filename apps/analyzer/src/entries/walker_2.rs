use super::*;

impl<'a> Walker<'a> {
    /// op のデコレータの `at` 番目から、中を辿る。
    pub(super) fn layer(&mut self, base: usize, at: usize, cond: &Cond) {
        let frame = self.frames[base].clone();
        let (op, unit) = (frame.op, &frame.unit);
        if let Some(&decorator) = frame.layers.get(at) {
            if let Some(body) = &decorator.body {
                let mut inner = frame.clone();
                inner.wrapped = Some(Wrapped {
                    decorator,
                    base,
                    next: at + 1,
                });
                self.frames.push(inner);
                let walking = frame.calling.is_some() && self.walking.insert(&decorator.name);
                self.statements(self.frames.len() - 1, &body.statements, cond);
                if walking {
                    self.walking.remove(decorator.name.as_str());
                }
                return;
            }
            if frame.calling.is_some() {
                self.unswapped(base, decorator, cond);
                self.layer(base, at + 1, cond);
                return;
            }
            let clauses = decorator.throws.iter();
            for exception in clauses.flat_map(|clause| &clause.exceptions) {
                if exception.starts_with("$param:") {
                    continue;
                }
                frame.thrown.borrow_mut().insert(exception);
                let label = format!("{}@{}", op.name, decorator.name);
                let mut found = source(exception, EntrySourceKind::Decorator, label, &op.name);
                found.decorator = decorator.name.clone();
                let mut said = step(
                    unit,
                    EntryStepVerb::Throws,
                    EntryTargetKind::Decorator,
                    &op.name,
                );
                said.decorator = decorator.name.clone();
                said.exception = exception.clone();
                self.add(Some(base), found, cond, vec![said]);
            }
            self.layer(base, at + 1, cond);
            return;
        }
        if let Some(call) = frame.calling {
            self.callee(base, call, cond);
            return;
        }
        match &op.body {
            Some(body) if self.targets(unit, op) => {
                if self.walking.insert(&op.name) {
                    self.statements(base, &body.statements, cond);
                    self.walking.remove(op.name.as_str());
                }
            }
            None if never(op) => {
                for exception in op.throws.iter().flat_map(|clause| &clause.exceptions) {
                    let found =
                        source(exception, EntrySourceKind::Never, op.name.clone(), &op.name);
                    self.add(Some(base), found, cond, Vec::new());
                }
            }
            body => {
                let mut exceptions: Vec<&String> = Vec::new();
                let written = op.throws.iter().flat_map(|clause| &clause.exceptions);
                let all = match body {
                    Some(_) => op.signature.exceptions.iter().collect::<Vec<_>>(),
                    None => written.collect(),
                };
                for exception in all {
                    if !exceptions.contains(&exception) {
                        exceptions.push(exception);
                    }
                }
                for exception in exceptions {
                    if frame.thrown.borrow().contains(exception.as_str()) {
                        continue;
                    }
                    let found = source(exception, EntrySourceKind::Leaf, op.name.clone(), &op.name);
                    let said = throws(unit, EntryTargetKind::Leaf, &op.name, exception);
                    self.add(Some(base), found, cond, said);
                }
            }
        }
    }

    pub(super) fn statements(&mut self, frame: usize, list: &'a [Statement], cond: &Cond) {
        for statement in list {
            match statement {
                Statement::For(repeated) => {
                    let inside = cond.with(Err("繰り返し（for）の中にある".to_string()));
                    self.statements(frame, &repeated.body, &inside);
                }
                Statement::Disjoint(disjoint) => {
                    for arm in &disjoint.arms {
                        self.statements(frame, &arm.statements, cond);
                    }
                }
                Statement::Try(tried) => {
                    let saved = self.capture.replace(Vec::new());
                    self.statements(frame, &tried.body, cond);
                    let held = std::mem::replace(&mut self.capture, saved).unwrap_or_default();
                    let catch = &tried.catch;
                    let classified = catch.body.iter().any(|inner| match walked(inner) {
                        Some(Walked::Match(matched)) => {
                            matches!(&matched.subject, MatchSubject::Caught(caught) if caught.name == catch.name)
                        }
                        _ => false,
                    });
                    self.catches.push(Catching {
                        frame,
                        name: catch.name.clone(),
                        sources: held.clone(),
                    });
                    self.statements(frame, &catch.body, &catch_cond(&held, None));
                    if !classified && !catch.never {
                        for found in &held {
                            self.add_caught(found);
                        }
                    }
                    self.catches.pop();
                }
                Statement::Throw(thrown) => match &thrown.throw.caught {
                    Some(name) => self.rethrow(frame, name, None, ""),
                    None => {
                        let found = self.arm(frame, &thrown.throw, &[], true);
                        self.add(Some(frame), found, cond, Vec::new());
                    }
                },
                other => match walked(other) {
                    Some(Walked::Call(call)) => self.call(frame, call, cond),
                    Some(Walked::Match(matched)) => self.matched(frame, matched, cond),
                    None => {}
                },
            }
        }
    }

    pub(super) fn call(&mut self, frame: usize, call: &'a Call, cond: &Cond) {
        let at = self.frames[frame].clone();
        let layers = call.decorators.iter().filter_map(|applied| {
            let decorator = self.decorator(&applied.decorator)?;
            (decorator.fn_ && !self.walking.contains(decorator.name.as_str())).then_some(decorator)
        });
        let layers: Vec<&'a Decorator> = layers.collect();
        if layers.is_empty() {
            self.callee(frame, call, cond);
            return;
        }
        self.frames.push(Frame {
            layers: Rc::new(layers),
            thrown: Rc::default(),
            calling: Some(call),
            ..at
        });
        self.layer(self.frames.len() - 1, 0, cond);
    }

    /// 本体のない、呼び出しの層 `decorator` の `throws` の例外。
    pub(super) fn unswapped(&mut self, base: usize, decorator: &'a Decorator, cond: &Cond) {
        let op = self.frames[base].op;
        let why = cond.with(Err(
            "呼び出しに付けたデコレータは、差し替えられない".to_string()
        ));
        let clauses = decorator.throws.iter();
        for exception in clauses.flat_map(|clause| &clause.exceptions) {
            if exception.starts_with("$param:") {
                continue;
            }
            let label = format!("{}@{}", op.name, decorator.name);
            let mut found = source(exception, EntrySourceKind::Decorator, label, &op.name);
            found.decorator = decorator.name.clone();
            self.add(Some(base), found, &why, Vec::new());
        }
    }

    /// 呼び出しの相手を辿る。
    pub(super) fn callee(&mut self, frame: usize, call: &'a Call, cond: &Cond) {
        let at = self.frames[frame].clone();
        match &call.callee {
            Callee::Proceed(_) => {
                if let Some(wrapped) = at.wrapped {
                    self.layer(wrapped.base, wrapped.next, cond);
                }
            }
            Callee::Op(callee) => self.op(Some(frame), at.unit, &callee.op, Some(call), cond),
            Callee::Effect(callee) => {
                let EffectRef::Named(named) = &callee.effect else {
                    return;
                };
                let Some((_, Decl::Effect(effect))) = self.decls.get(named.effect.as_str()) else {
                    return;
                };
                for exception in &effect.throws {
                    let found = source(
                        exception,
                        EntrySourceKind::Effect,
                        effect.name.clone(),
                        &effect.name,
                    );
                    let said = throws(&at.unit, EntryTargetKind::Effect, &effect.name, exception);
                    self.add(Some(frame), found, cond, said);
                }
            }
            Callee::Read(_) => {}
        }
    }

    pub(super) fn matched(&mut self, frame: usize, matched: &'a Match, cond: &Cond) {
        if let MatchSubject::Caught(caught) = &matched.subject {
            let classify = self.classify(&matched.classify);
            let held = self.held(frame, &caught.name);
            for arm in &matched.arms {
                let keep = |exception: &str| {
                    let case = classify.and_then(|classify| case_of(classify, exception));
                    case.is_some_and(|case| arm.cases.iter().any(|name| name == case))
                };
                match &arm.body {
                    ArmBody::Throw(body) => match body.caught.as_deref() {
                        Some(name) if name == caught.name => {
                            self.rethrow(frame, name, Some(&keep), "")
                        }
                        Some(name) => self.rethrow(frame, name, None, ""),
                        None => {
                            let found = self.arm(frame, body, &arm.cases, true);
                            self.add(
                                Some(frame),
                                found,
                                &catch_cond(&held, Some(&keep)),
                                Vec::new(),
                            );
                        }
                    },
                    body => {
                        if let ArmBody::Call(call) = body {
                            self.call(frame, &call.call, &catch_cond(&held, Some(&keep)));
                        }
                        for found in held.iter().filter(|found| keep(&found.source.exception)) {
                            self.add_caught(found);
                        }
                    }
                }
            }
            return;
        }
        let throwing = |arm: &&MatchArm| matches!(arm.body, ArmBody::Throw(_));
        let quiet = matched.arms.len() - matched.arms.iter().filter(throwing).count();
        for arm in &matched.arms {
            match &arm.body {
                ArmBody::Throw(body) => match &body.caught {
                    Some(name) => {
                        self.rethrow(
                            frame,
                            name,
                            None,
                            "例外を受けた後の道の、match のアームにある",
                        );
                    }
                    None => {
                        let inside = cond.with(self.entered(frame, matched, arm));
                        let found = self.arm(frame, body, &arm.cases, false);
                        self.add(Some(frame), found, &inside, Vec::new());
                    }
                },
                ArmBody::Call(call) => {
                    let inside = match quiet {
                        0 | 1 => cond.clone(),
                        _ => cond.with(self.entered(frame, matched, arm)),
                    };
                    self.call(frame, &call.call, &inside);
                }
                _ => {}
            }
        }
    }

    /// `match` のアームに入る条件。
    pub(super) fn entered(&mut self, frame: usize, matched: &'a Match, arm: &MatchArm) -> Way {
        if arm.cases.is_empty() {
            return Err("アームが、ケースを受けない".to_string());
        }
        let classify = self.classify(&matched.classify);
        let standard = standard_cases(&matched.classify);
        let absent = classify.and_then(|classify| classify.absent.as_deref());
        let none = match (standard, classify) {
            (Some(cases), _) => Some(cases[0]),
            (None, Some(_)) => absent,
            (None, None) => return Err(format!("分類 {} が、見つからない", matched.classify)),
        };
        if let ([case], MatchSubject::Value(subject)) = (arm.cases.as_slice(), &matched.subject) {
            if Some(case.as_str()) == none {
                return self.none(frame, &subject.atom, 0);
            }
        }
        let predicate =
            classify.is_some_and(|classify| matches!(classify.decided_by, DecidedBy::Predicate));
        if standard.is_some() || !predicate {
            let cases = arm.cases.join("、");
            return Err(format!("値で決まり、入るのに、値が要るアーム（{cases}）"));
        }
        let Some(want) = arm.cases.iter().find(|case| Some(case.as_str()) != absent) else {
            return Err("値がないことで決まるアーム".to_string());
        };
        let unit = &self.frames[frame].unit;
        let mut said = step(
            unit,
            EntryStepVerb::Is,
            EntryTargetKind::Classify,
            &matched.classify,
        );
        said.case = want.clone();
        Ok(vec![said])
    }
}
