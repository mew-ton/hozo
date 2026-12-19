//! 値を、有限に作れない宣言の輪の判定（ANALYZER_REQ39）。

use std::collections::HashMap;

use hozo_ir::generated::{Decl, Type};

use crate::generated::{ParseError, Rule};
use crate::headed::Sort;
use crate::message::error;
use crate::models;
use crate::names::Names;
use crate::unions;

/// model か、アームを持つ union の宣言一つ。
struct Node {
    order: usize,
    name: String,
    /// アームを持つ union か。
    union: bool,
    /// model の `fields` の型か、union の `arms` の型。
    types: Vec<Type>,
}

/// 宣言の並びと、名前から、その名前の指す宣言の番号へ。
struct Graph<'a> {
    names: &'a Names,
    nodes: Vec<Node>,
    first: HashMap<String, usize>,
}

impl Graph<'_> {
    fn new(names: &Names) -> Graph<'_> {
        let mut decls = models::built(names);
        decls.extend(unions::built(names));
        // 診断は、この並びの順に出る
        decls.sort_by_key(|(order, ..)| *order);
        let nodes: Vec<Node> = decls
            .into_iter()
            .filter_map(|(order, _, decl)| match decl {
                Decl::Model(model) => Some(Node {
                    order,
                    name: model.name,
                    union: false,
                    types: model.fields.into_iter().map(|field| field.type_).collect(),
                }),
                Decl::Union(union) => Some(Node {
                    order,
                    name: union.name,
                    union: true,
                    types: union.arms.into_iter().map(|arm| arm.type_).collect(),
                }),
                _ => None,
            })
            .collect();
        let mut first = HashMap::new();
        for (at, node) in nodes.iter().enumerate() {
            first.entry(node.name.clone()).or_insert(at);
        }
        Graph {
            names,
            nodes,
            first,
        }
    }

    /// 型が指す、model か union の宣言。ほかの型は、いつも作れるので `None`。
    fn pointed(&self, type_: &Type) -> Option<usize> {
        let Type::Ref(named) = type_ else {
            return None;
        };
        let declared = self.names.index().sort(&named.target);
        // その場で書いた model は、宣言の表にない。代わりは、表にも、宣言の並びにもない
        let pointed = matches!(declared, Some(Sort::Model | Sort::Arms) | None);
        self.first.get(&named.target).copied().filter(|_| pointed)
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
                let made = |type_: &Type| self.pointed(type_).is_none_or(|to| finite[to]);
                let now = if node.union {
                    node.types.iter().any(made)
                } else {
                    node.types.iter().all(made)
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
            for type_ in &self.nodes[at].types {
                match self.pointed(type_) {
                    Some(to) if !finite[to] && !seen[to] => {
                        seen[to] = true;
                        waiting.push(to);
                    }
                    _ => {}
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
        // 輪の宣言は、番号の小さいものが、先頭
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
