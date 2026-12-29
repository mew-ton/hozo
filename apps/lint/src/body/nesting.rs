use super::*;

/// 文の並びの、入れ子の点数と、その道筋。
pub(super) fn nesting(statements: &[Statement]) -> Score {
    let mut best = (0, Vec::new());
    for statement in statements {
        match statement {
            Statement::For(x) if x.disjoint => {
                deeper(&mut best, "disjoint for", 2, nesting(&x.body))
            }
            Statement::For(x) => deeper(&mut best, "for", 1, nesting(&x.body)),
            Statement::Disjoint(x) => {
                for arm in &x.arms {
                    deeper(&mut best, "disjoint", 2, nesting(&arm.statements));
                }
            }
            Statement::Try(x) => {
                deeper(&mut best, "try", 2, nesting(&x.body));
                // 受けた例外の `match` だけの `catch` は、その `match` を、`try` の一部に数える
                let caught = match x.catch.body.as_slice() {
                    [Statement::Match(only)]
                        if matches!(only.match_.subject, MatchSubject::Caught(_)) =>
                    {
                        arms_nesting(&only.match_)
                    }
                    body => nesting(body),
                };
                deeper(&mut best, "try", 2, caught);
            }
            Statement::Match(x) => deeper(&mut best, "match", 2, arms_nesting(&x.match_)),
            Statement::Val(x) => {
                if let Some(expr) = &x.expr {
                    expr_nesting(&mut best, expr);
                }
            }
            Statement::Assign(x) => expr_nesting(&mut best, &x.expr),
            Statement::Collect(x) => expr_nesting(&mut best, &x.expr),
            Statement::Return(x) => expr_nesting(&mut best, &x.expr),
            Statement::Call(_) | Statement::Throw(_) => {}
        }
    }
    best
}

pub(super) fn expr_nesting(best: &mut Score, expr: &Expr) {
    if let Expr::Match(x) = expr {
        deeper(best, "match", 2, arms_nesting(&x.match_));
    }
}

pub(super) fn arms_nesting(match_: &Match) -> Score {
    let mut best = (0, Vec::new());
    for arm in &match_.arms {
        let ArmBody::Block(block) = &arm.body else {
            continue;
        };
        let inner = nesting(&block.statements);
        if inner.0 > best.0 {
            best = inner;
        }
        if let Some(value) = &block.value {
            let mut valued = (0, Vec::new());
            expr_nesting(&mut valued, value);
            if valued.0 > best.0 {
                best = valued;
            }
        }
    }
    best
}
