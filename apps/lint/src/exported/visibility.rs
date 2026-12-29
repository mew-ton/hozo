use super::*;

/// 宣言に `export` があるか。`export` を書けない種類の宣言は、`None`。
pub(super) fn exported(decl: &Decl) -> Option<bool> {
    match decl {
        Decl::Op(x) => Some(x.exported),
        Decl::Model(x) => Some(x.exported),
        Decl::Scalar(x) => Some(x.exported),
        Decl::Union(x) => Some(x.exported),
        Decl::Exception(x) => Some(x.exported),
        Decl::Classify(x) => Some(x.exported),
        Decl::Decorator(x) => Some(x.exported),
        Decl::Ambient(x) => Some(x.exported),
        _ => None,
    }
}

/// IR で、`unit` より前にある `export` の宣言のどれかが、FQN `name` の宣言を見せるか。
pub(super) fn shown_before(program: &Program, unit: &Decl, name: &str) -> bool {
    program
        .namespaces
        .iter()
        .flat_map(|namespace| &namespace.decls)
        .take_while(|decl| *decl != unit)
        .filter(|decl| exported(decl) == Some(true))
        .any(|decl| {
            shown(program, decl)
                .found
                .iter()
                .any(|(found, _)| found == name)
        })
}

/// 宣言一つが見せる宣言: FQN と、見せ方。見つけた順で、同じ FQN は、最初の見せ方だけ。
pub(super) struct Shown<'a> {
    pub(super) program: &'a Program,
    pub(super) found: Vec<(String, String)>,
}

/// `export` の宣言 `decl` が見せる宣言。
#[allow(clippy::too_many_lines)]
pub(super) fn shown<'a>(program: &'a Program, decl: &Decl) -> Shown<'a> {
    let mut shown = Shown {
        program,
        found: Vec::new(),
    };
    match decl {
        Decl::Op(op) => {
            for param in &op.params {
                shown.type_(&param.type_, "引数の型");
            }
            if let Some(returns) = &op.returns {
                shown.type_(returns, "戻り値の型");
            }
            for exception in &op.signature.exceptions {
                shown.add(exception, "例外");
            }
            for application in &op.decorators {
                let Some(decorator) = find::decorator(program, &application.decorator) else {
                    continue;
                };
                for clause in &decorator.outer_throws {
                    for exception in &clause.exceptions {
                        for name in find::substituted(exception, &application.args) {
                            shown.add(name, "外から見た例外");
                        }
                    }
                }
            }
            shown.effects(&op.signature.effects);
            for state in &op.signature.reads {
                shown.state(state, &format!("読む状態 {state} の型"));
            }
        }
        Decl::Model(model) => {
            for field in &model.fields {
                shown.type_(&field.type_, &format!("フィールド {} の型", field.name));
            }
            if let Some(index) = &model.index {
                shown.type_(&index.key, "インデックスのキーの型");
                shown.type_(&index.value, "インデックスの値の型");
            }
            if let Some(extends) = &model.extends {
                shown.add(&extends.base, "元の model");
            }
        }
        Decl::Scalar(scalar) => {
            if let Some(base) = &scalar.base {
                shown.type_(base, "元の型");
            }
        }
        Decl::Union(union) => {
            for arm in &union.arms {
                shown.type_(&arm.type_, &format!("アーム {} の型", arm.name));
            }
            for member in &union.members {
                shown.add(&member.target, "要素");
            }
        }
        Decl::Exception(exception) => {
            for param in &exception.params {
                shown.type_(&param.type_, &format!("引数 {} の型", param.name));
            }
            if let Some(shape) = &exception.shape {
                shown.reference(shape, "形の型");
            }
            shown.body(exception.body.as_ref());
        }
        Decl::Classify(classify) => {
            match &classify.subject {
                ClassifySubject::Type(subject) => shown.type_(&subject.type_, "対象の型"),
                ClassifySubject::Op(subject) => shown.add(&subject.op, "対象の op"),
                ClassifySubject::States(subject) => {
                    for state in &subject.states {
                        shown.state(state, &format!("対象の状態 {state} の型"));
                    }
                }
                ClassifySubject::Exception(_) => {}
            }
            for case in &classify.cases {
                for typing in &case.as_ {
                    shown.type_(&typing.type_, &format!("ケース {} の as の型", case.name));
                }
                for exception in case.exceptions.iter().flatten() {
                    shown.add(exception, &format!("ケース {} の例外", case.name));
                }
            }
        }
        Decl::Decorator(decorator) => {
            for param in &decorator.params {
                match &param.type_ {
                    ParamType::Type(typed) => {
                        for type_ in &typed.types {
                            shown.type_(type_, &format!("引数 {} の型", param.name));
                        }
                    }
                    ParamType::Any(any) => {
                        if let Some(case) = &any.case {
                            shown.case(case, &format!("引数 {} の case of ", param.name));
                        }
                    }
                }
            }
            for case in &decorator.case_targets {
                shown.case(case, "付ける先の case of ");
            }
            for clause in decorator.throws.iter().chain(&decorator.outer_throws) {
                for exception in &clause.exceptions {
                    shown.add(exception, "throws の例外");
                }
            }
            for clause in &decorator.catches {
                for exception in &clause.exceptions {
                    shown.add(exception, "catches の例外");
                }
            }
            shown.effects(&decorator.effects);
            for read in &decorator.reads {
                match read {
                    ReadRef::Named(named) => shown.read(&named.read),
                    ReadRef::Direct(direct) => {
                        shown.state(&direct.state, &format!("読む状態 {} の型", direct.state));
                    }
                }
            }
            shown.body(decorator.body.as_ref());
            if let Some(alias) = &decorator.alias {
                shown.add(&alias.target, "別名が指すデコレータ");
            }
        }
        Decl::Ambient(ambient) => shown.type_(&ambient.type_, "型"),
        Decl::State(_) | Decl::Effect(_) | Decl::Read(_) => {}
    }
    shown
}
