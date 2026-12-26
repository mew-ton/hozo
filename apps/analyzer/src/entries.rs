//! 出力の、入口の op ごとの、求めるケース（ANALYZER_REQ107）。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use hozo_ir::generated::{
    ArmBody, Atom, Call, Callee, Classify, DecidedBy, Decl, Decorator, EffectRef, Entry,
    EntrySource, EntrySourceKind, EntryStep, EntryStepVerb, EntryTargetKind, Expr, Match, MatchArm,
    MatchSubject, NamespaceConfig, NamespaceConfigs, Op, Program, Statement, ThrowBody, Type,
};

use crate::bodies::{name_of, standard_cases};
use crate::generated::Output;

/// 辿っている出力。
struct Unit<'a> {
    namespace: &'a str,
    config: &'a NamespaceConfig,
    /// 対象のファイルが、すべてか。偽なら、`Output.files`。
    all: bool,
    via: Vec<String>,
}

/// 差し替えに言うことか、届かない理由。
type Way = Result<Vec<EntryStep>, String>;

/// 辿っている場所へ届く条件。`why` が空でなければ、届かない。
#[derive(Clone, Default)]
struct Cond {
    steps: Vec<EntryStep>,
    why: String,
}

impl Cond {
    fn with(&self, way: Way) -> Cond {
        if !self.why.is_empty() {
            return self.clone();
        }
        match way {
            Ok(steps) => Cond {
                steps: self.steps.iter().cloned().chain(steps).collect(),
                why: String::new(),
            },
            Err(why) => Cond {
                steps: Vec::new(),
                why,
            },
        }
    }
}

/// 辿っている op 一つ。本体のあるデコレータの中を辿る間は、`wrapped` がある。
#[derive(Clone)]
struct Frame<'a> {
    unit: Rc<Unit<'a>>,
    op: &'a Op,
    call: Option<&'a Call>,
    parent: Option<usize>,
    layers: Rc<Vec<&'a Decorator>>,
    /// 本体のないデコレータが足した例外。
    thrown: Rc<RefCell<HashSet<&'a str>>>,
    wrapped: Option<Wrapped<'a>>,
}

#[derive(Clone, Copy)]
struct Wrapped<'a> {
    decorator: &'a Decorator,
    /// デコレータを持つ op の `Frame`。
    base: usize,
    /// 包んだ関数の呼び出しで進む、デコレータの番号。
    next: usize,
}

/// `try` のブロックの中で見つけた発生源。
#[derive(Clone)]
struct Held {
    frame: Option<usize>,
    source: EntrySource,
    cond: Cond,
    own: Vec<EntryStep>,
}

struct Catching {
    frame: usize,
    name: String,
    sources: Vec<Held>,
}

enum Walked<'a> {
    Call(&'a Call),
    Match(&'a Match),
}

fn walked(statement: &Statement) -> Option<Walked<'_>> {
    let expr = match statement {
        Statement::Val(val) => val.expr.as_ref()?,
        Statement::Assign(assign) => &assign.expr,
        Statement::Collect(collect) => &collect.expr,
        Statement::Return(returned) => &returned.expr,
        Statement::Call(call) => return Some(Walked::Call(&call.call)),
        Statement::Match(matched) => return Some(Walked::Match(&matched.match_)),
        _ => return None,
    };
    match expr {
        Expr::Call(call) => Some(Walked::Call(&call.call)),
        Expr::Match(matched) => Some(Walked::Match(&matched.match_)),
        Expr::Atom(_) => None,
    }
}

/// 文と、その中の文のすべて。
fn each<'a>(statements: &'a [Statement], see: &mut dyn FnMut(&'a Statement)) {
    for statement in statements {
        see(statement);
        match statement {
            Statement::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    each(&arm.statements, see);
                }
            }
            Statement::For(repeated) => each(&repeated.body, see),
            Statement::Try(tried) => {
                each(&tried.body, see);
                each(&tried.catch.body, see);
            }
            other => {
                if let Some(Walked::Match(matched)) = walked(other) {
                    blocks(matched, see);
                }
            }
        }
    }
}

fn blocks<'a>(matched: &'a Match, see: &mut dyn FnMut(&'a Statement)) {
    for arm in &matched.arms {
        let ArmBody::Block(block) = &arm.body else {
            continue;
        };
        each(&block.statements, see);
        if let Some(Expr::Match(inner)) = &block.value {
            blocks(&inner.match_, see);
        }
    }
}

fn noneable(returns: Option<&Type>) -> bool {
    matches!(returns, Some(Type::Optional(_) | Type::Array(_)))
}

