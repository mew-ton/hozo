//! 宣言の中で宣言する名前と、比べる相手（`spec/analyzer.hozo` の `Rival`）: 葉 `rivals` と、分類 `Rivalry` の条件。

use crate::generated::{ArmType, DecoratorDecl, Member, Rival, Token, Tree};
use crate::table::folded;

/// 葉 `rivals`。
pub(crate) fn rivals(tree: &Tree) -> Vec<Rival> {
    match tree {
        Tree::Model(model) => fields(&model.members),
        Tree::Union(union) => {
            let mut found = Vec::new();
            let mut arms: Vec<Token> = Vec::new();
            for member in &union.members {
                let Some(typed) = &member.type_ else {
                    continue;
                };
                found.push(Rival {
                    name: member.name.clone(),
                    peers: Vec::new(),
                    guarded: arms.clone(),
                });
                arms.push(member.name.clone());
                if let ArmType::Inline(members) = typed {
                    found.extend(fields(members));
                }
            }
            found
        }
        Tree::Op(op) => each_after(op.params.iter().map(|param| &param.name), &[]),
        Tree::Read(read) => each_after(read.params.iter().map(|param| &param.name), &[]),
        Tree::Effect(effect) => each_after(effect.params.iter().map(|param| &param.name), &[]),
        Tree::Exception(exception) => {
            each_after(exception.params.iter().map(|param| &param.name), &[])
        }
        Tree::Classify(classify) => {
            let mut found = Vec::new();
            let mut cases: Vec<Token> = Vec::new();
            for case in &classify.cases {
                found.push(Rival {
                    name: case.name.clone(),
                    peers: Vec::new(),
                    guarded: cases.clone(),
                });
                cases.push(case.name.clone());
            }
            found
        }
        Tree::Decorator(DecoratorDecl::Fn(decorator)) => {
            let wrapped: Vec<Token> = decorator.wrapped.iter().cloned().collect();
            let params = decorator.params.iter().chain(&decorator.rest);
            each_after(params.map(|param| &param.name), &wrapped)
        }
        Tree::Decorator(DecoratorDecl::For(decorator)) => {
            let params = decorator.params.iter().chain(&decorator.rest);
            each_after(params.map(|param| &param.name), &[])
        }
        Tree::Decorator(DecoratorDecl::Alias(_))
        | Tree::Scalar(_)
        | Tree::State(_)
        | Tree::Ambient(_)
        | Tree::Bind(_) => Vec::new(),
    }
}

/// 本体一つのフィールド: 相手は、同じ本体の、前のフィールド。
fn fields(members: &[Member]) -> Vec<Rival> {
    let names = members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(&field.name),
        Member::Override(_) | Member::Index(_) => None,
    });
    each_after(names, &[])
}

/// 名前ごとに、前の名前を `peers` に、`guarded` を、そのまま持つ `Rival`。
fn each_after<'a>(names: impl Iterator<Item = &'a Token>, guarded: &[Token]) -> Vec<Rival> {
    let mut found: Vec<Rival> = Vec::new();
    let mut peers: Vec<Token> = Vec::new();
    for name in names {
        found.push(Rival {
            name: name.clone(),
            peers: peers.clone(),
            guarded: guarded.to_vec(),
        });
        peers.push(name.clone());
    }
    found
}

/// 分類 `Rivalry` のケース `Clashing` の条件。
pub(crate) fn clashing(rival: &Rival) -> bool {
    let name = folded(&rival.name.text);
    rival.peers.iter().any(|peer| folded(&peer.text) == name)
        || rival
            .guarded
            .iter()
            .any(|other| other.text != rival.name.text && folded(&other.text) == name)
}
