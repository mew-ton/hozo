//! 宣言の、名前と位置の木（ANALYZER_REQ109）。

use hozo_common::generated::{Position, Range};

use crate::ambient::hozo::analyzer::{ArmType, DecoratorDecl, Member, Tree, Wired};
use crate::generated::{Symbol, SymbolKind, Token};

fn symbol(kind: SymbolKind, name: &Token, range: &Range, children: Vec<Symbol>) -> Symbol {
    Symbol {
        name: name.text.clone(),
        kind,
        range: range.clone(),
        selection: name.range.clone(),
        children,
    }
}

fn leaf(kind: SymbolKind, name: &Token, range: &Range) -> Symbol {
    symbol(kind, name, range, Vec::new())
}

fn fields(members: &[Member]) -> Vec<Symbol> {
    let named = members.iter().filter_map(|member| match member {
        Member::Field(field) => Some((&field.name, &field.range)),
        Member::Override(field) => Some((&field.name, &field.range)),
        Member::Index(_) => None,
    });
    named
        .map(|(name, range)| leaf(SymbolKind::Field, name, range))
        .collect()
}

fn declared(tree: &Tree) -> Option<Symbol> {
    Some(match tree {
        Tree::Model(model) => symbol(
            SymbolKind::Model,
            &model.name,
            &model.range,
            fields(&model.members),
        ),
        Tree::Scalar(scalar) => leaf(SymbolKind::Scalar, &scalar.name, &scalar.range),
        Tree::Union(union) => {
            let arms = union.members.iter().map(|member| {
                let inline = match &member.type_ {
                    Some(ArmType::Inline(model)) => fields(&model.members),
                    _ => Vec::new(),
                };
                symbol(SymbolKind::Arm, &member.name, &member.range, inline)
            });
            symbol(SymbolKind::Union, &union.name, &union.range, arms.collect())
        }
        Tree::State(state) => leaf(SymbolKind::State, &state.name, &state.range),
        Tree::Ambient(_) => return None,
        Tree::Op(op) => leaf(SymbolKind::Op, &op.name, &op.range),
        Tree::Read(read) => leaf(SymbolKind::Read, &read.name, &read.range),
        Tree::Effect(effect) => leaf(SymbolKind::Effect, &effect.name, &effect.range),
        Tree::Exception(exception) => {
            leaf(SymbolKind::Exception, &exception.name, &exception.range)
        }
        Tree::Classify(classify) => {
            let cases = classify.cases.iter();
            let cases = cases.map(|case| leaf(SymbolKind::Case, &case.name, &case.range));
            symbol(
                SymbolKind::Classify,
                &classify.name,
                &classify.range,
                cases.collect(),
            )
        }
        Tree::Decorator(decorator) => {
            let (name, range) = match decorator {
                DecoratorDecl::Fn(decorator) => (&decorator.name, &decorator.range),
                DecoratorDecl::For(decorator) => (&decorator.name, &decorator.range),
                DecoratorDecl::Alias(decorator) => (&decorator.name, &decorator.range),
            };
            leaf(SymbolKind::Decorator, name, range)
        }
        Tree::Bind(bind) => leaf(SymbolKind::Bind, &bind.name, &bind.range),
    })
}

fn key(at: &Position) -> (i64, i64) {
    (at.line, at.col)
}

/// 始まりの順に並んだ `flat` の先頭から、`end` より前に始まるものを、入れ子にして取り出す。
fn nested(
    flat: &mut std::iter::Peekable<std::vec::IntoIter<Symbol>>,
    end: Option<&Position>,
) -> Vec<Symbol> {
    let mut found = Vec::new();
    while let Some(mut next) =
        flat.next_if(|next| end.is_none_or(|end| key(&next.range.start) < key(end)))
    {
        if next.kind == SymbolKind::Namespace {
            next.children = nested(flat, Some(&next.range.end));
        }
        found.push(next);
    }
    found
}

pub(crate) fn outlined(wired: &Wired) -> Vec<Symbol> {
    let blocks = wired
        .headed
        .scoped
        .files
        .iter()
        .flat_map(|file| &file.headings);
    let blocks = blocks.map(|block| leaf(SymbolKind::Namespace, &block.label, &block.range));
    let trees = wired.files.iter().flat_map(|file| &file.trees);
    let mut flat: Vec<Symbol> = blocks
        .chain(trees.filter_map(|placed| declared(&placed.tree)))
        .collect();
    flat.sort_by_key(|symbol| key(&symbol.range.start));
    nested(&mut flat.into_iter().peekable(), None)
}
