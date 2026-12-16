//! 宣言の中で宣言する名前のうち、比べる相手と重なるもの（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ20`）。

use std::collections::{HashMap, HashSet};

use crate::ambient::hozo::analyzer::{ArmType, DecoratorDecl, Member, Tree};
use crate::generated::Token;
use crate::table::folded;

/// 名前の並び: 畳んだ名前ごとの、名前の文字。
#[derive(Default)]
struct Names<'a>(HashMap<String, HashSet<&'a str>>);

impl<'a> Names<'a> {
    fn add(&mut self, name: &'a Token) {
        self.0
            .entry(folded(&name.text))
            .or_default()
            .insert(&name.text);
    }

    /// 畳んだ名前が `folded` で、文字が `text` と違う名前があるか。
    fn other(&self, folded: &str, text: &str) -> bool {
        self.0
            .get(folded)
            .is_some_and(|texts| texts.iter().any(|other| *other != text))
    }
}

/// 宣言の木 `tree` の中で宣言する名前のうち、比べる相手と重なるもの。書いた順。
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
                if let ArmType::Inline(members) = typed {
                    fields(members, &mut found);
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

/// 名前 `name` は、前の名前 `before` と、畳んだ名前が同じで、名前が違えば、重なる。まったく同じ名前は、別の要求が断る。
fn distinct<'a>(name: &'a Token, before: &mut Names<'a>, found: &mut Vec<&'a Token>) {
    if before.other(&folded(&name.text), &name.text) {
        found.push(name);
    }
    before.add(name);
}

/// 本体一つのフィールド: 相手は、同じ本体の、前のフィールド。
fn fields<'a>(members: &'a [Member], found: &mut Vec<&'a Token>) {
    let names = members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(&field.name),
        Member::Override(_) | Member::Index(_) => None,
    });
    each_after(names, &Names::default(), found);
}

/// 名前ごとに、前の名前と、畳んだ名前が同じなら、重なる。`guarded` の名前とは、畳んだ名前が同じで、名前が違えば、重なる。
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
