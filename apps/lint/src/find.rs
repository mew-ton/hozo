//! IR の宣言の引き方。

use hozo_ir::generated::{
    Application, Arg, ArgValue, Decl, Decorator, DecoratorTarget, Effect, EffectRef, Model, Op,
    Operation, Program, Read, Span, State,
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
    if let Decl::Op(op) = decl {
        if let Some(body) = &op.body {
            collect_call_sites(&body.statements, &mut sites);
        }
    }
    if let Decl::Decorator(dec) = decl {
        if let Some(body) = &dec.body {
            collect_call_sites(&body.statements, &mut sites);
        }
    }
    sites
}

fn collect_call_sites<'a>(
    statements: &'a [hozo_ir::generated::Statement],
    sites: &mut Vec<Site<'a>>,
) {
    use hozo_ir::generated::{ArmBody, Expr, Statement};
    fn in_expr<'a>(expr: &'a Expr, sites: &mut Vec<Site<'a>>) {
        match expr {
            Expr::Call(call) => sites.push(Site {
                what: "呼び出し".to_string(),
                applications: &call.call.decorators,
            }),
            Expr::Match(matched) => {
                for arm in &matched.match_.arms {
                    match &arm.body {
                        ArmBody::Call(call) => sites.push(Site {
                            what: "呼び出し".to_string(),
                            applications: &call.call.decorators,
                        }),
                        ArmBody::Block(block) => {
                            collect_call_sites(&block.statements, sites);
                            if let Some(value) = &block.value {
                                in_expr(value, sites);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Expr::Atom(_) => {}
        }
    }
    for statement in statements {
        match statement {
            Statement::Call(call) => sites.push(Site {
                what: "呼び出し".to_string(),
                applications: &call.call.decorators,
            }),
            Statement::Val(val) => {
                if let Some(expr) = &val.expr {
                    in_expr(expr, sites);
                }
            }
            Statement::Assign(assign) => in_expr(&assign.expr, sites),
            Statement::Collect(collect) => in_expr(&collect.expr, sites),
            Statement::Return(ret) => in_expr(&ret.expr, sites),
            Statement::Match(matched) => {
                for arm in &matched.match_.arms {
                    match &arm.body {
                        ArmBody::Call(call) => sites.push(Site {
                            what: "呼び出し".to_string(),
                            applications: &call.call.decorators,
                        }),
                        ArmBody::Block(block) => {
                            collect_call_sites(&block.statements, sites);
                            if let Some(value) = &block.value {
                                in_expr(value, sites);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Statement::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    collect_call_sites(&arm.statements, sites);
                }
            }
            Statement::For(looped) => collect_call_sites(&looped.body, sites),
            Statement::Try(tried) => {
                collect_call_sites(&tried.body, sites);
                collect_call_sites(&tried.catch.body, sites);
            }
            Statement::Throw(_) => {}
        }
    }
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

/// IR 生成が、指す宣言の決まらない名前の代わりに置く名前か。
pub(crate) fn missing(name: &str) -> bool {
    name.starts_with("$missing:")
}

/// 効果の、書くときの綴り。
pub(crate) fn effect_text(effect: &EffectRef) -> String {
    match effect {
        EffectRef::Named(named) => named.effect.clone(),
        EffectRef::Direct(direct) => {
            format!("{}.{}", direct.state, operation(&direct.operation))
        }
    }
}

/// デコレータの節に書いた名前 `name` が指す宣言: 引数の名前（`$param:` で始まる）なら、適用が、その引数に渡した名前。
pub(crate) fn substituted<'a>(name: &'a str, args: &'a [Arg]) -> Vec<&'a str> {
    let Some(param) = name.strip_prefix("$param:") else {
        return vec![name];
    };
    args.iter()
        .filter(|arg| arg.param == param)
        .flat_map(|arg| targets(&arg.value))
        .collect()
}

/// 引数の値が指す宣言の FQN。
pub(crate) fn targets(value: &ArgValue) -> Vec<&str> {
    match value {
        ArgValue::Ref(value) => vec![value.target.as_str()],
        ArgValue::Refs(value) => value.targets.iter().map(String::as_str).collect(),
        ArgValue::List(value) => value.items.iter().flat_map(targets).collect(),
        ArgValue::Literal(_) | ArgValue::Variant(_) | ArgValue::Case(_) => Vec::new(),
    }
}

/// op に付けた適用 `application` の、運ぶ宣言: 別名を経た適用は、名前の最初の宣言。ほかは、op に付けられる宣言。
pub(crate) fn carrier<'a>(
    program: &'a Program,
    application: &Application,
) -> Option<&'a Decorator> {
    let decls = program.namespaces.iter().flat_map(|each| &each.decls);
    let mut same = decls.filter_map(|decl| match decl {
        Decl::Decorator(decl) if decl.name == application.decorator => Some(decl),
        _ => None,
    });
    match application.via {
        Some(_) => same.next(),
        None => same.find(|decl| decl.targets.contains(&DecoratorTarget::Op)),
    }
}
