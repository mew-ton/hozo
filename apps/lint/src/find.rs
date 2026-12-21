//! IR の宣言の引き方。

use hozo_ir::generated::{
    Application, Decl, Decorator, Effect, Model, Op, Operation, Program, Read, Span, State,
};

/// 宣言の FQN。
pub(crate) fn name(decl: &Decl) -> &str {
    match decl {
        Decl::Model(x) => &x.name,
        Decl::Scalar(x) => &x.name,
        Decl::Union(x) => &x.name,
        Decl::State(x) => &x.name,
        Decl::Exception(x) => &x.name,
        Decl::Effect(x) => &x.name,
        Decl::Read(x) => &x.name,
        Decl::Classify(x) => &x.name,
        Decl::Decorator(x) => &x.name,
        Decl::Op(x) => &x.name,
        Decl::Ambient(x) => &x.name,
    }
}

/// 宣言の位置。
pub(crate) fn span(decl: &Decl) -> &Span {
    match decl {
        Decl::Model(x) => &x.span,
        Decl::Scalar(x) => &x.span,
        Decl::Union(x) => &x.span,
        Decl::State(x) => &x.span,
        Decl::Exception(x) => &x.span,
        Decl::Effect(x) => &x.span,
        Decl::Read(x) => &x.span,
        Decl::Classify(x) => &x.span,
        Decl::Decorator(x) => &x.span,
        Decl::Op(x) => &x.span,
        Decl::Ambient(x) => &x.span,
    }
}

/// 宣言の種類の、書くときの語。
pub(crate) fn kind(decl: &Decl) -> &'static str {
    match decl {
        Decl::Model(_) => "model",
        Decl::Scalar(_) => "scalar",
        Decl::Union(_) => "union",
        Decl::State(_) => "state",
        Decl::Exception(_) => "exception",
        Decl::Effect(_) => "effect",
        Decl::Read(_) => "read",
        Decl::Classify(_) => "classify",
        Decl::Decorator(_) => "decorator",
        Decl::Op(_) => "op",
        Decl::Ambient(_) => "ambient",
    }
}

/// 語彙のファイルに書いた宣言か。
pub(crate) fn vocabulary(decl: &Decl) -> bool {
    span(decl).file.starts_with("hozo:")
}

/// 適用の並び一つ: 付けた先の呼び名と、その先に付けた適用。
pub(crate) struct Site<'a> {
    pub what: String,
    pub applications: &'a [Application],
}

/// 宣言と、その中の、デコレータを付けられる所（フィールド、引数、ケース）の、適用の並び。
pub(crate) fn sites(decl: &Decl) -> Vec<Site<'_>> {
    let mut sites = vec![Site {
        what: format!("{} {}", kind(decl), name(decl)),
        applications: match decl {
            Decl::Model(x) => &x.decorators,
            Decl::Scalar(x) => &x.decorators,
            Decl::Union(x) => &x.decorators,
            Decl::State(x) => &x.decorators,
            Decl::Exception(x) => &x.decorators,
            Decl::Effect(x) => &x.decorators,
            Decl::Read(x) => &x.decorators,
            Decl::Classify(x) => &x.decorators,
            Decl::Decorator(x) => &x.decorators,
            Decl::Op(x) => &x.decorators,
            Decl::Ambient(x) => &x.decorators,
        },
    }];
    let params = match decl {
        Decl::Op(x) => x.params.as_slice(),
        Decl::Effect(x) => x.params.as_slice(),
        Decl::Read(x) => x.params.as_slice(),
        Decl::Exception(x) => x.params.as_slice(),
        _ => &[],
    };
    for param in params {
        sites.push(Site {
            what: format!("引数 {}", param.name),
            applications: &param.decorators,
        });
    }
    if let Decl::Model(model) = decl {
        for field in &model.fields {
            sites.push(Site {
                what: format!("フィールド {}", field.name),
                applications: &field.decorators,
            });
        }
    }
    if let Decl::Classify(classify) = decl {
        for case in &classify.cases {
            sites.push(Site {
                what: format!("ケース {}", case.name),
                applications: &case.decorators,
            });
        }
    }
    sites
}

/// FQN `name` の宣言のうち、IR で最初のものと、それを持つ名前空間の名前。
pub(crate) fn placed<'a>(program: &'a Program, name: &str) -> Option<(&'a str, &'a Decl)> {
    program.namespaces.iter().find_map(|namespace| {
        let decl = namespace
            .decls
            .iter()
            .find(|decl| self::name(decl) == name)?;
        Some((namespace.name.as_str(), decl))
    })
}

/// FQN `name` の宣言のうち、IR で最初のもの。
pub(crate) fn decl<'a>(program: &'a Program, name: &str) -> Option<&'a Decl> {
    placed(program, name).map(|(_, decl)| decl)
}

pub(crate) fn op<'a>(program: &'a Program, name: &str) -> Option<&'a Op> {
    match decl(program, name)? {
        Decl::Op(op) => Some(op),
        _ => None,
    }
}

pub(crate) fn effect<'a>(program: &'a Program, name: &str) -> Option<&'a Effect> {
    match decl(program, name)? {
        Decl::Effect(effect) => Some(effect),
        _ => None,
    }
}

pub(crate) fn read<'a>(program: &'a Program, name: &str) -> Option<&'a Read> {
    match decl(program, name)? {
        Decl::Read(read) => Some(read),
        _ => None,
    }
}

pub(crate) fn state<'a>(program: &'a Program, name: &str) -> Option<&'a State> {
    match decl(program, name)? {
        Decl::State(state) => Some(state),
        _ => None,
    }
}

pub(crate) fn model<'a>(program: &'a Program, name: &str) -> Option<&'a Model> {
    match decl(program, name)? {
        Decl::Model(model) => Some(model),
        _ => None,
    }
}

pub(crate) fn decorator<'a>(program: &'a Program, name: &str) -> Option<&'a Decorator> {
    match decl(program, name)? {
        Decl::Decorator(decorator) => Some(decorator),
        _ => None,
    }
}

/// 操作の、書くときの語。
pub(crate) fn operation(operation: &Operation) -> &'static str {
    match operation {
        Operation::Post => "post",
        Operation::Put => "put",
        Operation::Delete => "delete",
    }
}
