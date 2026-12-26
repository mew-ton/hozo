//! 仕様に付いた語彙から、送る相手を選ぶ。

use std::collections::BTreeSet;

use hozo_ir::generated::{Application, Decl, Program};

use crate::generated::Plugin;

pub(crate) fn readers(program: &Program, plugins: &[Plugin]) -> Vec<Plugin> {
    let used = used(program);
    let mut readers: Vec<Plugin> = plugins
        .iter()
        .filter(|plugin| {
            let mut namespaces = plugin.namespaces.iter();
            namespaces.any(|each| used.contains(each.as_str()))
        })
        .cloned()
        .collect();
    readers.sort_by(|a, b| a.name.cmp(&b.name));
    readers
}

/// 宣言、フィールド、ケースに付いたデコレータの名前空間。
fn used(program: &Program) -> BTreeSet<&str> {
    let decls = program.namespaces.iter().flat_map(|each| &each.decls);
    decls
        .flat_map(applications)
        .filter_map(|each| each.decorator.rsplit_once('.'))
        .map(|(namespace, _)| namespace)
        .collect()
}

fn applications(decl: &Decl) -> Vec<&Application> {
    let on: &[Application] = match decl {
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
    };
    let mut all: Vec<&Application> = on.iter().collect();
    match decl {
        Decl::Model(x) => all.extend(x.fields.iter().flat_map(|each| &each.decorators)),
        Decl::Classify(x) => all.extend(x.cases.iter().flat_map(|each| &each.decorators)),
        _ => {}
    }
    all
}