fn never(op: &Op) -> bool {
    matches!(op.returns, Some(Type::Never(_)))
}

fn case_of<'a>(classify: &'a Classify, exception: &str) -> Option<&'a str> {
    let mut rest = None;
    for case in &classify.cases {
        if case.exceptions.iter().flatten().any(|x| x == exception) {
            return Some(&case.name);
        }
        if case.rest == Some(true) {
            rest = Some(case.name.as_str());
        }
    }
    rest
}

fn source(exception: &str, kind: EntrySourceKind, label: String, name: &str) -> EntrySource {
    EntrySource {
        exception: exception.to_string(),
        kind,
        label,
        name: name.to_string(),
        decorator: String::new(),
        cases: Vec::new(),
        catch: false,
        steps: Vec::new(),
        why: String::new(),
    }
}

fn step(unit: &Unit, verb: EntryStepVerb, kind: EntryTargetKind, name: &str) -> EntryStep {
    EntryStep {
        via: unit.via.clone(),
        verb,
        kind,
        name: name.to_string(),
        decorator: String::new(),
        exception: String::new(),
        case: String::new(),
    }
}

fn throws(unit: &Unit, kind: EntryTargetKind, name: &str, exception: &str) -> Vec<EntryStep> {
    let mut said = step(unit, EntryStepVerb::Throws, kind, name);
    said.exception = exception.to_string();
    vec![said]
}

fn key(source: &EntrySource) -> (String, String) {
    (source.exception.clone(), source.label.clone())
}

type Keep<'k> = Option<&'k dyn Fn(&str) -> bool>;

/// `catch` の中へ届く条件: 理由のない、最初の発生源に、投げさせる。
fn catch_cond(held: &[Held], keep: Keep) -> Cond {
    for found in held {
        if keep.is_some_and(|keep| !keep(&found.source.exception)) {
            continue;
        }
        let cond = found.cond.with(Ok(found.own.clone()));
        if cond.why.is_empty() {
            return cond;
        }
    }
    Cond {
        steps: Vec::new(),
        why: "例外を受けた後の道にあり、そこへ入らせる出どころを、差し替えで、起こせない"
            .to_string(),
    }
}

struct Walker<'a> {
    decls: &'a HashMap<&'a str, (&'a str, &'a Decl)>,
    namespaces: &'a NamespaceConfigs,
    output: &'a Output,
    frames: Vec<Frame<'a>>,
    found: Vec<EntrySource>,
    index: HashMap<(String, String), usize>,
    caught: Vec<EntrySource>,
    walking: HashSet<&'a str>,
    blocked: String,
    /// `try` のブロックを辿る間、発生源は、ここに持つ。
    capture: Option<Vec<Held>>,
    catches: Vec<Catching>,
}

impl<'a> Walker<'a> {
    fn op_named(&self, name: &str) -> Option<(&'a str, &'a Op)> {
        match self.decls.get(name) {
            Some((space, Decl::Op(op))) => Some((space, op)),
            _ => None,
        }
    }

