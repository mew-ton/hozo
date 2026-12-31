//! 段 `signed`: op 一つの頭を単位に、材料を求めて、節と、付けたデコレータが運ぶものを確かめる。

mod called;
mod home;

use std::collections::HashSet;

use hozo_ir::generated::{
    Application, Callee, CatchMode, Decl, Decorator, EffectRef, EffectState, MatchSubject,
    NamedEffect, Op, Operation, Program, ReadRef, RelationKind, StateShape, Statement, Type,
    UnionVariant,
};
use hozo_runtime::Error;

use crate::generated::{
    Applied, CaughtException, Cycle, DirectUse, Head, LintError, Owned, Rule, SignedCalls,
};
use crate::{error, find, walk};

pub(crate) use called::call_heads;
use called::{holder, site};
use home::*;

/// 読む側の op ごとに、材料を求めて、判定を呼ぶ。
pub(crate) fn signed(calls: &dyn SignedCalls, program: &Program) -> Result<Vec<LintError>, Error> {
    let cycles = calls.cycles(program)?;
    let mut errors = Vec::new();
    for decl in find::own(program) {
        let Decl::Op(unit) = decl else {
            continue;
        };
        let head = calls.op_head(program, unit, &cycles)?;
        errors.extend(calls.valid_carried_effects(&head)?);
        errors.extend(calls.valid_carried_reads(&head)?);
        errors.extend(calls.valid_effect_operations(&head)?);
        errors.extend(calls.valid_declared_effects(&head)?);
        errors.extend(calls.valid_declared_reads(&head)?);
        errors.extend(calls.valid_throws_once(&head)?);
        errors.extend(calls.valid_relation_holder(&head)?);
        errors.extend(calls.valid_relation_kind(&head)?);
        errors.extend(calls.valid_ignores(&head)?);
        errors.extend(calls.valid_recovery(&head)?);
        errors.extend(calls.valid_catches(&head)?);
        errors.extend(calls.valid_single_catch(&head)?);
        errors.extend(calls.valid_decorator_reach(&head)?);
        errors.extend(calls.valid_never_wrap(&head)?);
        errors.extend(calls.valid_value_wrap(&head)?);
        for head in calls.call_heads(program, unit, &cycles)? {
            errors.extend(calls.valid_carried_effects(&head)?);
            errors.extend(calls.valid_carried_reads(&head)?);
            errors.extend(calls.valid_ignores(&head)?);
            errors.extend(calls.valid_recovery(&head)?);
            errors.extend(calls.valid_catches(&head)?);
            errors.extend(calls.valid_single_catch(&head)?);
            errors.extend(calls.valid_decorator_reach(&head)?);
            errors.extend(calls.valid_never_wrap(&head)?);
            errors.extend(calls.valid_value_wrap(&head)?);
        }
    }
    Ok(errors)
}

/// op 一つの頭の材料。
pub(crate) fn head(program: &Program, unit: &Op, found: &[Cycle]) -> Head {
    let namespace = home(program, &unit.name).unwrap_or_default().to_string();
    let written = unit.body.iter();
    let written = written.flat_map(|body| walk::seen(&body.statements).calls);
    let mut callees = written.map(|call| &call.callee).chain(&unit.calls);
    let partial =
        callees.any(|callee| matches!(callee, Callee::Op(callee) if find::missing(&callee.op)));
    let wired = unit.body.is_some() || !unit.calls.is_empty();
    let cyclic = found.iter().any(|cycle| cycle.ops.contains(&unit.name));
    let direct = unit.effects.iter().filter_map(|effect| {
        let EffectRef::Direct(direct) = effect else {
            return None;
        };
        let state = find::state(program, &direct.state)?;
        Some(DirectUse {
            state: state.name.clone(),
            shape: state.shape.clone(),
            operation: direct.operation.clone(),
        })
    });
    let reads = unit.reads.iter().filter_map(|read| match read {
        ReadRef::Direct(direct) => Some(direct.state.clone()),
        ReadRef::Named(named) => find::read(program, &named.read)?.state.clone(),
    });
    let applications = unit.decorators.iter().filter_map(|application| {
        let carrier = find::carrier(program, application)?;
        Some(applied(program, &namespace, application, carrier))
    });
    Head {
        unit: unit.clone(),
        caller: None,
        partial,
        inferring: wired && !partial && !cyclic,
        direct: direct.collect(),
        reads: reads.collect(),
        applied: applications.collect(),
        namespace,
    }
}

