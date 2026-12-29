//! `export` の見せ方（NS_REQ6）と、デコレータの引数に渡した、別の名前空間の op（NS_REQ4）。

mod shown;
mod visibility;

use hozo_ir::generated::{
    ArmBody, Atom, Call, CallArg, Callee, CaseKind, ClassifySubject, Decl, EffectRef, EffectTarget,
    Expr, Match, MatchSubject, ParamType, Program, ReadRef, Statement, ThrowBody, Type, Wiring,
};

use crate::generated::{LintError, Rule};
use crate::{error, find};

use visibility::*;

/// `export` の宣言 `unit` が、別のプロジェクトに見せる宣言のうち、`export` のないもの。位置は、`export` のない宣言。
///
/// - 数えるのは、`export` を書ける種類の宣言（op、model、scalar、union、exception、classify、decorator）。語彙の宣言と、
///   その場で書いた model は、数えない。
/// - IR で、`unit` より前にある `export` の宣言が見せる宣言は、数えない。
/// - 別のプロジェクトの宣言は、数えない（LINT_REQ4）。
pub(crate) fn unexported(program: &Program, unit: &Decl) -> Vec<LintError> {
    if exported(unit) != Some(true) {
        return Vec::new();
    }
    let mut errors = Vec::new();
    for (name, how) in shown(program, unit).found {
        let Some(hidden) = find::decl(program, &name) else {
            continue;
        };
        if exported(hidden) != Some(false)
            || find::vocabulary(hidden)
            || find::foreign(hidden)
            || shown_before(program, unit, &name)
        {
            continue;
        }
        errors.push(error(
            Rule::NsReq6,
            find::span(hidden),
            format!(
                "{kind} {name} に export がない: export の {} {} が、別のプロジェクトに見せている（{how}）",
                find::kind(unit),
                find::name(unit),
                kind = find::kind(hidden),
            ),
        ));
    }
    errors
}

/// 宣言 `unit` に付けた適用の引数と、名前付きデコレータの宣言 `unit` が固定した引数に渡した op のうち、別の名前空間の、
/// `export` のないもの。位置は、その適用（固定した引数は、名前付きデコレータの宣言）。
///
/// 名前付きデコレータを指す適用の引数は、その宣言が固定したものなので、適用の側では、見ない。
pub(crate) fn hidden_arguments(program: &Program, unit: &Decl) -> Vec<LintError> {
    let Some((from, _)) = find::placed(program, find::name(unit)) else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    let mut check = |args: &[hozo_ir::generated::Arg], at: &hozo_ir::generated::Span| {
        for name in args.iter().flat_map(|arg| find::targets(&arg.value)) {
            let Some((owner, Decl::Op(op))) = find::placed(program, name) else {
                continue;
            };
            if op.exported || owner == from {
                continue;
            }
            errors.push(error(
                Rule::NsReq4,
                at,
                format!(
                    "op {name} は、名前空間 {owner} の内部の op で、別の名前空間 {from} からは、デコレータの引数に渡せない（渡せるようにするには、export を付ける）"
                ),
            ));
        }
    };
    if let Decl::Decorator(decorator) = unit {
        if let Some(alias) = &decorator.alias {
            check(&alias.args, &decorator.span);
        }
    }
    for site in find::sites(unit) {
        for application in site.applications.iter().filter(|each| each.via.is_none()) {
            check(&application.args, &application.span);
        }
    }
    errors
}
