//! 値を、有限に作れない宣言の循環の判定（ANALYZER_REQ39）と、絞り込んだ型から、自分に戻る宣言の判定（ANALYZER_REQ104）。

use std::collections::HashMap;

use hozo_ir::generated::{Decl, Model, Type, Union};

use crate::built::missing;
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
    /// `?`、`[]`、インデックスの値も辿って指す宣言と、絞り込んだ型を通ったか。
    links: Vec<(usize, bool)>,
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
        let linked = |written: &Type| {
            let mut type_ = written;
            let mut narrowed = false;
            loop {
                type_ = match type_ {
                    Type::Optional(inner) => &inner.of,
                    Type::Array(inner) => &inner.of,
                    Type::Case(inner) => {
                        narrowed = true;
                        &inner.of
                    }
                    _ => break,
                };
            }
            let to = pointed(type_).filter(|_| !missing(written))?;
            Some((to, narrowed))
        };
        let inlined = |union: &Union, arm: &str| {
            let written = format!("{}.{arm}", union.name);
            inline.get(written.as_str()).copied()
        };
        let nodes = decls
            .iter()
            .filter_map(|(order, _, decl)| match decl {
                Decl::Model(model) => Some(Node {
                    order: *order,
                    union: false,
                    pointed: model.fields.iter().map(|f| pointed(&f.type_)).collect(),
                    links: model
                        .fields
                        .iter()
                        .map(|field| &field.type_)
                        .chain(model.index.iter().map(|index| &index.value))
                        .filter_map(linked)
                        .collect(),
                }),
                Decl::Union(union) => Some(Node {
                    order: *order,
                    union: true,
                    pointed: union
                        .arms
                        .iter()
                        .map(|arm| inlined(union, &arm.name).or_else(|| pointed(&arm.type_)))
                        .collect(),
                    links: union
                        .arms
                        .iter()
                        .filter_map(|arm| match inlined(union, &arm.name) {
                            Some(to) => Some((to, false)),
                            None => linked(&arm.type_),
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

    /// 宣言 `at` が、絞り込んだ型から辿って、自分に戻るか。
    fn returns_narrowed(&self, at: usize) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut waiting: Vec<usize> = Vec::new();
        let narrowed = self.nodes[at]
            .links
            .iter()
            .filter(|(_, narrowed)| *narrowed);
        waiting.extend(narrowed.map(|(to, _)| *to));
        while let Some(next) = waiting.pop() {
            if next == at {
                return true;
            }
            if !seen[next] {
                seen[next] = true;
                waiting.extend(self.nodes[next].links.iter().map(|(to, _)| *to));
            }
        }
        false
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

/// ANALYZER_REQ104
pub(crate) fn valid_narrowed_cycles(names: &Names) -> Vec<ParseError> {
    let graph = Graph::new(names);
    let mut heads = models::heads(names);
    heads.extend(unions::heads(names));
    // その場で書いた model は、それを書いた union と、同じ番号を持つ
    let mut orders: Vec<usize> = (0..graph.nodes.len())
        .filter(|at| graph.returns_narrowed(*at))
        .map(|at| graph.nodes[at].order)
        .collect();
    orders.dedup();
    orders
        .into_iter()
        .filter_map(|order| heads.iter().find(|(head, ..)| *head == order))
        .map(|(_, file, name)| {
            let message = format!(
                "{} は、絞り込んだ型（T on C.K）から辿って、自分に戻る。輪の中には、絞り込んだ型を書けない。絞り込む前の型で持ち、絞り込みは op の引数に書く",
                name.text
            );
            error(Rule::TypeReq25, file, (*name).clone(), message)
        })
        .collect()
}
