//! 本体の IR を、比べやすい短い文字列にする補助。

use super::*;

/// 値の、短い書き方。
pub(super) fn said_atom(atom: &Atom) -> String {
    match atom {
        Atom::Name(atom) => format!("name {}", atom.path.join(".")),
        Atom::State(atom) => format!("state {} [{}]", atom.state, atom.path.join(".")),
        Atom::Ambient(atom) => format!("ambient {} [{}]", atom.ambient, atom.path.join(".")),
        Atom::Caught(atom) => format!(
            "caught {} [{}] of [{}]",
            atom.name,
            atom.path.join("."),
            atom.exceptions.join(", ")
        ),
        Atom::Literal(atom) => told(&ArgValue::Literal(LiteralValue {
            literal: atom.literal.clone(),
        })),
        Atom::None(_) => "none".to_string(),
        Atom::Record(atom) => {
            let fields = atom
                .fields
                .iter()
                .map(|field| format!("{}: {}", field.name, said_atom(&field.value)));
            format!("{{{}}}", fields.collect::<Vec<_>>().join(", "))
        }
        Atom::List(atom) => {
            let items = atom.items.iter().map(|item| said_atom(&item.value));
            format!("[{}]", items.collect::<Vec<_>>().join(", "))
        }
        Atom::Coalesce(atom) => {
            format!(
                "({} ?? {})",
                said_atom(&atom.value),
                said_atom(&atom.fallback)
            )
        }
    }
}

pub(super) fn said_args(args: &[CallArg]) -> String {
    let args = args
        .iter()
        .map(|arg| format!("{}: {}", arg.param, said_atom(&arg.value)));
    args.collect::<Vec<_>>().join(", ")
}

/// 呼び出しの、短い書き方。
pub(super) fn said_call(call: &Call) -> String {
    assert_eq!(call.bound, Vec::new());
    let callee = match &call.callee {
        Callee::Op(callee) => format!("op {}", callee.op),
        Callee::Read(callee) => format!("read {}", callee.read),
        Callee::Effect(callee) => match &callee.effect {
            EffectRef::Named(effect) => format!("effect {}", effect.effect),
            EffectRef::Direct(effect) => format!("{:?} {}", effect.operation, effect.state),
        },
        Callee::Proceed(_) => "proceed".to_string(),
    };
    format!("{callee}({})", said_args(&call.args))
}

pub(super) fn said_throw(throw: &ThrowBody) -> String {
    let caught = match &throw.caught {
        Some(caught) => format!(" caught {caught}"),
        None => String::new(),
    };
    format!(
        "throw {:?}{caught}({})",
        throw.exception,
        said_args(&throw.args)
    )
}

/// `match` の、短い書き方。
pub(super) fn said_match(found: &Match) -> String {
    let subject = match &found.subject {
        MatchSubject::Value(subject) => said_atom(&subject.atom),
        MatchSubject::Classify(_) => "owned".to_string(),
        MatchSubject::Caught(subject) => format!("caught {}", subject.name),
    };
    let arms = found.arms.iter().map(|arm| {
        let body = match &arm.body {
            ArmBody::Call(body) => said_call(&body.call),
            ArmBody::Atom(body) => said_atom(&body.atom),
            ArmBody::None(_) => "none body".to_string(),
            ArmBody::Throw(body) => said_throw(body),
            ArmBody::Block(body) => {
                let value = match &body.value {
                    Some(value) => format!(" value {}", said_expr(value)),
                    None => String::new(),
                };
                let never = if body.never { " never" } else { "" };
                format!(
                    "block{never} {{ {} }}{value}",
                    said(&body.statements).join("; ")
                )
            }
        };
        let else_ = if arm.else_ { "else " } else { "" };
        format!("{else_}{} => {body}", arm.cases.join(", "))
    });
    format!(
        "match {subject} by {} {{ {} }}",
        found.classify,
        arms.collect::<Vec<_>>().join(" | ")
    )
}

pub(super) fn said_expr(expr: &Expr) -> String {
    match expr {
        Expr::Call(expr) => said_call(&expr.call),
        Expr::Match(expr) => said_match(&expr.match_),
        Expr::Atom(expr) => said_atom(&expr.atom),
    }
}

/// 文の、短い書き方。位置と、`Requirement.ANALYZER_REQ66`、`Requirement.ANALYZER_REQ67` の項目は、入らない。`Call.bound` が、
/// 空であることを、確かめる。
pub(super) fn said(statements: &[Statement]) -> Vec<String> {
    let each = |statement: &Statement| match statement {
        Statement::Val(found) => {
            let expr = match &found.expr {
                Some(expr) => format!(" = {}", said_expr(expr)),
                None => String::new(),
            };
            let collected = if found.collected { " collected" } else { "" };
            format!("val {}{expr}{collected}", found.name)
        }
        Statement::Assign(found) => {
            format!("{} = {}", found.name, said_expr(&found.expr))
        }
        Statement::Collect(found) => {
            format!("{} collect {}", found.name, said_expr(&found.expr))
        }
        Statement::Return(found) => {
            format!("return {}", said_expr(&found.expr))
        }
        Statement::Call(found) => said_call(&found.call),
        Statement::Match(found) => said_match(&found.match_),
        Statement::Disjoint(found) => {
            let arms = found.arms.iter().map(|arm| {
                let block = if arm.block { "block " } else { "" };
                format!("{block}{{ {} }}", said(&arm.statements).join("; "))
            });
            format!("disjoint {}", arms.collect::<Vec<_>>().join(" | "))
        }
        Statement::For(found) => {
            let disjoint = if found.disjoint { "disjoint " } else { "" };
            format!(
                "{disjoint}for {} of {} {{ {} }}",
                found.var,
                said_atom(&found.of),
                said(&found.body).join("; ")
            )
        }
        Statement::Try(found) => {
            let never = if found.catch.never { " never" } else { "" };
            format!(
                "try {{ {} }} catch {}{never} {{ {} }}",
                said(&found.body).join("; "),
                found.catch.name,
                said(&found.catch.body).join("; ")
            )
        }
        Statement::Throw(found) => said_throw(&found.throw),
    };
    statements.iter().map(each).collect()
}