    fn decorator(&self, name: &str) -> Option<&'a Decorator> {
        match self.decls.get(name) {
            Some((_, Decl::Decorator(decorator))) => Some(decorator),
            _ => None,
        }
    }

    fn classify(&self, name: &str) -> Option<&'a Classify> {
        match self.decls.get(name) {
            Some((_, Decl::Classify(classify))) => Some(classify),
            _ => None,
        }
    }

    fn is_entry(&self, op: &Op) -> bool {
        let mut applied = op.decorators.iter();
        applied.any(|at| {
            self.decorator(&at.decorator)
                .is_some_and(|found| found.entry)
        })
    }

    fn targets(&self, unit: &Unit, op: &Op) -> bool {
        unit.all || self.output.files.contains(&op.span.file)
    }

    /// 名前空間 `space` の、通す出力と、`base` の等しい設定の数（`index` で決まれば、1）。
    fn through(&self, unit: &Unit, space: &str) -> (Option<&'a NamespaceConfig>, usize) {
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

    fn enter(&self, unit: &Unit, space: &'a str, config: &'a NamespaceConfig) -> Unit<'a> {
        let mut via = unit.via.clone();
        via.push(space.to_string());
        Unit {
            namespace: space,
            config,
            all: config.index != self.output.config.index,
            via,
        }
    }

    fn add(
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

    fn add_caught(&mut self, held: &Held) {
        let mut source = held.source.clone();
        let cond = held.cond.with(Ok(held.own.clone()));
        source.steps = cond.steps;
        source.why = cond.why;
        if !self.caught.iter().any(|had| key(had) == key(&source)) {
            self.caught.push(source);
        }
    }

    fn held(&self, frame: usize, name: &str) -> Vec<Held> {
        let mut catches = self.catches.iter().rev();
        let found = catches.find(|catching| catching.frame == frame && catching.name == name);
        found
            .map(|catching| catching.sources.clone())
            .unwrap_or_default()
    }

    /// `throw e`: `try` の中の発生源を、足す。
    fn rethrow(&mut self, frame: usize, name: &str, keep: Keep, why: &str) {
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

    fn arm(&self, frame: usize, body: &ThrowBody, cases: &[String], catch: bool) -> EntrySource {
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

    fn op(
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
        });
        self.layer(self.frames.len() - 1, 0, cond);
    }

    fn boundary(&mut self, caller: Option<usize>, unit: &Unit, op: &Op, cond: &Cond) {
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

    fn layers(&self, unit: &Unit, op: &Op) -> Vec<&'a Decorator> {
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

    /// op のデコレータの `at` 番目から、中を辿る。
    fn layer(&mut self, base: usize, at: usize, cond: &Cond) {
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
                self.statements(self.frames.len() - 1, &body.statements, cond);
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

    fn statements(&mut self, frame: usize, list: &'a [Statement], cond: &Cond) {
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

    fn call(&mut self, frame: usize, call: &'a Call, cond: &Cond) {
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

    fn matched(&mut self, frame: usize, matched: &'a Match, cond: &Cond) {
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
    fn entered(&mut self, frame: usize, matched: &'a Match, arm: &MatchArm) -> Way {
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

    /// 値を「ない」にする条件。
    fn none(&mut self, frame: usize, atom: &'a Atom, depth: usize) -> Way {
        if depth > 16 {
            return Err("値の出どころを、辿りきれない".to_string());
        }
        let at = self.frames[frame].clone();
        let name = match atom {
            Atom::State(state) if !state.path.is_empty() => {
                return Err(format!("状態 {} の値の一部で決まる", state.state));
            }
            Atom::State(state) => {
                let said = step(
                    &at.unit,
                    EntryStepVerb::None,
                    EntryTargetKind::State,
                    &state.state,
                );
                return Ok(vec![said]);
            }
            Atom::Name(named) => match named.path.as_slice() {
                [name] => name,
                path => return Err(format!("値の一部（{}）で決まる", path.join("."))),
            },
            _ => return Err("値の出どころを、辿れない".to_string()),
        };
        let body = match at.wrapped {
            Some(wrapped) => {
                if wrapped
                    .decorator
                    .params
                    .iter()
                    .any(|param| &param.name == name)
                {
                    return Err(format!("デコレータの引数（{name}）で決まる"));
                }
                wrapped.decorator.body.as_ref()
            }
            None => {
                if at.op.params.iter().any(|param| &param.name == name) {
                    let (Some(parent), Some(call)) = (at.parent, at.call) else {
                        return Err(format!("入口の入力（{name}）で決まる"));
                    };
                    return match call.args.iter().find(|arg| &arg.param == name) {
                        Some(arg) => self.none(parent, &arg.value, depth + 1),
                        None => Err(format!("引数 {name} の値を、辿れない")),
                    };
                }
                at.op.body.as_ref()
            }
        };
        let mut written = 0;
        let mut bound = None;
        let statements = body
            .map(|body| body.statements.as_slice())
            .unwrap_or_default();
        each(statements, &mut |statement| match statement {
            Statement::Val(val) if &val.name == name => {
                written += 1;
                bound = val.expr.as_ref();
            }
            Statement::Assign(assign) if &assign.name == name => written += 1,
            Statement::Collect(collect) if &collect.name == name => written += 1,
            _ => {}
        });
        match bound {
            Some(expr) if written == 1 => self.none_expr(frame, expr, depth),
            _ => Err(format!("値 {name} の出どころが、一つに決まらない")),
        }
    }

    fn none_expr(&mut self, frame: usize, expr: &'a Expr, depth: usize) -> Way {
        let call = match expr {
            Expr::Atom(atom) => return self.none(frame, &atom.atom, depth + 1),
            Expr::Call(call) => &call.call,
            Expr::Match(_) => return Err("値の出どころを、辿れない".to_string()),
        };
        match &call.callee {
            Callee::Read(callee) => match self.decls.get(callee.read.as_str()) {
                Some((_, Decl::Read(read))) if noneable(Some(&read.returns)) => {
                    let unit = &self.frames[frame].unit;
                    Ok(vec![step(
                        unit,
                        EntryStepVerb::None,
                        EntryTargetKind::Read,
                        &read.name,
                    )])
                }
                _ => Err(format!("read {} が、「ない」を返せない", callee.read)),
            },
            Callee::Op(callee) => self.none_op(frame, &callee.op, call, depth),
            _ => Err("値の出どころを、辿れない".to_string()),
        }
    }

    fn none_op(&mut self, frame: usize, name: &str, call: &'a Call, depth: usize) -> Way {
        let found = self.op_named(name);
        let Some((space, op)) = found.filter(|(_, op)| noneable(op.returns.as_ref())) else {
            return Err(format!("op {name} が、「ない」を返せない"));
        };
        let mut unit = self.frames[frame].unit.clone();
        if space != unit.namespace {
            let (config, candidates) = self.through(&unit, space);
            if candidates > 1 {
                return Err(format!(
                    "op {name} の名前空間を出力する単位が、二つ以上ある"
                ));
            }
            match config {
                Some(config) if !self.is_entry(op) => {
                    unit = Rc::new(self.enter(&unit, space, config))
                }
                _ => {
                    return Ok(vec![step(
                        &unit,
                        EntryStepVerb::None,
                        EntryTargetKind::Op,
                        name,
                    )])
                }
            }
        }
        let Some(body) = op.body.as_ref().filter(|_| self.targets(&unit, op)) else {
            return Ok(vec![step(
                &unit,
                EntryStepVerb::None,
                EntryTargetKind::Leaf,
                name,
            )]);
        };
        let mut returns = Vec::new();
        each(&body.statements, &mut |statement| {
            if let Statement::Return(returned) = statement {
                returns.push(&returned.expr);
            }
        });
        let [returned] = returns.as_slice() else {
            return Err(format!("op {name} の戻り値の出どころが、一つに決まらない"));
        };
        self.frames.push(Frame {
            unit,
            op,
            call: Some(call),
            parent: Some(frame),
            layers: Rc::default(),
            thrown: Rc::default(),
            wrapped: None,
        });
        self.none_expr(self.frames.len() - 1, returned, depth + 1)
    }
}

fn entry(walker: Walker, root: &Op) -> Entry {
    let mut walker = walker;
    let unit = Unit {
        namespace: &walker.output.viewer,
        config: &walker.output.config,
        all: false,
        via: Vec::new(),
    };
    walker.op(None, Rc::new(unit), &root.name, None, &Cond::default());
    let mut entry = Entry {
        op: root.name.clone(),
        normal: !never(root),
        blocked: walker.blocked,
        sources: Vec::new(),
        caught: Vec::new(),
    };
    if !entry.blocked.is_empty() {
        return entry;
    }
    let mut seen: Vec<&String> = Vec::new();
    for exception in &root.signature.exceptions {
        if seen.contains(&exception) {
            continue;
        }
        seen.push(exception);
        let had = entry.sources.len();
        let found = walker
            .found
            .iter()
            .filter(|found| &found.exception == exception);
        entry.sources.extend(found.cloned());
        if entry.sources.len() == had {
            let mut unknown = source(exception, EntrySourceKind::Unknown, String::new(), "");
            unknown.why = "出どころが、流れの中に、見つからない".to_string();
            entry.sources.push(unknown);
        }
    }
    for mut caught in walker.caught {
        if walker.index.contains_key(&key(&caught)) && caught.why.is_empty() {
            caught.steps = Vec::new();
            caught.why = "同じ出どころが、受ける文の外でも、呼ばれる".to_string();
        }
        entry.caught.push(caught);
    }
    entry
}

pub(crate) fn entries(
    program: &Program,
    namespaces: &NamespaceConfigs,
    output: &Output,
) -> Vec<Entry> {
    let mut decls: HashMap<&str, (&str, &Decl)> = HashMap::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            let name = name_of(decl);
            decls
                .entry(name.as_str())
                .or_insert((&namespace.name, decl));
        }
    }
    let mut entries = Vec::new();
    let viewed = program
        .namespaces
        .iter()
        .filter(|namespace| namespace.name == output.viewer);
    for decl in viewed.flat_map(|namespace| &namespace.decls) {
        let Decl::Op(op) = decl else { continue };
        let walker = Walker {
            decls: &decls,
            namespaces,
            output,
            frames: Vec::new(),
            found: Vec::new(),
            index: HashMap::new(),
            caught: Vec::new(),
            walking: HashSet::new(),
            blocked: String::new(),
            capture: None,
            catches: Vec::new(),
        };
        if output.files.contains(&op.span.file) && walker.is_entry(op) {
            entries.push(entry(walker, op));
        }
    }
    entries
}
