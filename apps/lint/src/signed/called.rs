use super::*;

/// op `unit` の本体の、`Call.seen` を持つ呼び出しごとの、呼び出しの頭（本体を辿る順）。
pub(crate) fn call_heads(program: &Program, unit: &Op, found: &[Cycle]) -> Vec<Head> {
    let namespace = home(program, &unit.name).unwrap_or_default();
    let Some(body) = &unit.body else {
        return Vec::new();
    };
    let calls = walk::seen(&body.statements).calls;
    calls
        .into_iter()
        .filter_map(|call| {
            let seen = call.seen.as_ref()?;
            let Callee::Op(callee) = &call.callee else {
                return None;
            };
            let callee = find::op(program, &callee.op)?;
            let layers = call.decorators.iter().filter_map(|application| {
                let carrier = find::carrier(program, application).filter(|carrier| carrier.fn_)?;
                Some(applied(program, namespace, application, carrier))
            });
            Some(Head {
                unit: Op {
                    own: seen.clone(),
                    ..callee.clone()
                },
                caller: Some(unit.name.clone()),
                namespace: namespace.to_string(),
                partial: head(program, callee, found).partial,
                inferring: false,
                direct: Vec::new(),
                reads: Vec::new(),
                applied: layers.collect(),
            })
        })
        .collect()
}

/// 診断の文に書く、頭の付け先: op か、op の中の呼び出し。
pub(super) fn site(head: &Head) -> String {
    match &head.caller {
        Some(caller) => format!("{caller} の中の、op {} の呼び出し", head.unit.name),
        None => format!("op {}", head.unit.name),
    }
}

/// 頭の名前空間の持ち主の op: 呼び出しの頭は、呼び出しを書いた op。
pub(super) fn holder(head: &Head) -> &str {
    head.caller.as_deref().unwrap_or(&head.unit.name)
}
