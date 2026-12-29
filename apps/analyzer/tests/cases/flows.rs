//! 本体の IR から、呼び出し、bind、reads、効果、署名を取り出す補助。

use super::*;

pub(super) fn calls_of_expr<'a>(expr: &'a Expr, found: &mut Vec<&'a Call>) {
    match expr {
        Expr::Call(expr) => found.push(&expr.call),
        Expr::Match(expr) => calls_of_match(&expr.match_, found),
        Expr::Atom(_) => {}
    }
}

pub(super) fn calls_of_match<'a>(matched: &'a Match, found: &mut Vec<&'a Call>) {
    for arm in &matched.arms {
        match &arm.body {
            ArmBody::Call(body) => found.push(&body.call),
            ArmBody::Block(body) => {
                calls_of(&body.statements, found);
                if let Some(value) = &body.value {
                    calls_of_expr(value, found);
                }
            }
            ArmBody::Atom(_) | ArmBody::None(_) | ArmBody::Throw(_) => {}
        }
    }
}

/// 文の中の呼び出しを、書いた順に。
pub(super) fn calls_of<'a>(statements: &'a [Statement], found: &mut Vec<&'a Call>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                if let Some(expr) = &statement.expr {
                    calls_of_expr(expr, found);
                }
            }
            Statement::Assign(statement) => calls_of_expr(&statement.expr, found),
            Statement::Collect(statement) => calls_of_expr(&statement.expr, found),
            Statement::Return(statement) => calls_of_expr(&statement.expr, found),
            Statement::Call(statement) => found.push(&statement.call),
            Statement::Match(statement) => calls_of_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                for arm in &statement.arms {
                    calls_of(&arm.statements, found);
                }
            }
            Statement::For(statement) => calls_of(&statement.body, found),
            Statement::Try(statement) => {
                calls_of(&statement.body, found);
                calls_of(&statement.catch.body, found);
            }
            Statement::Throw(_) => {}
        }
    }
}

/// `bind` が埋める位置（`Requirement.ANALYZER_REQ69`）の、短い書き方を、呼び出しごとに、書いた順に:
/// `位置 <- state` を、`, ` でつないだもの。位置は、`path` を `.` でつないだもの。
pub(super) fn bounds_in(statements: &[Statement]) -> Vec<String> {
    let mut calls = Vec::new();
    calls_of(statements, &mut calls);
    let said = |call: &&Call| {
        let bound = call
            .bound
            .iter()
            .map(|bound| format!("{} <- {}", bound.path.join("."), bound.state));
        bound.collect::<Vec<_>>().join(", ")
    };
    calls.iter().map(said).collect()
}

/// 名前空間 `space` の op `name` の本体の、`bind` が埋める位置。
pub(super) fn bound_of(program: &Program, space: &str, name: &str) -> Vec<String> {
    let found = ops(program, space).into_iter().find(|op| op.name == name);
    let body = found.and_then(|op| op.body.as_ref()).expect("a body");
    bounds_in(&body.statements)
}

/// 名前空間 `space` の op `name` の、`signature.reads`（`Requirement.ANALYZER_REQ70`）。同じ名前の宣言は、書いた順に、どれも。
pub(super) fn reads_of(program: &Program, space: &str, name: &str) -> Vec<Vec<String>> {
    let found = ops(program, space).into_iter().filter(|op| op.name == name);
    found.map(|op| op.signature.reads.clone()).collect()
}

/// op の `signature` を、`own` に置き換えた IR。`signature` を読む道具に渡して、`own` を読む。
pub(super) fn at_own(program: &Program) -> Program {
    let mut found = program.clone();
    let decls = found
        .namespaces
        .iter_mut()
        .flat_map(|space| &mut space.decls);
    for decl in decls {
        if let Decl::Op(op) = decl {
            op.signature = op.own.clone();
        }
    }
    found
}

/// 名前空間 `space` の op `name` の、`inferred` の `effects`（効果の宣言の名前か、`state.操作`）と、`reads`。
/// 同じ名前の宣言は、書いた順に、どれも。
pub(super) fn inferred_of(
    program: &Program,
    space: &str,
    name: &str,
) -> Vec<(Vec<String>, Vec<String>)> {
    let effect = |effect: &EffectRef| match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    };
    let found = ops(program, space).into_iter().filter(|op| op.name == name);
    found
        .map(|op| {
            let effects = op.inferred.effects.iter().map(effect).collect();
            (effects, op.inferred.reads.clone())
        })
        .collect()
}

/// 名前空間 `space` の op `name` の、`signature` の `exceptions`、`effects`（効果の宣言の名前か、`state.操作`）、`pure`。
/// 同じ名前の宣言は、書いた順に、どれも。
pub(super) fn signed_of(
    program: &Program,
    space: &str,
    name: &str,
) -> Vec<(Vec<String>, Vec<String>, bool)> {
    let effect = |effect: &EffectRef| match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    };
    let found = ops(program, space).into_iter().filter(|op| op.name == name);
    found
        .map(|op| {
            let signature = &op.signature;
            let effects = signature.effects.iter().map(effect).collect();
            (signature.exceptions.clone(), effects, signature.pure)
        })
        .collect()
}

/// 名前空間 `space` の op `name` の、`signature` の `relations`（`例外/効果=状態`）と、`successEffects`（`効果=状態`）。
/// 効果は、効果の宣言の名前か、`state.操作`。同じ名前の宣言は、書いた順に、どれも。
pub(super) fn states_of(program: &Program, space: &str, name: &str) -> Vec<(String, String)> {
    let effect = |effect: &EffectRef| match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    };
    let state = |state: &EffectState| match state {
        EffectState::Kept => "kept",
        EffectState::Prevented => "prevented",
        EffectState::Unknown => "unknown",
    };
    let found: Vec<&Op> = ops(program, space)
        .into_iter()
        .filter(|op| op.name == name)
        .collect();
    found
        .into_iter()
        .map(|op| {
            let signature = &op.signature;
            let relations: Vec<String> = signature
                .relations
                .iter()
                .map(|relation| {
                    format!(
                        "{}/{}={}",
                        relation.exception,
                        effect(&relation.effect),
                        state(&relation.state)
                    )
                })
                .collect();
            let success: Vec<String> = signature
                .success_effects
                .iter()
                .map(|success| format!("{}={}", effect(&success.effect), state(&success.state)))
                .collect();
            (relations.join(" "), success.join(" "))
        })
        .collect()
}
