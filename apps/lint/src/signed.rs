//! 段 `signed`: op 一つの頭を単位に、節と、付けたデコレータが運ぶものを確かめる。

use std::collections::HashSet;

use hozo_ir::generated::{
    Application, Callee, CatchMode, Decl, Decorator, EffectRef, EffectState, MatchSubject,
    NamedEffect, Op, Operation, Program, ReadRef, RelationKind, StateShape, Statement, Type,
    UnionVariant,
};
use hozo_runtime::Error;

use crate::generated::{LintError, Rule, SignedCalls};
use crate::{cycles, error, find, walk};

/// 名前空間の順、その中は宣言の順に、op ごとに、判定を呼ぶ（LINT_REQ3）。
pub(crate) fn signed(calls: &dyn SignedCalls, program: &Program) -> Result<Vec<LintError>, Error> {
    let mut errors = Vec::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            let Decl::Op(unit) = decl else {
                continue;
            };
            errors.extend(calls.valid_carried_effects(program, unit)?);
            errors.extend(calls.valid_carried_reads(program, unit)?);
            errors.extend(calls.valid_effect_operations(program, unit)?);
            errors.extend(calls.valid_declared_effects(program, unit)?);
            errors.extend(calls.valid_declared_reads(program, unit)?);
            errors.extend(calls.valid_throws_once(program, unit)?);
            errors.extend(calls.valid_relation_holder(program, unit)?);
            errors.extend(calls.valid_relation_kind(program, unit)?);
            errors.extend(calls.valid_ignores(program, unit)?);
            errors.extend(calls.valid_recovery(program, unit)?);
            errors.extend(calls.valid_catches(program, unit)?);
            errors.extend(calls.valid_single_catch(program, unit)?);
            errors.extend(calls.valid_decorator_reach(program, unit)?);
            errors.extend(calls.valid_never_wrap(program, unit)?);
            errors.extend(calls.valid_value_wrap(program, unit)?);
        }
    }
    Ok(errors)
}

/// op に付けた適用と、その運ぶ宣言（付けた順）。運ぶ宣言のない適用は、除く。
fn carriers<'a>(program: &'a Program, unit: &'a Op) -> Vec<(&'a Application, &'a Decorator)> {
    let applications = unit.decorators.iter();
    applications
        .filter_map(|application| Some((application, find::carrier(program, application)?)))
        .collect()
}

/// 名前 `name` の宣言を持つ名前空間の名前。
fn home<'a>(program: &'a Program, name: &str) -> Option<&'a str> {
    find::placed(program, name).map(|(namespace, _)| namespace)
}

/// 適用の `@名前`。
fn applied(application: &Application) -> String {
    let short = application.decorator.rsplit('.').next();
    format!("@{}", short.unwrap_or(&application.decorator))
}

/// 適用が運ぶ効果: 引数で渡した名前は、その名前の効果。名前だけの union は、そのメンバー。
fn brought_effects(
    program: &Program,
    application: &Application,
    carrier: &Decorator,
) -> Vec<EffectRef> {
    let mut found = Vec::new();
    for effect in &carrier.effects {
        let passed = match effect {
            EffectRef::Named(named) if named.effect.starts_with("$param:") => {
                find::substituted(&named.effect, &application.args)
            }
            _ => {
                found.push(effect.clone());
                continue;
            }
        };
        for name in passed {
            let members = match find::decl(program, name) {
                Some(Decl::Union(union)) if union.variant == UnionVariant::Set => union
                    .members
                    .iter()
                    .map(|each| each.target.as_str())
                    .collect(),
                _ => vec![name],
            };
            found.extend(members.into_iter().map(|effect| {
                EffectRef::Named(NamedEffect {
                    effect: effect.to_string(),
                })
            }));
        }
    }
    found
}

/// 効果の持ち主の名前空間: 宣言した効果は、その宣言の名前空間。直に書いた効果は、その状態の名前空間。
fn owner<'a>(program: &'a Program, effect: &EffectRef) -> Option<&'a str> {
    home(program, effect_name(effect))
}

