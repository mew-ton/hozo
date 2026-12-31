//! op の `inferred` と `own` と `signature` の計算（ANALYZER_REQ70、ANALYZER_REQ71、ANALYZER_REQ72、ANALYZER_REQ73）。
mod seen;
mod signing;
mod signing_2;

use seen::*;
use signing_2::*;

mod flow;
mod layers;
mod outcome;

use std::collections::{HashMap, HashSet};

use hozo_ir::generated::{
    Application, ArmBody, Atom, Call, Callee, CatchMode, ClassifySubject, Decl, Decorator,
    DecoratorTarget, EffectRef, EffectState, Expr, Inferred, Match, MatchSubject, NamedEffect, Op,
    Operation, ReadRef, RelationKind, Signature, SignatureRelation, Statement, SuccessEffect,
    ThrowBody, ThrowsClause, Type,
};

use crate::bodies::{firsts, name_of, spaces};
use crate::built::MISSING_PREFIX;
use crate::carried::{brought, passed, Known};
use flow::{Flow, Paths};
use outcome::*;

/// 診断の文に書く、効果の名前: 効果の宣言の名前か、`state.操作`。
pub(crate) fn effect_name(effect: &EffectRef) -> String {
    match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    }
}

/// 診断の文に書く、効果の状態。
pub(crate) fn state_word(state: &EffectState) -> &'static str {
    match state {
        EffectState::Kept => "起きた（kept）",
        EffectState::Prevented => "起きていない（prevented）",
        EffectState::Unknown => "決まらない（unknown）",
    }
}

/// `throws` の節の言う状態と、`own` の状態が違う、最初の、例外と効果の組と、その二つの状態（ANALYZER_REQ97）。
pub(crate) fn contradicted(op: &Op) -> Option<(&str, &EffectRef, EffectState, &EffectState)> {
    let listed = op.throws.iter().flat_map(|clause| &clause.exceptions);
    listed.into_iter().find_map(|exception| {
        let said = declared_state(op, exception);
        if said == EffectState::Unknown {
            return None;
        }
        let pairs = op.own.relations.iter();
        let differs = pairs
            .filter(|pair| &pair.exception == exception)
            .find(|pair| pair.state != said)?;
        Some((exception.as_str(), &differs.effect, said, &differs.state))
    })
}

/// op の宣言の番号ごとの、op の名前空間でない名前空間から見た、その宣言の例外。
pub(crate) fn thrown_outside(decls: &[(usize, &str, Decl)]) -> HashMap<usize, Vec<String>> {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing::new(decls, &firsts, &known);
    let mut first = HashSet::new();
    let mut found = HashMap::new();
    for (order, space, decl) in decls {
        let leading = first.insert(name_of(decl).clone());
        let Decl::Op(op) = decl else { continue };
        let outcome = match (leading, signing.op(&op.name)) {
            (true, Some(pointed)) => signing.named_outcome(pointed, true),
            _ => signing.op_outcome(op, space, true, false),
        };
        found.insert(*order, outcome.exceptions);
    }
    found
}

/// 名前空間 `viewer` から見た、名前の指す op の `Signature`（ANALYZER_REQ106）。
pub(crate) fn seen_from(decls: &[(usize, &str, Decl)], viewer: &str) -> HashMap<String, Signature> {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing::new(decls, &firsts, &known);
    let mut found = HashMap::new();
    for (name, decl) in &firsts {
        let (Decl::Op(_), Some(op)) = (decl, signing.op(name)) else {
            continue;
        };
        let outside = signing
            .spaces
            .get(name)
            .is_some_and(|space| space != viewer);
        let reads = signing.named_reads(op);
        let outcome = signing.named_outcome(op, outside);
        let pure = signing.named_pure(op);
        found.insert(name.clone(), signature(reads, outcome, pure));
    }
    found
}

/// op の宣言に、`inferred` と `own` と `signature` を入れる。
pub(crate) fn sign(decls: &mut [(usize, &str, Decl)]) {
    let firsts = firsts(decls);
    let known = Known::new(decls);
    let mut signing = Signing::new(decls, &firsts, &known);
    let mut first = HashSet::new();
    for (_, space, decl) in decls.iter_mut() {
        let leading = first.insert(name_of(decl).clone());
        let Decl::Op(op) = decl else { continue };
        // 同じ名前の、後ろの宣言は、名前の指す先でない: 呼び出しの辺で戻れないので、循環の op でない。
        let pointed = signing.op(&op.name).filter(|_| leading);
        let cyclic = pointed.is_some() && signing.cyclic.contains(&op.name);
        let (reads, outcome, pure) = match pointed {
            Some(pointed) => (
                signing.named_reads(pointed),
                signing.named_outcome(pointed, false),
                signing.named_pure(pointed),
            ),
            None => {
                let reads = signing.op_reads(op, false);
                let outcome = signing.op_outcome(op, space, false, false);
                let pure = signing.op_pure(op, &reads, &outcome, false);
                (reads, outcome, pure)
            }
        };
        let inferred_reads = signing.inferred_reads(op, cyclic);
        let (inferred, own) = signing.own_outcome(op, space, cyclic);
        let mut own_reads = inferred_reads.clone();
        signing.listed_reads(&op.reads, &mut own_reads);
        let own_pure = own_reads.is_empty()
            && own.effects.is_empty()
            && signing.callees_pure(op, cyclic)
            && !signing.layered(op);
        op.inferred = Inferred {
            effects: inferred,
            reads: inferred_reads,
        };
        op.own = signature(own_reads, own, own_pure);
        op.signature = signature(reads, outcome, pure);
        if let Some(body) = &mut op.body {
            signing.see_layered(&mut body.statements, space);
        }
    }
}
