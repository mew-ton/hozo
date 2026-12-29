//! IR から宣言を取り出す補助。

use super::*;

/// IR の、名前空間 `namespace` の union の宣言（IR の順）。
pub(super) fn unions<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Union> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Union(union) => Some(union),
            _ => None,
        })
        .collect()
}

/// IR の、`name` の union（同じ名前は、先頭）。
pub(super) fn union_named<'a>(program: &'a Program, name: &str) -> &'a Union {
    program
        .namespaces
        .iter()
        .flat_map(|space| &space.decls)
        .find_map(|decl| match decl {
            Decl::Union(union) if union.name == name => Some(union),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no union {name}"))
}

/// IR の、`name` の union の、`members` の `target`。
pub(super) fn member_targets<'a>(program: &'a Program, name: &str) -> Vec<&'a str> {
    union_named(program, name)
        .members
        .iter()
        .map(|member| member.target.as_str())
        .collect()
}

/// IR の、名前空間 `namespace` の宣言の `name`（IR の順）。
pub(super) fn decl_names<'a>(program: &'a Program, namespace: &str) -> Vec<&'a str> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .map(|decl| match decl {
            Decl::Scalar(scalar) => scalar.name.as_str(),
            Decl::Model(model) => model.name.as_str(),
            Decl::Union(union) => union.name.as_str(),
            Decl::State(state) => state.name.as_str(),
            Decl::Exception(exception) => exception.name.as_str(),
            Decl::Classify(classify) => classify.name.as_str(),
            Decl::Ambient(ambient) => ambient.name.as_str(),
            Decl::Read(read) => read.name.as_str(),
            Decl::Effect(effect) => effect.name.as_str(),
            Decl::Op(op) => op.name.as_str(),
            Decl::Decorator(decorator) => decorator.name.as_str(),
        })
        .collect()
}

/// IR の、名前空間 `namespace` のデコレータの宣言（IR の順）。
pub(super) fn decorators<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Decorator> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Decorator(decorator) => Some(decorator),
            _ => None,
        })
        .collect()
}

pub(super) fn typed(types: Vec<Type>) -> ParamType {
    ParamType::Type(TypeParam { types })
}

pub(super) fn by_classify(classify: &str) -> CaseKind {
    CaseKind {
        classify: Some(classify.to_string()),
        subject: None,
    }
}

pub(super) fn by_subject(subject: Type) -> CaseKind {
    CaseKind {
        classify: None,
        subject: Some(subject),
    }
}

/// IR の、名前空間 `namespace` の op の宣言（IR の順）。
pub(super) fn ops<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Op> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Op(op) => Some(op),
            _ => None,
        })
        .collect()
}

pub(super) fn named_read(read: &str) -> ReadRef {
    ReadRef::Named(NamedRead {
        read: read.to_string(),
    })
}

pub(super) fn named_effect(effect: &str) -> EffectRef {
    EffectRef::Named(NamedEffect {
        effect: effect.to_string(),
    })
}

pub(super) fn direct_effect(state: &str, operation: Operation) -> EffectRef {
    EffectRef::Direct(DirectEffect {
        state: state.to_string(),
        operation,
    })
}

/// IR の、名前空間 `namespace` の効果の宣言（IR の順）。
pub(super) fn effects<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Effect> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Effect(effect) => Some(effect),
            _ => None,
        })
        .collect()
}

/// 組み込みの効果の、`target` と `writes`。
pub(super) fn builtin(
    state: &str,
    operation: Operation,
) -> (Option<EffectTarget>, Option<Vec<String>>) {
    let target = EffectTarget::Builtin(BuiltinTarget {
        state: state.to_string(),
        operation,
    });
    (Some(target), Some(vec![state.to_string()]))
}

pub(super) fn transition(of: &str, from: CaseSet, to: CaseSet) -> EffectTarget {
    EffectTarget::Transition(TransitionTarget {
        of: of.to_string(),
        from,
        to,
    })
}

pub(super) fn listed(cases: &[&str]) -> CaseSet {
    CaseSet::Cases(ListedCases {
        cases: cases.iter().map(|case| case.to_string()).collect(),
    })
}

/// IR の、名前空間 `namespace` の read の宣言（IR の順）。
pub(super) fn reads<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Read> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Read(read) => Some(read),
            _ => None,
        })
        .collect()
}

/// IR の、名前空間 `namespace` の `ambient` の値の宣言（IR の順）。
pub(super) fn ambients<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Ambient> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Ambient(ambient) => Some(ambient),
            _ => None,
        })
        .collect()
}

/// IR の、名前空間 `namespace` の state の宣言（IR の順）。
pub(super) fn states<'a>(program: &'a Program, namespace: &str) -> Vec<&'a State> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::State(state) => Some(state),
            _ => None,
        })
        .collect()
}

/// IR の、名前空間 `namespace` の exception の宣言（IR の順）。
pub(super) fn exceptions<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Exception> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Exception(exception) => Some(exception),
            _ => None,
        })
        .collect()
}

/// IR の、名前 `name` の classify の宣言。
pub(super) fn classify_named<'a>(program: &'a Program, name: &str) -> &'a Classify {
    program
        .namespaces
        .iter()
        .flat_map(|space| &space.decls)
        .find_map(|decl| match decl {
            Decl::Classify(classify) if classify.name == name => Some(classify),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no classify {name}"))
}

/// classify のケースごとの、`as` の `state`、`by`、`type`。
pub(super) fn typings(classify: &Classify) -> Vec<Vec<(Option<&str>, NarrowBy, Type)>> {
    classify
        .cases
        .iter()
        .map(|case| {
            case.as_
                .iter()
                .map(|typing| {
                    (
                        typing.state.as_deref(),
                        typing.by.clone(),
                        typing.type_.clone(),
                    )
                })
                .collect()
        })
        .collect()
}