/// STATE_REQ2: 適用が運ぶ効果と、`halts` の効果のうち、持ち主が、op の名前空間でないもの。位置は、その適用。
/// 前の適用が運んだ効果は、数えない。
pub(crate) fn foreign_effects(program: &Program, unit: &Op) -> Vec<LintError> {
    let Some(own) = home(program, &unit.name) else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    let mut seen = Vec::new();
    for (application, carrier) in carriers(program, unit) {
        for effect in brought_effects(program, application, carrier) {
            if seen.contains(&effect) {
                continue;
            }
            let foreign = owner(program, &effect).filter(|owner| *owner != own);
            if let Some(owner) = foreign {
                let message = format!(
                    "{} は、op {} に、効果 {} を運ぶが、{} は、名前空間 {owner} の持ち主でない",
                    applied(application),
                    unit.name,
                    find::effect_text(&effect),
                    unit.name
                );
                errors.push(error(Rule::StateReq2, &application.span, message));
            }
            seen.push(effect);
        }
        let halting = carrier
            .catches
            .iter()
            .filter(|each| each.mode == CatchMode::Halts);
        for halts in halting.filter_map(|each| each.halts.as_ref()) {
            for name in find::substituted(halts, &application.args) {
                let Some(owner) = home(program, name) else {
                    continue;
                };
                if owner != own {
                    let message = format!(
                        "{} は、効果 {name} を起こすが、{} は、名前空間 {owner} の持ち主でない",
                        applied(application),
                        unit.name
                    );
                    errors.push(error(Rule::StateReq2, &application.span, message));
                }
            }
        }
    }
    errors
}

/// READS_REQ1: 適用が運ぶ `reads` の状態と read のうち、op の名前空間のものでないもの。位置は、その適用。
/// 前の適用が運んだものは、数えない。
pub(crate) fn foreign_reads(program: &Program, unit: &Op) -> Vec<LintError> {
    let Some(own) = home(program, &unit.name) else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for (application, carrier) in carriers(program, unit) {
        let names = carrier.reads.iter().flat_map(|read| match read {
            ReadRef::Direct(direct) => find::substituted(&direct.state, &application.args),
            ReadRef::Named(named) => vec![named.read.as_str()],
        });
        for name in names {
            if !seen.insert(name) {
                continue;
            }
            let Some((owner, decl)) = find::placed(program, name) else {
                continue;
            };
            if owner != own {
                let message = format!(
                    "{} は、op {} に、別の名前空間の {} {name} を、reads として運ぶ（デコレータの処理が読めるのは、付けた op の名前空間の状態だけ）",
                    applied(application),
                    unit.name,
                    find::kind(decl)
                );
                errors.push(error(Rule::ReadsReq1, &application.span, message));
            }
        }
    }
    errors
}

/// STATE_REQ1: `effects` の節に、直に書いた、`single` の状態への、`put` でない操作。
pub(crate) fn unshaped(program: &Program, unit: &Op) -> Vec<LintError> {
    let mut errors = Vec::new();
    for effect in &unit.effects {
        let EffectRef::Direct(direct) = effect else {
            continue;
        };
        let Some(state) = find::state(program, &direct.state) else {
            continue;
        };
        if state.shape != StateShape::Single || direct.operation == Operation::Put {
            continue;
        }
        let message = format!(
            "状態 {} は single で、{} は、できない（single にできるのは、put だけ）",
            state.name,
            find::operation(&direct.operation)
        );
        errors.push(error(Rule::StateReq1, &unit.span, message));
    }
    errors
}

/// 本体か `calls` の節が、代わりの名前を呼ぶ op か。その op の、算出した分と、デコレータを当てる前の型は、欠けている。
fn partial(unit: &Op) -> bool {
    let written = unit
        .body
        .iter()
        .flat_map(|body| walk::seen(&body.statements).calls);
    let mut callees = written.map(|call| &call.callee).chain(&unit.calls);
    callees.any(|callee| matches!(callee, Callee::Op(callee) if find::missing(&callee.op)))
}

