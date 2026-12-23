//! op の呼び出しの循環。

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{Callee, Decl, Op, Program};

use crate::generated::Cycle;
use crate::{find, walk};

/// op から、呼び出しの辺で行ける op の名前: 本体、付けた、本体を持つデコレータの本体、`calls` の節、デコレータが運ぶ呼び出し。
fn edges<'a>(program: &'a Program, op: &'a Op) -> Vec<&'a str> {
    let wrapping = op.decorators.iter().filter_map(|application| {
        let carrier = find::carrier(program, application)?;
        carrier.body.as_ref()
    });
    let bodies = op.body.iter().chain(wrapping);
    let written = bodies.flat_map(|body| walk::seen(&body.statements).calls);
    let carried = op.carried.calls.iter().map(|carried| &carried.callee);
    let callees = written
        .map(|call| &call.callee)
        .chain(&op.calls)
        .chain(carried);
    callees
        .filter_map(|callee| match callee {
            Callee::Op(callee) => Some(callee.op.as_str()),
            _ => None,
        })
        .collect()
}

/// op `from` から、呼び出しの辺を、一つ以上辿って、行ける op の名前。
fn reached<'a>(program: &'a Program, from: &'a Op) -> HashSet<&'a str> {
    let mut reached: HashSet<&str> = HashSet::new();
    let mut waiting = edges(program, from);
    while let Some(next) = waiting.pop() {
        if !reached.insert(next) {
            continue;
        }
        if let Some(op) = find::op(program, next) {
            waiting.extend(edges(program, op));
        }
    }
    reached
}

/// 呼び出しの辺を、一つ以上辿って、自分に戻る op か。
pub(crate) fn cyclic(program: &Program, unit: &Op) -> bool {
    reached(program, unit).contains(unit.name.as_str())
}

/// 循環ごとに、その上の op（宣言の順）。循環の並びは、最初の op の、宣言の順。
pub(crate) fn cycles(program: &Program) -> Vec<Cycle> {
    let decls = program.namespaces.iter().flat_map(|each| &each.decls);
    let ops = decls.filter_map(|decl| match decl {
        Decl::Op(op) => Some(op),
        _ => None,
    });
    let mut reach: Vec<(&str, HashSet<&str>)> = Vec::new();
    for op in ops {
        if !reach.iter().any(|(name, _)| *name == op.name) {
            reach.push((&op.name, reached(program, op)));
        }
    }
    let by_name: HashMap<&str, &HashSet<&str>> =
        reach.iter().map(|(name, to)| (*name, to)).collect();
    let mut placed: HashSet<&str> = HashSet::new();
    let mut found = Vec::new();
    for (name, to) in &reach {
        if placed.contains(name) || !to.contains(name) {
            continue;
        }
        let back = |other: &&str| by_name.get(other).is_some_and(|from| from.contains(name));
        let members = reach.iter().map(|(other, _)| *other);
        let members: Vec<&str> = members
            .filter(|other| to.contains(other) && back(other))
            .collect();
        placed.extend(&members);
        found.push(Cycle {
            ops: members.into_iter().map(str::to_string).collect(),
        });
    }
    found
}
