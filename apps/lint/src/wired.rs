//! 段 `wired`: 単位ごとに、本体の材料を求めて、文、名前、呼び出しを確かめる。

use hozo_ir::generated::{Callee, Decl, EffectRef, Op, Operation, Program, StateShape};
use hozo_runtime::Error;

use crate::generated::{
    Block, BlockKind, Body, CallSite, Cycle, Entry, Limits, LintError, NameKind, PlacedStatement,
    Refusal, Rule, StatementKind, UnitKind, WiredCalls,
};
use crate::{error, find};

/// 読む側の op、例外、`decorator fn` ごとに、材料を求めて、判定を呼ぶ。
pub(crate) fn wired(
    calls: &dyn WiredCalls,
    program: &Program,
    limits: &Limits,
) -> Result<Vec<LintError>, Error> {
    let cycles = calls.cycles(program)?;
    let mut errors = Vec::new();
    for decl in find::own(program) {
        match decl {
            Decl::Op(unit) => {
                let body = calls.op_body(program, unit)?;
                errors.extend(calls.valid_returns(&body)?);
                errors.extend(calls.valid_val_names(&body)?);
                errors.extend(calls.valid_val_count(&body, limits)?);
                errors.extend(calls.valid_acyclic(&cycles, unit)?);
                errors.extend(calls.valid_vals_read(&body)?);
                errors.extend(calls.valid_never_place(&body)?);
                errors.extend(calls.valid_assigned_reads(&body)?);
                errors.extend(calls.valid_assign_targets(&body)?);
                errors.extend(calls.valid_empty_vals(&body)?);
                errors.extend(calls.valid_return_blocks(&body)?);
                errors.extend(calls.valid_collect_targets(&body)?);
                errors.extend(calls.valid_nesting(&body, limits)?);
                errors.extend(calls.valid_extern_calls(&body)?);
                errors.extend(calls.valid_exported_calls(&body)?);
                errors.extend(calls.valid_own_calls(&body)?);
                errors.extend(calls.valid_operations(&body)?);
                errors.extend(calls.valid_list_writes(&body)?);
            }
            Decl::Exception(unit) => {
                let body = calls.exception_body(program, unit)?;
                errors.extend(calls.valid_returns(&body)?);
                errors.extend(calls.valid_val_names(&body)?);
                errors.extend(calls.valid_vals_read(&body)?);
                errors.extend(calls.valid_assigned_reads(&body)?);
                errors.extend(calls.valid_assign_targets(&body)?);
                errors.extend(calls.valid_empty_vals(&body)?);
                errors.extend(calls.valid_return_blocks(&body)?);
                errors.extend(calls.valid_exception_body(&body)?);
                errors.extend(calls.valid_exception_matches(&body)?);
            }
            Decl::Decorator(unit) if unit.body.is_some() => {
                let body = calls.decorator_body(program, unit)?;
                errors.extend(calls.valid_returns(&body)?);
                errors.extend(calls.valid_val_names(&body)?);
                errors.extend(calls.valid_vals_read(&body)?);
                errors.extend(calls.valid_never_place(&body)?);
                errors.extend(calls.valid_assigned_reads(&body)?);
                errors.extend(calls.valid_assign_targets(&body)?);
                errors.extend(calls.valid_empty_vals(&body)?);
                errors.extend(calls.valid_return_blocks(&body)?);
                errors.extend(calls.valid_collect_targets(&body)?);
                errors.extend(calls.valid_nesting(&body, limits)?);
                errors.extend(calls.valid_exported_calls(&body)?);
                errors.extend(calls.valid_own_calls(&body)?);
                errors.extend(calls.valid_operations(&body)?);
                errors.extend(calls.valid_list_writes(&body)?);
            }
            _ => {}
        }
    }
    Ok(errors)
}

/// 単位の呼び名。
fn unit(body: &Body) -> String {
    let word = match body.unit {
        UnitKind::Op => "op",
        UnitKind::Exception => "例外",
        UnitKind::Decorator => "デコレータ",
    };
    format!("{word} {}", body.name)
}

/// ブロックと、その文と、その文が、ブロックの最後か。
fn placed(body: &Body) -> impl Iterator<Item = (&Block, &PlacedStatement, bool)> {
    body.blocks.iter().flat_map(|block| {
        let last = block.statements.len().saturating_sub(1);
        let numbered = block.statements.iter().enumerate();
        numbered.map(move |(at, statement)| (block, statement, at == last))
    })
}