/// STATE_REQ2。位置は、その適用。
pub(crate) fn foreign_effects(head: &Head) -> Vec<LintError> {
    let (site, holder) = (site(head), holder(head));
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for applied in &head.applied {
        for effect in &applied.effects {
            if seen.insert(&effect.text) && effect.namespace != head.namespace {
                let message = format!(
                    "{} は、{site} に、効果 {} を運ぶが、{holder} は、名前空間 {} の持ち主でない",
                    applied.text, effect.text, effect.namespace
                );
                errors.push(error(Rule::StateReq2, &applied.span, message));
            }
        }
        let foreign = |effect: &&Owned| effect.namespace != head.namespace;
        for effect in applied.halts.iter().filter(foreign) {
            let message = format!(
                "{} は、効果 {} を起こすが、{holder} は、名前空間 {} の持ち主でない",
                applied.text, effect.text, effect.namespace
            );
            errors.push(error(Rule::StateReq2, &applied.span, message));
        }
    }
    errors
}

/// READS_REQ1。位置は、その適用。
pub(crate) fn foreign_reads(head: &Head) -> Vec<LintError> {
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for applied in &head.applied {
        for read in &applied.reads {
            if seen.insert(&read.text) && read.namespace != head.namespace {
                let message = format!(
                    "{} は、{} に、別の名前空間の {} を、reads として運ぶ（デコレータの処理が読めるのは、{} の名前空間の状態だけ）",
                    applied.text,
                    site(head),
                    read.text,
                    holder(head)
                );
                errors.push(error(Rule::ReadsReq1, &applied.span, message));
            }
        }
    }
    errors
}

/// STATE_REQ1。直に書いた効果ごとに一つ。
pub(crate) fn unshaped(head: &Head) -> Vec<LintError> {
    let direct = head.direct.iter();
    direct
        .filter(|each| each.shape == StateShape::Single && each.operation != Operation::Put)
        .map(|each| {
            let message = format!(
                "状態 {} は single で、{} は、できない（single にできるのは、put だけ）",
                each.state,
                find::operation(&each.operation)
            );
            error(Rule::StateReq1, &head.unit.span, message)
        })
        .collect()
}

/// EFF_REQ2。効果ごとに一つ。
pub(crate) fn extra_effects(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    if !head.inferring {
        return Vec::new();
    }
    let mut seen = Vec::new();
    let mut errors = Vec::new();
    for effect in &unit.effects {
        let skipped = find::missing(effect_name(effect)) || seen.contains(&effect);
        if skipped || unit.inferred.effects.contains(effect) {
            continue;
        }
        seen.push(effect);
        let message = format!(
            "{} は、effects の節に {} を書いているが、本体も、呼ぶ先も、それを行わない。本体に、呼び出しを書くか、節から外す",
            unit.name,
            find::effect_text(effect)
        );
        errors.push(error(Rule::EffReq2, &unit.span, message));
    }
    errors
}

