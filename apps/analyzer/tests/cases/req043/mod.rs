//! `Requirement.ANALYZER_REQ43` のケース。

mod part1;
mod part2;

use super::*;

fn missing() -> Type {
    ref_type(MISSING_TYPE)
}

fn m() -> Type {
    ref_type("a.M")
}

fn states(names: &[&str]) -> ClassifySubject {
    ClassifySubject::States(StatesSubject {
        states: names.iter().map(|name| name.to_string()).collect(),
    })
}

fn op(name: &str, type_: Type) -> ClassifySubject {
    ClassifySubject::Op(OpSubject {
        op: name.to_string(),
        type_,
    })
}

fn of_type(type_: Type) -> ClassifySubject {
    ClassifySubject::Type(TypeSubject { type_ })
}

fn page() -> Type {
    ref_type("a.Page")
}

fn string() -> Type {
    core_type(CoreName::String)
}

fn flag(value: bool) -> Type {
    literal_type(Literal::Boolean(BooleanLiteral { value }))
}

pub(super) fn analyzer_req43(t: &mut Suite) {
    part1::cases(t);
    part2::cases(t);
}
