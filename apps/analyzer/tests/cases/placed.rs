//! 値を入れた位置と、そのアームを、短い文字列にする補助。

use super::*;

pub(super) fn placed_atom(atom: &Atom, found: &mut Vec<String>) {
    match atom {
        Atom::Record(atom) => {
            for field in &atom.fields {
                arm_said(&format!("field {}", field.name), &field.arm, found);
                placed_atom(&field.value, found);
            }
        }
        Atom::List(atom) => {
            found.push(format!("[] {}", type_said(&atom.type_)));
            for item in &atom.items {
                arm_said("item", &item.arm, found);
                placed_atom(&item.value, found);
            }
        }
        Atom::Coalesce(atom) => {
            arm_said("??", &atom.arm, found);
            placed_atom(&atom.value, found);
            placed_atom(&atom.fallback, found);
        }
        _ => {}
    }
}

pub(super) fn placed_args(args: &[CallArg], found: &mut Vec<String>) {
    for arg in args {
        arm_said(&format!("arg {}", arg.param), &arg.arm, found);
        placed_atom(&arg.value, found);
    }
}

pub(super) fn placed_match(matched: &Match, found: &mut Vec<String>) {
    if let MatchSubject::Value(subject) = &matched.subject {
        placed_atom(&subject.atom, found);
    }
    for arm in &matched.arms {
        arm_said(&format!("{} =>", arm.cases.join(",")), &arm.arm, found);
        match &arm.body {
            ArmBody::Call(body) => placed_args(&body.call.args, found),
            ArmBody::Atom(body) => placed_atom(&body.atom, found),
            ArmBody::None(_) => {}
            ArmBody::Throw(body) => placed_args(&body.args, found),
            ArmBody::Block(body) => {
                placed_statements(&body.statements, found);
                if let Some(value) = &body.value {
                    placed_expr(value, found);
                }
            }
        }
    }
}

pub(super) fn placed_expr(expr: &Expr, found: &mut Vec<String>) {
    match expr {
        Expr::Call(expr) => placed_args(&expr.call.args, found),
        Expr::Match(expr) => placed_match(&expr.match_, found),
        Expr::Atom(expr) => placed_atom(&expr.atom, found),
    }
}

pub(super) fn placed_statements(statements: &[Statement], found: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                arm_said(&format!("val {}", statement.name), &statement.arm, found);
                if let Some(expr) = &statement.expr {
                    placed_expr(expr, found);
                }
            }
            Statement::Assign(statement) => {
                arm_said(&format!("{} =", statement.name), &statement.arm, found);
                placed_expr(&statement.expr, found);
            }
            Statement::Collect(statement) => {
                arm_said(
                    &format!("{} collect", statement.name),
                    &statement.arm,
                    found,
                );
                placed_expr(&statement.expr, found);
            }
            Statement::Return(statement) => {
                arm_said("return", &statement.arm, found);
                placed_expr(&statement.expr, found);
            }
            Statement::Call(statement) => placed_args(&statement.call.args, found),
            Statement::Match(statement) => placed_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                for arm in &statement.arms {
                    placed_statements(&arm.statements, found);
                }
            }
            Statement::For(statement) => {
                placed_atom(&statement.of, found);
                placed_statements(&statement.body, found);
            }
            Statement::Try(statement) => {
                placed_statements(&statement.body, found);
                placed_statements(&statement.catch.body, found);
            }
            Statement::Throw(statement) => placed_args(&statement.throw.args, found),
        }
    }
}

/// 受ける側の型で決まる項目（`Requirement.ANALYZER_REQ67`）の、短い書き方を、書いた順に: 入るアームを持つ位置は、
/// `位置 -> union.アーム`（位置は、`val 名前`、`名前 =`、`名前 collect`、`return`、`arg 引数`、`field 項目`、`item`、`??`、
/// `ケース =>`）。並びのリテラルは、`[] 型`。
pub(super) fn placings_in(statements: &[Statement]) -> Vec<String> {
    let mut found = Vec::new();
    placed_statements(statements, &mut found);
    found
}

/// 名前空間 `a` の宣言 `decls` の後ろに書いた、`returns` を返す op `run` の本体 `body` の、受ける側の型で決まる項目。
pub(super) fn placed_run(decls: &str, params: &str, returns: &str, body: &str) -> Vec<String> {
    let content =
        format!("namespace a {{\n{decls}\n  fn run({params}): {returns} {{\n{body}\n  }}\n}}\n");
    placings_in(&body_of(&ir(&content), "a.run"))
}

/// 名前空間 `a` の宣言 `decls` の後ろに書いた op `run` の本体 `body` の、型で決まる項目。
pub(super) fn typed_run(decls: &str, params: &str, body: &str) -> Vec<String> {
    let content =
        format!("namespace a {{\n{decls}\n  fn run({params}): void {{\n{body}\n  }}\n}}\n");
    typings_in(&body_of(&ir(&content), "a.run"))
}