/// READS_REQ2。状態ごとに一つ。
pub(crate) fn extra_reads(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    if !head.inferring {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut errors = Vec::new();
    for state in &head.reads {
        if unit.inferred.reads.contains(state) || !seen.insert(state) {
            continue;
        }
        let message = format!(
            "{} は、reads の節に、状態 {state} を書いているが、本体も、呼ぶ先も、それを読まない。本体で読むか、節から外す",
            unit.name
        );
        errors.push(error(Rule::ReadsReq2, &unit.span, message));
    }
    errors
}

/// REL_REQ1: 二度目からの例外ごとに一つ。
pub(crate) fn thrown_twice(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    let mut seen = HashSet::new();
    let exceptions = unit.throws.iter().flat_map(|each| &each.exceptions);
    exceptions
        .filter(|exception| !seen.insert(exception.as_str()))
        .map(|exception| {
            let message = format!("{} の throws に、例外 {exception} が二度ある", unit.name);
            error(Rule::RelReq1, &unit.span, message)
        })
        .collect()
}

/// REL_REQ2。op ごとに一つ。
pub(crate) fn unrelated(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    let related = unit.throws.iter().any(|each| !each.relations.is_empty());
    if !related || !unit.signature.effects.is_empty() || head.partial {
        return Vec::new();
    }
    let message = format!(
        "{} は、効果を持たないので、throws の prevents と keeps に、意味がない",
        unit.name
    );
    vec![error(Rule::RelReq2, &unit.span, message)]
}

/// REL_REQ4。節ごとに一つ。
pub(crate) fn mixed_relations(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    unit.throws
        .iter()
        .filter(|clause| {
            let has = |kind: RelationKind| clause.relations.iter().any(|each| each.kind == kind);
            has(RelationKind::Prevents) && has(RelationKind::Keeps)
        })
        .map(|clause| {
            let message = format!(
                "{} の、例外 {} の throws の節に、prevents と keeps の両方がある",
                unit.name,
                clause.exceptions.join("、")
            );
            error(Rule::RelReq4, &unit.span, message)
        })
        .collect()
}

/// DEC_REQ4
pub(crate) fn ignoring(head: &Head) -> Vec<LintError> {
    let valued = head.unit.returns.is_some();
    per_applied(
        head,
        Rule::DecReq4,
        |applied| valued && applied.ignoring,
        |applied| {
            format!(
                "{} は、ignores を持つので、{} には、付けられない（{} は、値を返す）",
                applied.text,
                site(head),
                head.unit.name
            )
        },
    )
}

/// DEC_REQ5: `recovers` で受ける例外のうち、起きたときの状態が `kept` でない効果を持つものごとに一つ。
pub(crate) fn unknown_recovery(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    let mut errors = Vec::new();
    for (applied, each) in caught(head).filter(|(_, each)| each.mode == CatchMode::Recovers) {
        let pairs = unit.own.relations.iter();
        let lost: Vec<String> = pairs
            .filter(|pair| pair.exception == each.exception && pair.state != EffectState::Kept)
            .map(|pair| find::effect_text(&pair.effect))
            .collect();
        if lost.is_empty() {
            continue;
        }
        let message = format!(
            "{} は {} を recovers で吸収するが、{} のとき効果 {} は不明なので、{} の成功のアームでも不明になる",
            applied.text,
            each.exception,
            each.exception,
            lost.join("、"),
            site(head)
        );
        errors.push(error(Rule::DecReq5, &applied.span, message));
    }
    errors
}

/// DEC_REQ14: 受ける例外ごとに一つ。
pub(crate) fn unthrown(head: &Head) -> Vec<LintError> {
    let unit = &head.unit;
    if head.partial {
        return Vec::new();
    }
    caught(head)
        .filter(|(_, each)| !find::missing(&each.exception))
        .filter(|(_, each)| !unit.own.exceptions.contains(&each.exception))
        .map(|(applied, each)| {
            let message = format!(
                "{} は {name} を吸収するが、{} は、デコレータを当てる前に {name} を投げない",
                applied.text,
                site(head),
                name = each.exception
            );
            error(Rule::DecReq14, &applied.span, message)
        })
        .collect()
}

/// DEC_REQ29。適用ごとに一つ。
pub(crate) fn caught_again(head: &Head) -> Vec<LintError> {
    let mut errors = Vec::new();
    let mut before: Vec<&str> = Vec::new();
    for applied in &head.applied {
        let own = applied.catches.iter().map(|each| each.exception.as_str());
        let own: Vec<&str> = own.collect();
        let again = own.iter().copied().filter(|name| before.contains(name));
        let again: Vec<&str> = again.collect();
        if !again.is_empty() {
            let message = format!(
                "{} は {} を受けるが、{} に付けた、前のデコレータも、同じ例外を受ける（デコレータは、どれも、元の関数だけを見る）",
                applied.text,
                again.join("、"),
                site(head)
            );
            errors.push(error(Rule::DecReq29, &applied.span, message));
        }
        before.extend(own);
    }
    errors
}

/// DEC_REQ20
pub(crate) fn unreachable_bodies(head: &Head) -> Vec<LintError> {
    per_applied(
        head,
        Rule::DecReq20,
        |applied| !applied.unreachable.is_empty(),
        |applied| {
            format!(
                "デコレータ {} の本体は、名前空間 {} の配線からは、呼べないものに触れているので、{} には、付けられない: {}",
                applied.decorator,
                head.namespace,
                site(head),
                applied.unreachable.join("、")
            )
        },
    )
}

/// DEC_REQ21
pub(crate) fn wrapped_never(head: &Head) -> Vec<LintError> {
    let never = matches!(head.unit.returns, Some(Type::Never(_)));
    per_applied(
        head,
        Rule::DecReq21,
        |applied| never && applied.trailing,
        |applied| {
            format!(
                "デコレータ {} の本体は、包んだ関数の呼び出しの後ろに、文を持つので、{} には、付けられない（{} は、never を返すので、後ろの文が、評価されない）",
                applied.decorator,
                site(head),
                head.unit.name
            )
        },
    )
}

/// DEC_REQ23
pub(crate) fn wrapped_value(head: &Head) -> Vec<LintError> {
    let valued = head.unit.returns.is_some();
    per_applied(
        head,
        Rule::DecReq23,
        |applied| valued && applied.quiet,
        |applied| {
            format!(
                "デコレータ {} の本体は、包んだ関数の呼び出しの例外を受けて、投げずに終わる道を持つので、{} には、付けられない（{} は、値を返すが、受けた後に、返す値がない）",
                applied.decorator,
                site(head),
                head.unit.name
            )
        },
    )
}
