//! 配線の本体の文の辿り方。

use hozo_ir::generated::{ArmBody, Atom, Call, Callee, Expr, Match, MatchSubject, Statement};

/// 文の並びの中に書いたもの。入れ子のブロックの中も含み、並びは、書いた順。
#[derive(Default)]
pub(crate) struct Seen<'a> {
    pub statements: Vec<&'a Statement>,
    pub calls: Vec<&'a Call>,
    /// 値の位置に書いた値。値の中の値（レコードのフィールド、並びの要素、`??` の両辺）は、含まない。
    pub atoms: Vec<&'a Atom>,
    pub matches: Vec<&'a Match>,
}

pub(crate) fn seen(statements: &[Statement]) -> Seen<'_> {
    let mut seen = Seen::default();
    seen.statements(statements);
    seen
}

impl<'a> Seen<'a> {
    fn statements(&mut self, statements: &'a [Statement]) {
        for statement in statements {
            self.statements.push(statement);
            match statement {
                Statement::Val(x) => {
                    if let Some(expr) = &x.expr {
                        self.expr(expr);
                    }
                }
                Statement::Assign(x) => self.expr(&x.expr),
                Statement::Collect(x) => self.expr(&x.expr),
                Statement::Return(x) => self.expr(&x.expr),
                Statement::Call(x) => self.call(&x.call),
                Statement::Match(x) => self.match_(&x.match_),
                Statement::Disjoint(x) => {
                    for arm in &x.arms {
                        self.statements(&arm.statements);
                    }
                }
                Statement::For(x) => {
                    self.atoms.push(&x.of);
                    self.statements(&x.body);
                }
                Statement::Try(x) => {
                    self.statements(&x.body);
                    self.statements(&x.catch.body);
                }
                Statement::Throw(x) => {
                    self.atoms.extend(x.throw.args.iter().map(|arg| &arg.value));
                }
            }
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Call(x) => self.call(&x.call),
            Expr::Match(x) => self.match_(&x.match_),
            Expr::Atom(x) => self.atoms.push(&x.atom),
        }
    }

    fn call(&mut self, call: &'a Call) {
        self.calls.push(call);
        self.atoms.extend(call.args.iter().map(|arg| &arg.value));
    }

    fn match_(&mut self, match_: &'a Match) {
        self.matches.push(match_);
        if let MatchSubject::Value(subject) = &match_.subject {
            self.atoms.push(&subject.atom);
        }
        for arm in &match_.arms {
            match &arm.body {
                ArmBody::Call(x) => self.call(&x.call),
                ArmBody::Atom(x) => self.atoms.push(&x.atom),
                ArmBody::None(_) => {}
                ArmBody::Throw(x) => self.atoms.extend(x.args.iter().map(|arg| &arg.value)),
                ArmBody::Block(x) => {
                    self.statements(&x.statements);
                    if let Some(value) = &x.value {
                        self.expr(value);
                    }
                }
            }
        }
    }
}

/// 値 `atom` と、その中の値が読む状態の名前。
pub(crate) fn states(atom: &Atom) -> Vec<&str> {
    match atom {
        Atom::State(x) => vec![x.state.as_str()],
        Atom::Record(x) => x
            .fields
            .iter()
            .flat_map(|each| states(&each.value))
            .collect(),
        Atom::List(x) => x
            .items
            .iter()
            .flat_map(|each| states(&each.value))
            .collect(),
        Atom::Coalesce(x) => [&x.value, &x.fallback]
            .into_iter()
            .flat_map(states)
            .collect(),
        Atom::Name(_) | Atom::Literal(_) | Atom::None(_) | Atom::Ambient(_) | Atom::Caught(_) => {
            Vec::new()
        }
    }
}

/// 文の並びの中に、包んだ関数の呼び出しがあるか。
pub(crate) fn proceeds(statements: &[Statement]) -> bool {
    let calls = seen(statements).calls;
    calls
        .iter()
        .any(|call| matches!(call.callee, Callee::Proceed(_)))
}

/// 文の式が `match` のとき、そのアームのブロックの文。
pub(crate) fn arm_blocks(statement: &Statement) -> Vec<&[Statement]> {
    let expr = match statement {
        Statement::Val(x) => x.expr.as_ref(),
        Statement::Assign(x) => Some(&x.expr),
        Statement::Collect(x) => Some(&x.expr),
        Statement::Return(x) => Some(&x.expr),
        _ => None,
    };
    let match_ = match (statement, expr) {
        (Statement::Match(x), _) => &x.match_,
        (_, Some(Expr::Match(x))) => &x.match_,
        _ => return Vec::new(),
    };
    let bodies = match_.arms.iter().map(|arm| &arm.body);
    bodies
        .filter_map(|body| match body {
            ArmBody::Block(block) => Some(block.statements.as_slice()),
            _ => None,
        })
        .collect()
}
