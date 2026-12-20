//! 値を、有限に作れない宣言の循環の判定（ANALYZER_REQ39）。

use std::collections::HashMap;

use hozo_ir::generated::{Decl, Model, Type, Union};

use crate::generated::{ParseError, Rule};
use crate::headed::Sort;
use crate::message::error;
use crate::models;
use crate::names::Names;
use crate::unions;

/// model か、アームを持つ union の宣言一つ。
struct Node {
    order: usize,
    /// アームを持つ union か。
    union: bool,
    /// model の `fields` の型か、union の `arms` の型が指す、model か union の宣言。ほかの型は、いつも作れるので `None`。
    pointed: Vec<Option<usize>>,
}

struct Graph {
    nodes: Vec<Node>,
}

impl Graph {
    fn new(names: &Names) -> Graph {
        let mut decls = models::built(names);
        decls.extend(unions::built(names));
        // 診断は、この並びの順に出る
        decls.sort_by_key(|(order, ..)| *order);
        let mut declared = HashMap::new();
        let mut inline = HashMap::new();
        for (at, (_, _, decl)) in decls.iter().enumerate() {
            match decl {
                Decl::Model(model) if model.synthesized_from.is_some() => {
                    inline.insert(model.name.as_str(), at);
                }
                Decl::Model(Model { name, .. }) | Decl::Union(Union { name, .. }) => {
                    declared.entry(name.as_str()).or_insert(at);
                }
                _ => {}
            }
        }
        // 代わりは、宣言の表にないので、どの宣言も指さない
        let pointed = |mut type_: &Type| {
            while let Type::Case(narrowed) = type_ {
                type_ = &narrowed.of;
            }
            let Type::Ref(named) = type_ else {
                return None;
            };
            let sort = names.index().sort(&named.target)?;
            let at = declared.get(named.target.as_str()).copied();
            at.filter(|_| matches!(sort, Sort::Model | Sort::Arms))
        };
        let nodes = decls
            .iter()
            .filter_map(|(order, _, decl)| match decl {
                Decl::Model(model) => Some(Node {
                    order: *order,
                    union: false,
                    pointed: model.fields.iter().map(|f| pointed(&f.type_)).collect(),
                }),
                Decl::Union(union) => Some(Node {
                    order: *order,
                    union: true,
                    pointed: union
                        .arms
                        .iter()
                        .map(|arm| {
                            let written = format!("{}.{}", union.name, arm.name);
                            let inline = inline.get(written.as_str()).copied();
                            inline.or_else(|| pointed(&arm.type_))
                        })
                        .collect(),
                }),
                _ => None,
            })
            .collect();
        Graph { nodes }
    }

    /// 作れる宣言。
    fn finite(&self) -> Vec<bool> {
        let mut finite = vec![false; self.nodes.len()];
        loop {
            let mut changed = false;
            for (at, node) in self.nodes.iter().enumerate() {
                if finite[at] {
                    continue;
                }
                let made = |to: &Option<usize>| to.is_none_or(|to| finite[to]);
                let now = if node.union {
                    node.pointed.iter().any(made)
                } else {
                    node.pointed.iter().all(made)
                };
                if now {
                    finite[at] = true;
                    changed = true;
                }
            }
            if !changed {
                return finite;
            }
        }
    }

    /// 作れない宣言 `from` から、作れない宣言だけを辿って着く宣言。
    fn reached(&self, from: usize, finite: &[bool]) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        let mut waiting = vec![from];
        while let Some(at) = waiting.pop() {
            for to in self.nodes[at].pointed.iter().flatten() {
                if !finite[*to] && !seen[*to] {
                    seen[*to] = true;
                    waiting.push(*to);
                }
            }
        }
        seen
    }
}

/// ANALYZER_REQ39
pub(crate) fn valid_finite_decls(names: &Names) -> Vec<ParseError> {
    let graph = Graph::new(names);
    let finite = graph.finite();
    let reached: Vec<Vec<bool>> = (0..graph.nodes.len())
        .map(|at| match finite[at] {
            true => Vec::new(),
            false => graph.reached(at, &finite),
        })
        .collect();
    let mut heads = models::heads(names);
    heads.extend(unions::heads(names));
    let mut found = Vec::new();
    for (at, node) in graph.nodes.iter().enumerate() {
        if finite[at] || !reached[at][at] {
            continue;
        }
        // 循環の宣言は、番号の小さいものが、先頭
        let leads = (0..at).all(|other| !(reached[at][other] && reached[other][at]));
        let head = heads.iter().find(|(order, ..)| *order == node.order);
        if let (true, Some((_, file, name))) = (leads, head) {
            let message = format!(
                "{} は、値を、有限に作れない。省略できないフィールドと、union のアームを辿ると、自分に戻る。どこかを、`?` か `[]` にする",
                name.text
            );
            let error = error(Rule::TypeReq18, file, (*name).clone(), message);
            found.push(error);
        }
    }
    found
}
