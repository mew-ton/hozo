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
