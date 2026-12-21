//! `read fn` と `effect fn` に、デコレータが運ぶ呼び出しの相手の作用（DEC_REQ28）。

use hozo_ir::generated::{
    Application, Callee, CarriedCall, CarriedFrom, Decl, EffectRef, OpParam, Program,
};

use crate::generated::{LintError, Rule};
use crate::{error, find};

/// 呼び出しの相手が持つ作用。
#[derive(Default)]
struct Acts {
    exceptions: Vec<String>,
    effects: Vec<EffectRef>,
    reads: Vec<String>,
}

/// 運ばれた呼び出しのうち、相手が、付け先の持てない作用を持つもの。位置は、運んだ適用。
///
/// - `read fn`: 相手が、例外か効果を持つ。
/// - `effect fn`: 相手が、読む状態か効果を持つ。付け先の宛先を当てはめた `implicit effect fn` そのものは、効果に数えない。
///
/// 相手の宣言がない呼び出しと、運んだ適用が見つからない呼び出しは、見ない。
pub(crate) fn unfit(program: &Program, unit: &Decl) -> Vec<LintError> {
    let (calls, applications, params, read) = match unit {
        Decl::Read(x) => (&x.carried.calls, &x.decorators, &x.params, true),
        Decl::Effect(x) => (&x.carried.calls, &x.decorators, &x.params, false),
        _ => return Vec::new(),
    };
    let mut errors = Vec::new();
    for call in calls {
        let Some(acts) = acts(program, call) else {
            continue;
        };
        let mut held = Vec::new();
        if read && !acts.exceptions.is_empty() {
            held.push(format!("例外 {}", acts.exceptions.join("、")));
        }
        if !read && !acts.reads.is_empty() {
            held.push(format!("読む状態 {}", acts.reads.join("、")));
        }
        if !acts.effects.is_empty() {
            let effects: Vec<String> = acts.effects.iter().map(effect_text).collect();
            held.push(format!("効果 {}", effects.join("、")));
        }
        let Some(application) = origin(applications, params, call) else {
            continue;
        };
        if held.is_empty() {
            continue;
        }
        let limit = if read {
            "read fn は、例外も効果も持たない"
        } else {
            "effect fn に運べるのは、読む状態も、ほかの効果も持たない相手"
        };
        errors.push(error(
            Rule::DecReq28,
            &application.span,
            format!(
                "{} {} に運ばれた呼び出しの相手 {} は、{} を持つ（{limit}）",
                find::kind(unit),
                find::name(unit),
                callee_text(&call.callee),
                held.join("、")
            ),
        ));
    }
    errors
}

/// 運ばれた呼び出しの相手が持つ作用。相手の宣言がなければ `None`。
fn acts(program: &Program, call: &CarriedCall) -> Option<Acts> {
    match &call.callee {
        Callee::Op(callee) => {
            let op = find::op(program, &callee.op)?;
            Some(Acts {
                exceptions: op.signature.exceptions.clone(),
                effects: op.signature.effects.clone(),
                reads: op.signature.reads.clone(),
            })
        }
        Callee::Read(callee) => {
            let read = find::read(program, &callee.read)?;
            Some(Acts {
                reads: read.state.iter().cloned().collect(),
                ..Acts::default()
            })
        }
        Callee::Effect(callee) => Some(Acts {
            effects: if call.target.is_some() {
                Vec::new()
            } else {
                vec![callee.effect.clone()]
            },
            ..Acts::default()
        }),
        Callee::Proceed(_) => None,
    }
}

/// 呼び出しを運んだ適用。
fn origin<'a>(
    applications: &'a [Application],
    params: &'a [OpParam],
    call: &CarriedCall,
) -> Option<&'a Application> {
    let (applications, index) = match &call.from {
        CarriedFrom::Decl(from) => (applications, from.index),
        CarriedFrom::Param(from) => {
            let param = params.iter().find(|param| param.name == from.param)?;
            (param.decorators.as_slice(), from.index)
        }
    };
    applications.get(usize::try_from(index).ok()?)
}

fn callee_text(callee: &Callee) -> String {
    match callee {
        Callee::Op(callee) => callee.op.clone(),
        Callee::Read(callee) => callee.read.clone(),
        Callee::Effect(callee) => effect_text(&callee.effect),
        Callee::Proceed(_) => "包んだ関数".to_string(),
    }
}

fn effect_text(effect: &EffectRef) -> String {
    match effect {
        EffectRef::Named(named) => named.effect.clone(),
        EffectRef::Direct(direct) => {
            format!("{}.{}", direct.state, find::operation(&direct.operation))
        }
    }
}