/// 効果の、宣言の名前。直に書いた効果は、その状態の名前。
fn effect_name(effect: &EffectRef) -> &str {
    match effect {
        EffectRef::Named(named) => &named.effect,
        EffectRef::Direct(direct) => &direct.state,
    }
}

/// 本体か `calls` の節から、効果と、読む状態を、欠けずに算出した op か。循環の op は、算出しない。
fn inferring(program: &Program, unit: &Op) -> bool {
    let wired = unit.body.is_some() || !unit.calls.is_empty();
    wired && !partial(unit) && !cycles::cyclic(program, unit)
}

/// EFF_REQ2: `effects` の節に書いた効果のうち、算出した分にないもの。効果ごとに一つ。
pub(crate) fn extra_effects(program: &Program, unit: &Op) -> Vec<LintError> {
    if unit.effects.is_empty() || !inferring(program, unit) {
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

/// READS_REQ2: `reads` の節に書いた状態（read は、その宛先）のうち、算出した分にないもの。状態ごとに一つ。
pub(crate) fn extra_reads(program: &Program, unit: &Op) -> Vec<LintError> {
    if unit.reads.is_empty() || !inferring(program, unit) {
        return Vec::new();
    }
    let states = unit.reads.iter().filter_map(|read| match read {
        ReadRef::Direct(direct) => Some(direct.state.as_str()),
        ReadRef::Named(named) => find::read(program, &named.read)?.state.as_deref(),
    });
    let mut seen = HashSet::new();
    let mut errors = Vec::new();
    for state in states {
        let inferred = unit.inferred.reads.iter().any(|read| read == state);
        if inferred || !seen.insert(state) {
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

/// REL_REQ1: `throws` の節の、二度目からの例外。
pub(crate) fn thrown_twice(unit: &Op) -> Vec<LintError> {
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

/// REL_REQ2: 効果を持たない op の、`prevents` か `keeps` を持つ `throws` の節。op ごとに一つ。
pub(crate) fn unrelated(unit: &Op) -> Vec<LintError> {
    let related = unit.throws.iter().any(|each| !each.relations.is_empty());
    if !related || !unit.signature.effects.is_empty() || partial(unit) {
        return Vec::new();
    }
    let message = format!(
        "{} は、効果を持たないので、throws の prevents と keeps に、意味がない",
        unit.name
    );
    vec![error(Rule::RelReq2, &unit.span, message)]
}

/// REL_REQ4: `prevents` と `keeps` の両方を持つ節。節ごとに一つ。
pub(crate) fn mixed_relations(unit: &Op) -> Vec<LintError> {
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

/// DEC_REQ4: 値を返す op に付けた、`ignores` を持つデコレータの適用。適用ごとに一つ。
pub(crate) fn ignoring(program: &Program, unit: &Op) -> Vec<LintError> {
    if unit.returns.is_none() {
        return Vec::new();
    }
    let ignores = |carrier: &Decorator| {
        let mut modes = carrier.catches.iter().map(|each| &each.mode);
        modes.any(|mode| *mode == CatchMode::Ignores)
    };
    carriers(program, unit)
        .into_iter()
        .filter(|(_, carrier)| ignores(carrier))
        .map(|(application, _)| {
            let message = format!(
                "{} は、ignores を持つので、値を返す op {} には、付けられない",
                applied(application),
                unit.name
            );
            error(Rule::DecReq4, &application.span, message)
        })
        .collect()
}

/// 適用が、`catches` で受ける例外: 適用、受け方、例外の名前。
fn caught<'a>(
    program: &'a Program,
    unit: &'a Op,
) -> Vec<(&'a Application, &'a CatchMode, &'a str)> {
    let mut found = Vec::new();
    for (application, carrier) in carriers(program, unit) {
        for clause in &carrier.catches {
            for exception in &clause.exceptions {
                for name in find::substituted(exception, &application.args) {
                    found.push((application, &clause.mode, name));
                }
            }
        }
    }
    found
}

/// DEC_REQ5: `recovers` で受ける例外のうち、デコレータを当てる前の型で、起きたときの状態が `kept` でない効果を持つもの。
pub(crate) fn unknown_recovery(program: &Program, unit: &Op) -> Vec<LintError> {
    let mut errors = Vec::new();
    for (application, mode, name) in caught(program, unit) {
        if *mode != CatchMode::Recovers {
            continue;
        }
        let pairs = unit.own.relations.iter();
        let lost: Vec<String> = pairs
            .filter(|pair| pair.exception == name && pair.state != EffectState::Kept)
            .map(|pair| find::effect_text(&pair.effect))
            .collect();
        if lost.is_empty() {
            continue;
        }
        let message = format!(
            "{} が {name} を吸収すると、{} の効果 {} が、成功したときに、起きたか、決まらなくなる",
            applied(application),
            unit.name,
            lost.join("、")
        );
        errors.push(error(Rule::DecReq5, &application.span, message));
    }
    errors
}

/// DEC_REQ14: `catches` で受ける例外のうち、デコレータを当てる前の型が、投げないもの。
pub(crate) fn unthrown(program: &Program, unit: &Op) -> Vec<LintError> {
    if partial(unit) {
        return Vec::new();
    }
    caught(program, unit)
        .into_iter()
        .filter(|(_, _, name)| !find::missing(name))
        .filter(|(_, _, name)| !unit.own.exceptions.iter().any(|thrown| thrown == name))
        .map(|(application, _, name)| {
            let message = format!(
                "{} は {name} を吸収するが、{} は、デコレータを当てる前に {name} を投げない",
                applied(application),
                unit.name
            );
            error(Rule::DecReq14, &application.span, message)
        })
        .collect()
}

/// DEC_REQ29: 前に書いた適用が `catches` で受ける例外を、`catches` で受ける適用。適用ごとに一つ。
pub(crate) fn caught_again(program: &Program, unit: &Op) -> Vec<LintError> {
    let mut errors = Vec::new();
    let mut before: Vec<&str> = Vec::new();
    for (application, carrier) in carriers(program, unit) {
        let exceptions = carrier.catches.iter().flat_map(|each| &each.exceptions);
        let mut own: Vec<&str> = Vec::new();
        for name in exceptions.flat_map(|each| find::substituted(each, &application.args)) {
            if !own.contains(&name) {
                own.push(name);
            }
        }
        let again: Vec<&str> = own
            .iter()
            .copied()
            .filter(|name| before.contains(name))
            .collect();
        if !again.is_empty() {
            let message = format!(
                "{} は {} を受けるが、{} に付けた、前のデコレータも、同じ例外を受ける（デコレータは、どれも、元の関数だけを見る）",
                applied(application),
                again.join("、"),
                unit.name
            );
            errors.push(error(Rule::DecReq29, &application.span, message));
        }
        before.extend(own);
    }
    errors
}

/// DEC_REQ20: 別の名前空間で宣言した、本体を持つデコレータの本体が触れるもののうち、op の名前空間の配線から、呼べないもの:
/// `export` のない op、read、効果、状態、状態の分類。適用ごとに一つ。
pub(crate) fn unreachable(program: &Program, unit: &Op) -> Vec<LintError> {
    let Some(own) = home(program, &unit.name) else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    for (application, carrier) in carriers(program, unit) {
        let Some(body) = &carrier.body else {
            continue;
        };
        if home(program, &carrier.name) == Some(own) {
            continue;
        }
        let seen = walk::seen(&body.statements);
        let mut touched: Vec<String> = Vec::new();
        let mut touch = |what: String| {
            if !touched.contains(&what) {
                touched.push(what);
            }
        };
        for call in &seen.calls {
            match &call.callee {
                Callee::Op(callee) => {
                    if let Some((namespace, Decl::Op(op))) = find::placed(program, &callee.op) {
                        if !op.exported && namespace != own {
                            touch(format!("export のない op {}", op.name));
                        }
                    }
                }
                Callee::Read(callee) => {
                    if home(program, &callee.read) != Some(own) {
                        touch(format!("read {}", callee.read));
                    }
                }
                Callee::Effect(callee) => {
                    touch(format!("効果 {}", find::effect_text(&callee.effect)));
                }
                Callee::Proceed(_) => {}
            }
        }
        for state in seen.atoms.iter().flat_map(|atom| walk::states(atom)) {
            touch(format!("状態 {state}"));
        }
        for match_ in &seen.matches {
            if matches!(match_.subject, MatchSubject::Classify(_)) {
                touch(format!("状態の分類 {}", match_.classify));
            }
        }
        if touched.is_empty() {
            continue;
        }
        let message = format!(
            "デコレータ {} の本体は、名前空間 {own} の配線からは、呼べないものに触れているので、op {} には、付けられない: {}",
            carrier.name,
            unit.name,
            touched.join("、")
        );
        errors.push(error(Rule::DecReq20, &application.span, message));
    }
    errors
}

/// 包んだ関数の呼び出しを持つ文の後ろに、文があるか。後ろには、`try` のブロックと、`match` のアームのブロックの中の後ろと、
/// その文の後ろを含む。
fn trailing(statements: &[Statement]) -> bool {
    for (index, statement) in statements.iter().enumerate() {
        let (blocks, held) = match statement {
            Statement::Try(x) => (vec![x.body.as_slice()], walk::proceeds(&x.body)),
            _ => (
                walk::arm_blocks(statement),
                walk::proceeds(std::slice::from_ref(statement)),
            ),
        };
        if blocks.into_iter().any(trailing) {
            return true;
        }
        if held {
            return index + 1 < statements.len();
        }
    }
    false
}

/// DEC_REQ21: `never` を返す op に付けた、包んだ関数の呼び出しの後ろに文を持つデコレータの適用。適用ごとに一つ。
pub(crate) fn wrapped_never(program: &Program, unit: &Op) -> Vec<LintError> {
    if !matches!(unit.returns, Some(Type::Never(_))) {
        return Vec::new();
    }
    carriers(program, unit)
        .into_iter()
        .filter(|(_, carrier)| {
            let body = carrier.body.as_ref();
            body.is_some_and(|body| trailing(&body.statements))
        })
        .map(|(application, carrier)| {
            let message = format!(
                "デコレータ {} の本体は、包んだ関数の呼び出しの後ろに、文を持つので、never を返す op {} には、付けられない（後ろの文が、評価されない）",
                carrier.name,
                unit.name
            );
            error(Rule::DecReq21, &application.span, message)
        })
        .collect()
}

/// 包んだ関数の呼び出しで始まる `try` のうち、`catch` のブロックが「返らない」でないものが、文の並びの中にあるか。
fn quiet_catch(statements: &[Statement]) -> bool {
    let seen = walk::seen(statements);
    seen.statements.iter().any(|statement| {
        let Statement::Try(tried) = statement else {
            return false;
        };
        let wraps = matches!(
            tried.body.first(),
            Some(Statement::Call(first)) if matches!(first.call.callee, Callee::Proceed(_))
        );
        wraps && !tried.catch.never
    })
}

/// DEC_REQ23: 値を返す op に付けた、包んだ関数の例外を受けて、「返らない」でない `catch` を持つデコレータの適用。適用ごとに一つ。
pub(crate) fn wrapped_value(program: &Program, unit: &Op) -> Vec<LintError> {
    if unit.returns.is_none() {
        return Vec::new();
    }
    carriers(program, unit)
        .into_iter()
        .filter(|(_, carrier)| {
            let body = carrier.body.as_ref();
            body.is_some_and(|body| quiet_catch(&body.statements))
        })
        .map(|(application, carrier)| {
            let message = format!(
                "デコレータ {} の本体は、包んだ関数の呼び出しの例外を受けて、投げずに終わる道を持つので、値を返す op {} には、付けられない（受けた後に、返す値がない）",
                carrier.name,
                unit.name
            );
            error(Rule::DecReq23, &application.span, message)
        })
        .collect()
}
