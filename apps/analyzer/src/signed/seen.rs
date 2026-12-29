use super::*;

/// 文の中に書いたもののうち、計算に要るもの。
pub(super) enum Seen<'a> {
    /// 値の中の `StateAtom` の state。
    State(&'a str),
    /// 引数の値を見た後の、呼び出し。
    Call(&'a Call),
    /// 対象を書かない `match` の、classify。
    Owned(&'a str),
}

pub(super) fn atom<'a>(value: &'a Atom, see: &mut dyn FnMut(Seen<'a>)) {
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

pub(super) fn call<'a>(called: &'a Call, see: &mut dyn FnMut(Seen<'a>)) {
    for arg in &called.args {
        atom(&arg.value, see);
    }
    see(Seen::Call(called));
}

pub(super) fn matched<'a>(found: &'a Match, see: &mut dyn FnMut(Seen<'a>)) {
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

pub(super) fn expr<'a>(written: &'a Expr, see: &mut dyn FnMut(Seen<'a>)) {
    match written {
        Expr::Call(written) => call(&written.call, see),
        Expr::Match(written) => matched(&written.match_, see),
        Expr::Atom(written) => atom(&written.atom, see),
    }
}

/// 文と、その中のブロックに書いたものを、書いた順に見る。
pub(super) fn statements<'a>(written: &'a [Statement], see: &mut dyn FnMut(Seen<'a>)) {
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

/// 節に書いた例外の名前。`$param:名前` は、適用の引数の値の名前。
pub(super) fn spelled(application: &Application, name: &str) -> Vec<String> {
    passed(application, name).unwrap_or_else(|| vec![name.to_string()])
}

pub(super) struct Signing<'a> {
    /// 名前から、その名前の宣言へ。
    pub(super) firsts: &'a HashMap<String, Decl>,
    /// 循環の op の名前。
    pub(super) cyclic: HashSet<String>,
    /// 名前の指す op の、読む state。
    pub(super) reads: HashMap<String, Vec<String>>,
    /// 名前の指す宣言の、名前空間。
    pub(super) spaces: HashMap<String, String>,
    pub(super) known: &'a Known,
    /// 名前の指す op の、内から見た（偽）、外から見た（真）、例外と効果。
    pub(super) outcomes: HashMap<(String, bool), Outcome>,
    /// 名前の指す op が、純粋か。
    pub(super) pure: HashMap<String, bool>,
}