/// 型の、短い書き方。
pub(super) fn type_said(type_: &Type) -> String {
    match type_ {
        Type::Core(type_) => format!("{:?}", type_.name).to_lowercase(),
        Type::Ref(type_) => type_.target.clone(),
        Type::Optional(type_) => format!("{}?", type_said(&type_.of)),
        Type::Array(type_) => format!("{}[]", type_said(&type_.of)),
        Type::Case(type_) => format!(
            "({} on {}[{}])",
            type_said(&type_.of),
            type_.classify,
            type_.cases.join(",")
        ),
        Type::Literal(type_) => told(&ArgValue::Literal(LiteralValue {
            literal: type_.literal.clone(),
        })),
        Type::Never(_) => "never".to_string(),
    }
}

/// 値の中の `??` の型を、書いた順に。
pub(super) fn coalesced(atom: &Atom, found: &mut Vec<String>) {
    match atom {
        Atom::Coalesce(atom) => {
            found.push(format!("?? {}", type_said(&atom.type_)));
            coalesced(&atom.value, found);
            coalesced(&atom.fallback, found);
        }
        Atom::Record(atom) => atom
            .fields
            .iter()
            .for_each(|field| coalesced(&field.value, found)),
        Atom::List(atom) => atom
            .items
            .iter()
            .for_each(|item| coalesced(&item.value, found)),
        _ => {}
    }
}

pub(super) fn typed_call(call: &Call, found: &mut Vec<String>) {
    call.args
        .iter()
        .for_each(|arg| coalesced(&arg.value, found));
}

pub(super) fn typed_match(matched: &Match, found: &mut Vec<String>) {
    if let MatchSubject::Value(subject) = &matched.subject {
        coalesced(&subject.atom, found);
    }
    for arm in &matched.arms {
        let narrowed = arm.narrowed.iter().map(|narrowing| match &narrowing.state {
            Some(state) => format!("{state}: {}", type_said(&narrowing.type_)),
            None => type_said(&narrowing.type_),
        });
        let narrowed: Vec<String> = narrowed.collect();
        found.push(
            format!("{} => {}", arm.cases.join(","), narrowed.join(", "))
                .trim_end()
                .to_string(),
        );
        match &arm.body {
            ArmBody::Call(body) => typed_call(&body.call, found),
            ArmBody::Atom(body) => coalesced(&body.atom, found),
            ArmBody::None(_) => {}
            ArmBody::Throw(body) => body
                .args
                .iter()
                .for_each(|arg| coalesced(&arg.value, found)),
            ArmBody::Block(body) => {
                typed_statements(&body.statements, found);
                if let Some(value) = &body.value {
                    typed_expr(value, found);
                }
            }
        }
    }
}

pub(super) fn typed_expr(expr: &Expr, found: &mut Vec<String>) {
    match expr {
        Expr::Call(expr) => typed_call(&expr.call, found),
        Expr::Match(expr) => typed_match(&expr.match_, found),
        Expr::Atom(expr) => coalesced(&expr.atom, found),
    }
}

pub(super) fn typed_statements(statements: &[Statement], found: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                found.push(match &statement.type_ {
                    Some(type_) => format!("val {}: {}", statement.name, type_said(type_)),
                    None => format!("val {}", statement.name),
                });
                if let Some(expr) = &statement.expr {
                    typed_expr(expr, found);
                }
            }
            Statement::Assign(statement) => typed_expr(&statement.expr, found),
            Statement::Collect(statement) => typed_expr(&statement.expr, found),
            Statement::Return(statement) => typed_expr(&statement.expr, found),
            Statement::Call(statement) => typed_call(&statement.call, found),
            Statement::Match(statement) => typed_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                statement
                    .arms
                    .iter()
                    .for_each(|arm| typed_statements(&arm.statements, found));
            }
            Statement::For(statement) => {
                found.push(format!(
                    "for {}: {}",
                    statement.var,
                    type_said(&statement.var_type)
                ));
                coalesced(&statement.of, found);
                typed_statements(&statement.body, found);
            }
            Statement::Try(statement) => {
                typed_statements(&statement.body, found);
                typed_statements(&statement.catch.body, found);
            }
            Statement::Throw(statement) => {
                statement
                    .throw
                    .args
                    .iter()
                    .for_each(|arg| coalesced(&arg.value, found));
            }
        }
    }
}

/// 型で決まる項目（`Requirement.ANALYZER_REQ66`）の、短い書き方を、書いた順に: `val 名前: 型`（型を持たなければ、`val 名前`）、
/// `for 変数: 型`、`?? 型`、`ケース => アームの narrowed`。
pub(super) fn typings_in(statements: &[Statement]) -> Vec<String> {
    let mut found = Vec::new();
    typed_statements(statements, &mut found);
    found
}

/// 入るアームの、短い書き方。
pub(super) fn arm_said(at: &str, arm: &Option<ArmRef>, found: &mut Vec<String>) {
    if let Some(arm) = arm {
        found.push(format!("{at} -> {}.{}", arm.union, arm.arm));
    }
}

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