fn returning(block: &Block) -> bool {
    let mut kinds = block.statements.iter().map(|each| &each.kind);
    kinds.any(|kind| *kind == StatementKind::Return)
}

/// WIRE_REQ3
pub(crate) fn misplaced_returns(body: &Body) -> Vec<LintError> {
    let mut errors = Vec::new();
    for block in &body.blocks {
        let judged = match block.kind {
            BlockKind::Outer => body.unit != UnitKind::Decorator,
            BlockKind::ValueArm => true,
            _ => false,
        };
        if !judged {
            continue;
        }
        let valued = block.kind == BlockKind::ValueArm || body.valued;
        let last = block.statements.len().saturating_sub(1);
        for (at, statement) in block.statements.iter().enumerate() {
            if statement.kind != StatementKind::Return {
                continue;
            }
            if !valued {
                let message = format!("{} は、値を返さないので、return を書けない", unit(body));
                errors.push(error(Rule::WireReq3, &statement.span, message));
            } else if at != last {
                let message = "return は、ブロックの最後の文にだけ書ける（下の行が評価されない）";
                errors.push(error(Rule::WireReq3, &statement.span, message.to_string()));
            }
        }
        let ended = block.statements.last();
        let closed = ended.is_some_and(|last| last.kind == StatementKind::Throw || last.never);
        if !valued || returning(block) {
            continue;
        }
        if block.kind == BlockKind::Outer {
            let message = format!("{} は、値を返すが、本体に return がない", unit(body));
            errors.push(error(Rule::WireReq3, &block.span, message));
        } else if !closed {
            let message = "値を返す match のアームのブロックは、最後の文に、return か、throw か、返らない式の文を書く";
            errors.push(error(Rule::WireReq3, &block.span, message.to_string()));
        }
    }
    errors
}

fn name_word(kind: &NameKind) -> &'static str {
    match kind {
        NameKind::Param => "引数",
        NameKind::Val => "val",
        NameKind::Loop => "for の変数",
        NameKind::Caught => "受けた例外",
    }
}

/// WIRE_REQ4
pub(crate) fn shadowing_names(body: &Body) -> Vec<LintError> {
    let mut errors = Vec::new();
    for declared in &body.declared {
        let Some(shadowed) = &declared.shadows else {
            continue;
        };
        let message = format!(
            "{} は、もう、{}の名前（見えている名前と同じ名前は、{}の名前に使えない）",
            declared.name,
            name_word(shadowed),
            name_word(&declared.kind)
        );
        errors.push(error(Rule::WireReq4, &declared.span, message));
    }
    errors
}

/// WIRE_REQ6
pub(crate) fn many_vals(body: &Body, limits: &Limits) -> Vec<LintError> {
    let vals = body
        .declared
        .iter()
        .filter(|each| each.kind == NameKind::Val);
    let count = vals.count() as i64;
    if count <= limits.max_bindings {
        return Vec::new();
    }
    let message = format!(
        "{} の val が {count} 個あり、上限 {} を超えている。op に切り出す候補",
        body.name, limits.max_bindings
    );
    vec![error(Rule::WireReq6, &body.span, message)]
}

/// WIRE_REQ7
pub(crate) fn led_cycles(found: &[Cycle], unit: &Op) -> Vec<LintError> {
    let led = found
        .iter()
        .filter(|cycle| cycle.ops.first() == Some(&unit.name));
    led.map(|cycle| {
        let message = format!("op の呼び出しが、循環している: {}", cycle.ops.join("、"));
        error(Rule::WireReq7, &unit.span, message)
    })
    .collect()
}

/// WIRE_REQ8
pub(crate) fn unread_vals(body: &Body) -> Vec<LintError> {
    let unread = body
        .vals
        .iter()
        .filter(|val| !val.read && (!val.empty || val.entered));
    unread
        .map(|val| {
            let message = format!("val {} は、使われていない", val.name);
            error(Rule::WireReq8, &val.span, message)
        })
        .collect()
}

/// WIRE_REQ9
pub(crate) fn misplaced_nevers(body: &Body) -> Vec<LintError> {
    let mut errors = Vec::new();
    for (block, statement, last) in placed(body) {
        if !statement.never {
            continue;
        }
        let message = match block.kind {
            BlockKind::Inner => {
                "この文は、決して返らないので、for のブロック、disjoint のアーム、try のブロックの中には、書けない"
            }
            _ if last => continue,
            _ => "この文は、決して返らないので、ブロックの最後にだけ書ける（下の行が評価されない）",
        };
        errors.push(error(Rule::WireReq9, &statement.span, message.to_string()));
    }
    errors
}

