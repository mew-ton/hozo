//! 宣言の本体に書いた呼び出し（書いた順）。

use crate::ambient::hozo::analyzer::{
    Arm, ArmBody, Block, Call, DecoratorDecl, Expr, Handler, MatchArms, Stmt, StmtForm, Tree,
};

/// 宣言 `tree` の本体（op、例外、`decorator fn`）に書いた呼び出し。
pub(crate) fn calls(tree: &Tree) -> Vec<&Call> {
    let body = match tree {
        Tree::Op(decl) => decl.body.as_ref(),
        Tree::Exception(decl) => decl.body.as_ref(),
        Tree::Decorator(DecoratorDecl::Fn(decl)) => decl.body.as_ref(),
        _ => None,
    };
    body.map(written).unwrap_or_default()
}

/// 本体 `body` に書いた呼び出し。
pub(crate) fn written(body: &Block) -> Vec<&Call> {
    let mut found = Vec::new();
    block(body, &mut found);
    found
}

fn block<'a>(block: &'a Block, found: &mut Vec<&'a Call>) {
    statements(&block.statements, found);
}

fn arms<'a>(arms: &'a MatchArms, found: &mut Vec<&'a Call>) {
    let bodies = arms.arms.iter().map(|arm| &arm.body);
    for body in bodies.chain(arms.rest.iter().map(|arm| &arm.body)) {
        match body {
            ArmBody::Call(call) => found.push(call),
            ArmBody::Block(inner) => block(inner, found),
            ArmBody::Atom(_) | ArmBody::Throw(_) => {}
        }
    }
}

fn expr<'a>(expr: &'a Expr, found: &mut Vec<&'a Call>) {
    match expr {
        Expr::Call(call) => found.push(call),
        Expr::Match(matched) => arms(&matched.body, found),
        Expr::Atom(_) => {}
    }
}

fn statements<'a>(written: &'a [Stmt], found: &mut Vec<&'a Call>) {
    for statement in written {
        match &statement.form {
            StmtForm::Val(decl) => decl.value.iter().for_each(|value| expr(value, found)),
            StmtForm::Assign(assign) => expr(&assign.value, found),
            StmtForm::Collect(collect) => expr(&collect.value, found),
            StmtForm::Return(value) => expr(value, found),
            StmtForm::Call(call) => found.push(call),
            StmtForm::Match(matched) => arms(&matched.body, found),
            StmtForm::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    match arm {
                        Arm::Block(inner) => block(inner, found),
                        Arm::Single(single) => statements(std::slice::from_ref(single), found),
                    }
                }
            }
            StmtForm::For(looped) => block(&looped.body, found),
            StmtForm::Try(tried) => {
                block(&tried.body, found);
                match &tried.handler {
                    Handler::Block(inner) => block(inner, found),
                    Handler::Arms(handled) => arms(&handled.body, found),
                }
            }
        }
    }
}
