use super::*;

impl<'a> Walker<'a> {
    pub(super) fn op_named(&self, name: &str) -> Option<(&'a str, &'a Op)> {
        match self.decls.get(name) {
            Some((space, Decl::Op(op))) => Some((space, op)),
            _ => None,
        }
    }

    pub(super) fn decorator(&self, name: &str) -> Option<&'a Decorator> {
        match self.decls.get(name) {
            Some((_, Decl::Decorator(decorator))) => Some(decorator),
            _ => None,
        }
    }

    pub(super) fn classify(&self, name: &str) -> Option<&'a Classify> {
        match self.decls.get(name) {
            Some((_, Decl::Classify(classify))) => Some(classify),
            _ => None,
        }
    }

    pub(super) fn is_entry(&self, op: &Op) -> bool {
        let mut applied = op.decorators.iter();
        applied.any(|at| {
            self.decorator(&at.decorator)
                .is_some_and(|found| found.entry)
        })
    }

    pub(super) fn targets(&self, unit: &Unit, op: &Op) -> bool {
        unit.all || self.output.files.contains(&op.span.file)
    }

    /// 名前空間 `space` の、通す出力と、`base` の等しい設定の数（`index` で決まれば、1）。
    pub(super) fn through(&self, unit: &Unit, space: &str) -> (Option<&'a NamespaceConfig>, usize) {
        let configs = self.namespaces.0.get(space);
        let list = configs.map(Vec::as_slice).unwrap_or_default();
        if let Some(same) = list.iter().find(|config| config.index == unit.config.index) {
            return (Some(same), 1);
        }
        let based: Vec<_> = list
            .iter()
            .filter(|config| config.base == unit.config.base)
            .collect();
        match based.as_slice() {
            [one] => (Some(one), 1),
            _ => (None, based.len()),
        }
    }

    pub(super) fn enter(
        &self,
        unit: &Unit,
        space: &'a str,
        config: &'a NamespaceConfig,
    ) -> Unit<'a> {
        let mut via = unit.via.clone();
        via.push(space.to_string());
        Unit {
            namespace: space,
            config,
            all: config.index != self.output.config.index,
            via,
        }
    }

    pub(super) fn add(
        &mut self,
        frame: Option<usize>,
        mut source: EntrySource,
        cond: &Cond,
        own: Vec<EntryStep>,
    ) {
        if let Some(capture) = &mut self.capture {
            capture.push(Held {
                frame,
                source,
                cond: cond.clone(),
                own,
            });
            return;
        }
        let mut at = frame;
        while let Some(id) = at {
            if !self.frames[id]
                .op
                .signature
                .exceptions
                .contains(&source.exception)
            {
                return;
            }
            at = self.frames[id].parent;
        }
        let cond = cond.with(Ok(own));
        source.steps = cond.steps;
        source.why = cond.why;
        match self.index.get(&key(&source)) {
            Some(&had) => {
                if !self.found[had].why.is_empty() && source.why.is_empty() {
                    self.found[had] = source;
                }
            }
            None => {
                self.index.insert(key(&source), self.found.len());
                self.found.push(source);
            }
        }
    }

    pub(super) fn add_caught(&mut self, held: &Held) {
        let mut source = held.source.clone();
        let cond = held.cond.with(Ok(held.own.clone()));
        source.steps = cond.steps;
        source.why = cond.why;
        if !self.caught.iter().any(|had| key(had) == key(&source)) {
            self.caught.push(source);
        }
    }

    pub(super) fn held(&self, frame: usize, name: &str) -> Vec<Held> {
        let mut catches = self.catches.iter().rev();
        let found = catches.find(|catching| catching.frame == frame && catching.name == name);
        found
            .map(|catching| catching.sources.clone())
            .unwrap_or_default()
    }

    /// `throw e`: `try` の中の発生源を、足す。
    pub(super) fn rethrow(&mut self, frame: usize, name: &str, keep: Keep, why: &str) {
        for held in self.held(frame, name) {
            if keep.is_some_and(|keep| !keep(&held.source.exception)) {
                continue;
            }
            let cond = match why {
                "" => held.cond,
                why => held.cond.with(Err(why.to_string())),
            };
            self.add(held.frame, held.source, &cond, held.own);
        }
    }

    pub(super) fn arm(
        &self,
        frame: usize,
        body: &ThrowBody,
        cases: &[String],
        catch: bool,
    ) -> EntrySource {
        let at = &self.frames[frame];
        let mut label = at.op.name.clone();
        let mut decorator = String::new();
        if let Some(wrapped) = &at.wrapped {
            decorator = wrapped.decorator.name.clone();
            label = format!("{label}@{decorator}");
        }
        if catch {
            label.push_str(".catch");
        }
        if !catch || !cases.is_empty() {
            label = format!("{label}.{}", cases.join("+"));
        }
        let mut found = source(&body.exception, EntrySourceKind::Arm, label, &at.op.name);
        found.decorator = decorator;
        found.cases = cases.to_vec();
        found.catch = catch;
        found
    }

    pub(super) fn op(
        &mut self,
        caller: Option<usize>,
        unit: Rc<Unit<'a>>,
        name: &str,
        call: Option<&'a Call>,
        cond: &Cond,
    ) {
        let Some((space, op)) = self.op_named(name) else {
            return;
        };
        let mut unit = unit;
        if space != unit.namespace {
            let (config, candidates) = self.through(&unit, space);
            if candidates > 1 {
                if self.blocked.is_empty() {
                    let base = &unit.config.base;
                    self.blocked =
                        format!("名前空間 {space} を出力する、基底 {base} の単位が、二つ以上ある");
                }
                return;
            }
            self.boundary(caller, &unit, op, cond);
            match config {
                Some(config) if !self.is_entry(op) => {
                    unit = Rc::new(self.enter(&unit, space, config))
                }
                _ => {
                    for exception in &op.signature.exceptions {
                        let found = source(
                            exception,
                            EntrySourceKind::External,
                            op.name.clone(),
                            &op.name,
                        );
                        let said = throws(&unit, EntryTargetKind::Op, &op.name, exception);
                        self.add(caller, found, cond, said);
                    }
                    return;
                }
            }
        }
        let layers = self.layers(&unit, op);
        self.frames.push(Frame {
            unit,
            op,
            call,
            parent: caller,
            layers: Rc::new(layers),
            thrown: Rc::default(),
            wrapped: None,
            calling: None,
        });
        self.layer(self.frames.len() - 1, 0, cond);
    }

    pub(super) fn boundary(&mut self, caller: Option<usize>, unit: &Unit, op: &Op, cond: &Cond) {
        for applied in &op.decorators {
            let Some(decorator) = self.decorator(&applied.decorator) else {
                continue;
            };
            let clauses = decorator.outer_throws.iter();
            for exception in clauses.flat_map(|clause| &clause.exceptions) {
                if exception.starts_with("$param:") {
                    continue;
                }
                let label = format!("{}@{}", op.name, decorator.name);
                let mut found = source(exception, EntrySourceKind::Boundary, label, &op.name);
                found.decorator = decorator.name.clone();
                let said = throws(unit, EntryTargetKind::Op, &op.name, exception);
                self.add(caller, found, cond, said);
            }
        }
    }

    pub(super) fn layers(&self, unit: &Unit, op: &Op) -> Vec<&'a Decorator> {
        let mut layers: Vec<&'a Decorator> = Vec::new();
        if !self.targets(unit, op) {
            return layers;
        }
        for applied in &op.decorators {
            let Some(decorator) = self.decorator(&applied.decorator) else {
                continue;
            };
            if !layers.iter().any(|had| had.name == decorator.name) {
                layers.push(decorator);
            }
        }
        layers
    }
}