/// WIRE_REQ10
pub(crate) fn early_reads(body: &Body) -> Vec<LintError> {
    let reads = body.early_reads.iter();
    reads
        .map(|read| {
            let message = format!(
                "val {} は、まだ、代入が済んでいないので、読めない",
                read.name
            );
            error(Rule::WireReq10, &read.span, message)
        })
        .collect()
}

/// 断るわけの文。
fn refusal(entry: &Entry, refused: &Refusal) -> &'static str {
    match (refused, entry.collect) {
        (Refusal::Param | Refusal::Loop | Refusal::Caught, true) => {
            "集められるのは、空で宣言した val だけ"
        }
        (Refusal::Param, false) => "引数には、値を入れられない",
        (Refusal::Loop, false) => "for の変数には、値を入れられない",
        (Refusal::Caught, false) => "受けた例外には、値を入れられない",
        (Refusal::Partial, _) => {
            "分かれ道（try と catch、match のアーム）の、一部の道だけが値を入れた val には、もう、書けない"
        }
        (Refusal::Assigned, _) => "もう、代入が済んでいる（値が入るのは、一度だけ）",
        (Refusal::Looped, _) => {
            "for の中から、その for の外の val には、値を入れられない（外に出すには、collect で集める）"
        }
        (Refusal::RivalAssigned, _) => "同じ disjoint の、別のアームが、もう、値を入れている",
        (Refusal::RivalCollected, _) => "同じ disjoint の、別のアームが、集めている",
        (Refusal::Unlooped, _) => "集める文は、for の中にだけ書ける",
        (Refusal::Inner, _) => "集める先の val は、for の外で宣言する",
    }
}

fn refused(body: &Body, collect: bool, rule: Rule) -> Vec<LintError> {
    let mut errors = Vec::new();
    for entry in body.entries.iter().filter(|entry| entry.collect == collect) {
        let Some(refused) = &entry.refused else {
            continue;
        };
        let verb = if collect {
            "集められない"
        } else {
            "値を入れられない"
        };
        let message = format!("{} に{verb}: {}", entry.name, refusal(entry, refused));
        errors.push(error(rule, &entry.span, message));
    }
    errors
}

/// WIRE_REQ11
pub(crate) fn refused_assigns(body: &Body) -> Vec<LintError> {
    refused(body, false, Rule::WireReq11)
}

/// WIRE_REQ14
pub(crate) fn refused_collects(body: &Body) -> Vec<LintError> {
    refused(body, true, Rule::WireReq14)
}

/// WIRE_REQ12
pub(crate) fn empty_vals(body: &Body) -> Vec<LintError> {
    let empty = body.vals.iter().filter(|val| val.empty && !val.entered);
    empty
        .map(|val| {
            let message = format!(
                "空で宣言した val {} に、値を入れる文も、集める文も、ない",
                val.name
            );
            error(Rule::WireReq12, &val.span, message)
        })
        .collect()
}

/// WIRE_REQ13
pub(crate) fn enclosed_returns(body: &Body) -> Vec<LintError> {
    let mut errors = Vec::new();
    for (block, statement, _) in placed(body) {
        let open = matches!(block.kind, BlockKind::Outer | BlockKind::ValueArm);
        if open || statement.kind != StatementKind::Return {
            continue;
        }
        let message = "for のブロック、disjoint のアーム、try と catch のブロック、文としての match のアームのブロックに、return は書けない";
        errors.push(error(Rule::WireReq13, &statement.span, message.to_string()));
    }
    errors
}

/// WIRE_REQ17: 誤りは、書いた順。
pub(crate) fn exception_statements(body: &Body) -> Vec<LintError> {
    let mut errors = Vec::new();
    for (_, statement, _) in placed(body) {
        let shaping = matches!(
            statement.kind,
            StatementKind::Val
                | StatementKind::Assign
                | StatementKind::Return
                | StatementKind::Call
                | StatementKind::Match
        );
        if !shaping {
            let message = format!(
                "{} の本体に、この文は書けない（書けるのは、val と return）",
                unit(body)
            );
            errors.push(error(Rule::WireReq17, &statement.span, message));
        }
    }
    for call in &body.calls {
        let message = format!("{} の本体に、呼び出しは書けない", unit(body));
        errors.push(error(Rule::WireReq17, &call.span, message));
    }
    for throw in &body.arm_throws {
        let message = format!("{} の本体に、throw は書けない", unit(body));
        errors.push(error(Rule::WireReq17, throw, message));
    }
    errors.sort_by_key(|error| (error.at.start.line, error.at.start.col));
    errors
}

