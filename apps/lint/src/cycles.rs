//! op の呼び出しの循環。

use std::collections::HashSet;

use hozo_ir::generated::{Callee, Op, Program};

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

/// 呼び出しの辺を、一つ以上辿って、自分に戻る op か。
pub(crate) fn cyclic(program: &Program, unit: &Op) -> bool {
    let mut reached: HashSet<&str> = HashSet::new();
    let mut waiting = edges(program, unit);
    while let Some(next) = waiting.pop() {
        if !reached.insert(next) {
            continue;
        }
        if let Some(op) = find::op(program, next) {
            waiting.extend(edges(program, op));
        }
    }
    reached.contains(unit.name.as_str())
}
