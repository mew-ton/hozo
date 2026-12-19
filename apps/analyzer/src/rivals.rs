//! 宣言内で宣言する名前の衝突検出（ANALYZER_REQ20）。

use std::collections::{HashMap, HashSet};

use crate::ambient::hozo::analyzer::{ArmType, DecoratorDecl, Member, Tree};
use crate::generated::Token;
use crate::table::folded;

#[derive(Default)]
struct Names<'a>(HashMap<String, HashSet<&'a str>>);

impl<'a> Names<'a> {
    fn add(&mut self, name: &'a Token) {
        self.0
            .entry(folded(&name.text))
            .or_default()
            .insert(&name.text);
    }

    fn other(&self, folded: &str, text: &str) -> bool {
        self.0
            .get(folded)
            .is_some_and(|texts| texts.iter().any(|other| *other != text))
    }
}

pub(crate) fn clashing(tree: &Tree) -> Vec<&Token> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(model) => fields(&model.members, &mut found),
        Tree::Union(union) => {
            let mut arms = Names::default();
            for member in &union.members {
                let Some(typed) = &member.type_ else {
                    continue;
                };
                distinct(&member.name, &mut arms, &mut found);
                if let ArmType::Inline(inline) = typed {
                    fields(&inline.members, &mut found);
                }
            }
        }
        Tree::Classify(classify) => {
            let mut cases = Names::default();
            for case in &classify.cases {
                distinct(&case.name, &mut cases, &mut found);
            }
        }
        Tree::Op(op) => each_after(
            op.params.iter().map(|p| &p.name),
            &Names::default(),
            &mut found,
        ),
        Tree::Read(read) => {
            each_after(
                read.params.iter().map(|p| &p.name),
                &Names::default(),
                &mut found,
            );
        }
        Tree::Effect(effect) => {
            each_after(
                effect.params.iter().map(|p| &p.name),
                &Names::default(),
                &mut found,
            );
        }
        Tree::Exception(exception) => {
            let params = exception.params.iter().map(|p| &p.name);
            each_after(params, &Names::default(), &mut found);
        }
        Tree::Decorator(DecoratorDecl::Fn(decorator)) => {
            let mut wrapped = Names::default();
            if let Some(name) = &decorator.wrapped {
                wrapped.add(name);
            }
            let params = decorator.params.iter().chain(&decorator.rest);
            each_after(params.map(|p| &p.name), &wrapped, &mut found);
        }
        Tree::Decorator(DecoratorDecl::For(decorator)) => {
            let params = decorator.params.iter().chain(&decorator.rest);
            each_after(params.map(|p| &p.name), &Names::default(), &mut found);
        }
        Tree::Decorator(DecoratorDecl::Alias(_))
        | Tree::Scalar(_)
        | Tree::State(_)
        | Tree::Ambient(_)
        | Tree::Bind(_) => {}
    }
    found
}

/// 畳んだ名前が一致し表記が異なる場合のみ重なりとする（完全一致は別要求で弾く）。
fn distinct<'a>(name: &'a Token, before: &mut Names<'a>, found: &mut Vec<&'a Token>) {
    if before.other(&folded(&name.text), &name.text) {
        found.push(name);
    }
    before.add(name);
}

fn fields<'a>(members: &'a [Member], found: &mut Vec<&'a Token>) {
    let names = members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(&field.name),
        Member::Override(_) | Member::Index(_) => None,
    });
    each_after(names, &Names::default(), found);
}

/// 前の名前とは畳んだ名前の一致で、`guarded` とは表記違いの畳み一致で重なりとする。
fn each_after<'a>(
    names: impl Iterator<Item = &'a Token>,
    guarded: &Names<'_>,
    found: &mut Vec<&'a Token>,
) {
    let mut peers: HashSet<String> = HashSet::new();
    for name in names {
        let key = folded(&name.text);
        if peers.contains(&key) || guarded.other(&key, &name.text) {
            found.push(name);
        }
        peers.insert(key);
    }
}