/// WIRE_REQ21
pub(crate) fn exception_matches(body: &Body) -> Vec<LintError> {
    body.judged_matches
        .iter()
        .map(|span| {
            let message = format!(
                "{} の本体の match に、述語で決まる分類は使えない（判定は、人が書く関数の呼び出し。型で決まる分類を使うか、投げる側で分ける）",
                unit(body)
            );
            error(Rule::WireReq21, span, message)
        })
        .collect()
}

/// WIRE_REQ18
pub(crate) fn deep_nesting(body: &Body, limits: &Limits) -> Vec<LintError> {
    if body.nesting <= limits.max_nesting {
        return Vec::new();
    }
    let message = format!(
        "{} の本体の入れ子が {} 点で、上限 {} を超えている（いちばん深い道筋: {}）",
        unit(body),
        body.nesting,
        limits.max_nesting,
        body.deepest.join(" → ")
    );
    vec![error(Rule::WireReq18, &body.span, message)]
}

/// 呼び出しの相手の、書くときの綴り。
fn callee(site: &CallSite) -> String {
    match &site.callee {
        Callee::Op(x) => format!("op {}", x.op),
        Callee::Read(x) => format!("read {}", x.read),
        Callee::Effect(x) => format!("効果 {}", find::effect_text(&x.effect)),
        Callee::Proceed(_) => "包んだ関数".to_string(),
    }
}

/// 条件 `wrong` に当たる呼び出しごとに、誤り一つ。
fn sites(body: &Body, rule: Rule, wrong: impl Fn(&CallSite) -> bool, why: &str) -> Vec<LintError> {
    let found = body.calls.iter().filter(|site| wrong(site));
    found
        .map(|site| {
            let message = format!("{} は、{} を呼べない: {why}", unit(body), callee(site));
            error(rule, &site.span, message)
        })
        .collect()
}

/// WIRE_REQ20
pub(crate) fn extern_calls(body: &Body) -> Vec<LintError> {
    let wrong = |site: &CallSite| !body.extern_ && site.extern_;
    let why = "核の印 extern の付いた op を呼べるのは、extern の付いた op だけ";
    sites(body, Rule::WireReq20, wrong, why)
}

/// NS_REQ4
pub(crate) fn unexported_calls(body: &Body) -> Vec<LintError> {
    let wrong =
        |site: &CallSite| matches!(site.callee, Callee::Op(_)) && site.foreign && !site.exported;
    let why = "別の名前空間の、export のない op";
    sites(body, Rule::NsReq4, wrong, why)
}

/// NS_REQ5
pub(crate) fn foreign_calls(body: &Body) -> Vec<LintError> {
    let wrong = |site: &CallSite| match &site.callee {
        Callee::Read(_) => site.foreign,
        Callee::Effect(x) => site.foreign && matches!(x.effect, EffectRef::Named(_)),
        Callee::Op(_) | Callee::Proceed(_) => false,
    };
    let why = "read と効果を呼べるのは、宣言した名前空間の単位だけ。その名前空間の op を通す";
    sites(body, Rule::NsReq5, wrong, why)
}

/// 単位と同じ名前空間の状態に、直に呼んだ操作。
fn operated(site: &CallSite) -> Option<(&StateShape, &Operation)> {
    let Callee::Effect(callee) = &site.callee else {
        return None;
    };
    let EffectRef::Direct(direct) = &callee.effect else {
        return None;
    };
    let shape = site.shape.as_ref().filter(|_| !site.foreign)?;
    Some((shape, &direct.operation))
}

/// STATE_REQ1
pub(crate) fn unshaped_operations(body: &Body) -> Vec<LintError> {
    let wrong = |site: &CallSite| {
        let single = |(shape, operation): (&StateShape, &Operation)| {
            *shape == StateShape::Single && *operation != Operation::Put
        };
        operated(site).is_some_and(single)
    };
    let why = "single の状態にできるのは、put だけ";
    sites(body, Rule::StateReq1, wrong, why)
}

/// STATE_REQ6
pub(crate) fn list_writes(body: &Body) -> Vec<LintError> {
    let wrong = |site: &CallSite| {
        let listed = |(shape, operation): (&StateShape, &Operation)| {
            *shape == StateShape::List && *operation != Operation::Post
        };
        operated(site).is_some_and(listed)
    };
    let why = "list の状態の put と delete は、直には呼べない（どの列かを、引数から決める規則がない。名前を付けた effect を宣言して呼ぶ）";
    sites(body, Rule::StateReq6, wrong, why)
}
