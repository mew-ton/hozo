//! op の `signature` の計算（ANALYZER_REQ70）。

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    ArmBody, Atom, Call, Callee, ClassifySubject, Decl, Decorator, Expr, Match, MatchSubject, Op,
    ReadRef, Statement,
};

use crate::bodies::{firsts, name_of};
use crate::built::MISSING_PREFIX;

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

struct Signing<'a> {
    /// 名前から、その名前の宣言へ。
    firsts: &'a HashMap<String, Decl>,
    /// 循環の op の名前。
    cyclic: HashSet<String>,
    /// 名前の指す op の、読む state。
    reads: HashMap<String, Vec<String>>,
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
        let mut found = Vec::new();
        for application in &op.decorators {
            let mut name = &application.decorator;
            let mut seen: Vec<&String> = Vec::new();
            let decorator: Option<&'a Decorator> = loop {
                let Some(Decl::Decorator(decorator)) = self.firsts.get(name) else {
                    break None;
                };
                match &decorator.alias {
                    Some(alias) if !seen.contains(&name) => {
                        seen.push(name);
                        name = &alias.target;
                    }
                    Some(_) => break None,
                    None => break Some(decorator),
                }
            };
            if let Some(body) = decorator.and_then(|decorator| decorator.body.as_ref()) {
                found.push(body.statements.as_slice());
            }
        }
        found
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
    let mut signing = Signing {
        firsts: &firsts,
        cyclic: HashSet::new(),
        reads: HashMap::new(),
    };
    signing.cycles();
    let mut first = HashSet::new();
    for (_, _, decl) in decls.iter_mut() {
        let leading = first.insert(name_of(decl).clone());
        let Decl::Op(op) = decl else { continue };
        // 同じ名前の、後ろの宣言は、名前の指す先でない: 呼び出しの辺で戻れないので、循環の op でない。
        op.signature.reads = match (leading, signing.op(&op.name)) {
            (true, Some(pointed)) => signing.named_reads(pointed),
            _ => signing.op_reads(op, false),
        };
    }
}
