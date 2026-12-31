//! 呼び出しの層（ANALYZER_REQ112）。

use super::*;

impl<'a> Signing<'a> {
    /// 呼び出し `called` の層の、適用と、運ぶ宣言（書いた順）。
    pub(super) fn layers<'c>(&self, called: &'c Call) -> Vec<(&'c Application, &'a Decorator)> {
        let known: &'a Known = self.known;
        let layers = called.decorators.iter();
        let layers =
            layers.filter_map(|application| Some((application, known.layer(application)?)));
        layers.collect()
    }

    /// 本体の中に、層を持つ呼び出しがあるか。
    pub(super) fn layered(&self, op: &Op) -> bool {
        let mut found = false;
        if let Some(body) = &op.body {
            statements(&body.statements, &mut |seen| {
                if let Seen::Call(call) = seen {
                    found |= !self.layers(call).is_empty();
                }
            });
        }
        found
    }

    /// 名前空間 `space` に書いた呼び出しの、例外と効果。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn call_outcome(
        &mut self,
        called: &Call,
        (space, inside): (&str, &[String]),
        proceed: &Outcome,
    ) -> Outcome {
        let mut found = self.callee_outcome(&called.callee, space, proceed);
        for (application, carrier) in self.layers(called).into_iter().rev() {
            let again = inside.contains(&carrier.name);
            let deeper = [inside, std::slice::from_ref(&carrier.name)].concat();
            let seen = (space, false, again);
            found = self.applied_outcome(application, carrier, seen, (&found, &deeper));
            let (_, effects) = brought(self.known, std::slice::from_ref(application));
            let callees: Vec<&Callee> = carrier.implicit_calls.iter().collect();
            let said = |_: &str| EffectState::Unknown;
            self.carries(&mut found, (&effects, &callees), space, &said);
        }
        found
    }

    /// 呼び出しの読む state。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn call_reads(&mut self, called: &Call, inside: &[String]) -> Vec<String> {
        let mut found = self.callee_reads(&called.callee);
        for (application, carrier) in self.layers(called) {
            if let Some(body) = carrier.body.as_ref() {
                if !inside.contains(&carrier.name) {
                    let deeper = [inside, std::slice::from_ref(&carrier.name)].concat();
                    self.statement_reads(&body.statements, &mut found, &deeper);
                }
            }
            let (reads, _) = brought(self.known, std::slice::from_ref(application));
            self.listed_reads(&reads, &mut found);
            for callee in &carrier.implicit_calls {
                for state in self.callee_reads(callee) {
                    add(&mut found, &state);
                }
            }
        }
        found
    }
}

impl Signing<'_> {
    /// 本体 `written` の、層を持つ op の呼び出しに、`seen` を入れる。`space` は、本体を書いた op の名前空間。
    pub(super) fn see_layered(&mut self, written: &mut [Statement], space: &str) {
        calls_mut(written, &mut |called| {
            let Callee::Op(callee) = &called.callee else {
                return;
            };
            if self.layers(called).is_empty() {
                return;
            }
            let Some(op) = self.op(&callee.op) else {
                return;
            };
            let outside = self.spaces.get(&op.name).is_some_and(|own| own != space);
            let reads = self.named_reads(op);
            let outcome = self.named_outcome(op, outside);
            let pure = self.named_pure(op);
            called.seen = Some(signature(reads, outcome, pure));
        });
    }
}

/// 文と、その中のブロックの、呼び出し。
fn calls_mut(written: &mut [Statement], found: &mut dyn FnMut(&mut Call)) {
    for statement in written {
        match statement {
            Statement::Val(statement) => {
                if let Some(value) = &mut statement.expr {
                    expr_calls_mut(value, found);
                }
            }
            Statement::Assign(statement) => expr_calls_mut(&mut statement.expr, found),
            Statement::Collect(statement) => expr_calls_mut(&mut statement.expr, found),
            Statement::Return(statement) => expr_calls_mut(&mut statement.expr, found),
            Statement::Call(statement) => found(&mut statement.call),
            Statement::Match(statement) => match_calls_mut(&mut statement.match_, found),
            Statement::Disjoint(statement) => {
                for arm in &mut statement.arms {
                    calls_mut(&mut arm.statements, found);
                }
            }
            Statement::For(statement) => calls_mut(&mut statement.body, found),
            Statement::Try(statement) => {
                calls_mut(&mut statement.body, found);
                calls_mut(&mut statement.catch.body, found);
            }
            Statement::Throw(_) => {}
        }
    }
}

fn expr_calls_mut(written: &mut Expr, found: &mut dyn FnMut(&mut Call)) {
    match written {
        Expr::Call(written) => found(&mut written.call),
        Expr::Match(written) => match_calls_mut(&mut written.match_, found),
        Expr::Atom(_) => {}
    }
}

fn match_calls_mut(written: &mut Match, found: &mut dyn FnMut(&mut Call)) {
    for arm in &mut written.arms {
        match &mut arm.body {
            ArmBody::Call(body) => found(&mut body.call),
            ArmBody::Block(body) => {
                calls_mut(&mut body.statements, found);
                if let Some(value) = &mut body.value {
                    expr_calls_mut(value, found);
                }
            }
            ArmBody::Atom(_) | ArmBody::None(_) | ArmBody::Throw(_) => {}
        }
    }
}
