//! op の `signature` の計算（ANALYZER_REQ70、ANALYZER_REQ71、ANALYZER_REQ72）。

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    Application, ArmBody, Atom, Call, Callee, CatchMode, ClassifySubject, Decl, DecoratorTarget,
    EffectRef, Expr, Match, MatchSubject, NamedEffect, Op, ReadRef, Statement, ThrowBody,
    ThrowsClause,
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

/// 投げる例外と、起こす効果。同じものは、最初の一つだけ。代わりの名前は、入れない。
#[derive(Clone, Default)]
struct Outcome {
    exceptions: Vec<String>,
    effects: Vec<EffectRef>,
}

impl Outcome {
    fn throws(&mut self, exception: &str) {
        add(&mut self.exceptions, exception);
    }

    fn causes(&mut self, effect: &EffectRef) {
        let name = match effect {
            EffectRef::Named(effect) => &effect.effect,
            EffectRef::Direct(effect) => &effect.state,
        };
        if !name.starts_with(MISSING_PREFIX) && !self.effects.contains(effect) {
            self.effects.push(effect.clone());
        }
    }

    fn joins(&mut self, other: &Outcome) {
        other
            .exceptions
            .iter()
            .for_each(|exception| self.throws(exception));
        other.effects.iter().for_each(|effect| self.causes(effect));
    }
}

/// 文を囲む、`catch` のブロック。
struct Catching<'s> {
    name: &'s str,
    /// その try の受ける例外。
    caught: Vec<String>,
    /// ブロックの中で、同じ名前の受けた例外を対象にする `match` の、囲むアーム: classify と、受けるケース。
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
        found
            .effects
            .iter()
            .for_each(|effect| self.effects.causes(effect));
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
                catching.arms.iter().all(|(classify, cases)| {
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

/// 節の例外。`$param:名前` は、適用の引数の値の名前。
fn clause_exceptions(clauses: &[ThrowsClause], application: &Application) -> Vec<String> {
    let written = clauses.iter().flat_map(|clause| &clause.exceptions);
    written
        .flat_map(|name| spelled(application, name))
        .collect()
}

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
                for exception in self.effect_throws(&callee.effect) {
                    found.throws(exception);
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

    /// 名前空間 `space` の op の、例外と効果。`outside` は、外から見るか。`cyclic` は、op が、循環の op か。
    fn op_outcome(&mut self, op: &Op, space: &str, outside: bool, cyclic: bool) -> Outcome {
        let none = Outcome::default();
        let mut found = Outcome::default();
        if !cyclic {
            match &op.body {
                Some(body) => found = self.body_outcome(&body.statements, space, &none),
                None => {
                    for callee in &op.calls {
                        found.joins(&self.callee_outcome(callee, space, &none));
                    }
                }
            }
        }
        for clause in &op.throws {
            clause
                .exceptions
                .iter()
                .for_each(|exception| found.throws(exception));
        }
        op.effects.iter().for_each(|effect| found.causes(effect));
        for effect in &op.carried.effects {
            found.causes(effect);
            for exception in self.effect_throws(effect) {
                found.throws(exception);
            }
        }
        for carried in &op.carried.calls {
            let waits = cyclic
                && matches!(&carried.callee, Callee::Op(callee) if self.cyclic.contains(&callee.op));
            if !waits {
                found.joins(&self.callee_outcome(&carried.callee, space, &none));
            }
        }
        for application in op.decorators.iter().rev() {
            let Some(carrier) = self.known.carrier(application, &DecoratorTarget::Op) else {
                continue;
            };
            match &carrier.body {
                Some(_) if cyclic => continue,
                Some(body) => {
                    found = self.body_outcome(&body.statements, space, &found);
                }
                None => {
                    for clause in &carrier.catches {
                        for exception in clause
                            .exceptions
                            .iter()
                            .flat_map(|name| spelled(application, name))
                        {
                            let before = found.exceptions.len();
                            found.exceptions.retain(|thrown| *thrown != exception);
                            if found.exceptions.len() == before || clause.mode != CatchMode::Halts {
                                continue;
                            }
                            let halts = clause
                                .halts
                                .iter()
                                .flat_map(|name| spelled(application, name));
                            for effect in halts.flat_map(|name| self.known.effects(&name)) {
                                let effect = EffectRef::Named(NamedEffect { effect });
                                found.causes(&effect);
                                for exception in self.effect_throws(&effect) {
                                    found.throws(exception);
                                }
                            }
                        }
                    }
                }
            }
            for exception in clause_exceptions(&carrier.throws, application) {
                found.throws(&exception);
            }
            if outside {
                for exception in clause_exceptions(&carrier.outer_throws, application) {
                    found.throws(&exception);
                }
            }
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
        let mut found = Vec::new();
        if !cyclic {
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
            for body in self.wrapping(op) {
                self.statement_reads(body, &mut found);
            }
        }
        for read in op.reads.iter().chain(&op.carried.reads) {
            let state = match read {
                ReadRef::Direct(read) => Some(read.state.as_str()),
                ReadRef::Named(read) => self.read_state(&read.read),
            };
            if let Some(state) = state {
                add(&mut found, state);
            }
        }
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

/// op の宣言に、`signature` を入れる。
pub(crate) fn sign(decls: &mut [(usize, &str, Decl)]) {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing {
        firsts: &firsts,
        cyclic: HashSet::new(),
        reads: HashMap::new(),
        spaces: spaces(decls),
        known: &known,
        outcomes: HashMap::new(),
        pure: HashMap::new(),
    };
    signing.cycles();
    let mut first = HashSet::new();
    for (_, space, decl) in decls.iter_mut() {
        let leading = first.insert(name_of(decl).clone());
        let Decl::Op(op) = decl else { continue };
        // 同じ名前の、後ろの宣言は、名前の指す先でない: 呼び出しの辺で戻れないので、循環の op でない。
        let (reads, outcome, pure) = match (leading, signing.op(&op.name)) {
            (true, Some(pointed)) => (
                signing.named_reads(pointed),
                signing.named_outcome(pointed, false),
                signing.named_pure(pointed),
            ),
            _ => {
                let reads = signing.op_reads(op, false);
                let outcome = signing.op_outcome(op, space, false, false);
                let pure = signing.op_pure(op, &reads, &outcome, false);
                (reads, outcome, pure)
            }
        };
        op.signature.reads = reads;
        op.signature.exceptions = outcome.exceptions;
        op.signature.effects = outcome.effects;
        op.signature.pure = pure;
    }
}
