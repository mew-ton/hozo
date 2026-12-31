//! デコレータが運ぶものの IR（ANALYZER_REQ63）。

use std::collections::HashMap;

use hozo_ir::generated::{
    Application, ArgValue, Callee, CarriedCall, CarriedFrom, Decl, DeclOrigin, Decorator,
    DecoratorTarget, DirectRead, EffectRef, EffectTarget, NamedEffect, OpParam, ParamOrigin,
    ReadRef, UnionVariant,
};

use crate::built::MISSING_STATE;
use crate::docs::MISSING_DECL;
use crate::ops::once;
use crate::unions::MISSING_EFFECT;

/// 名前の指す宣言のうち、運ぶものを決めるのに要るもの。
enum Pointed {
    State,
    Effect,
    /// `implicit` を書いた read。
    ImplicitRead,
    /// `implicit` を書いた effect。
    ImplicitEffect,
    /// 名前だけの union の、メンバーの `target`。
    Names(Vec<String>),
    Other,
}

/// 宣言の `name` から、先頭の宣言と、同じ名前のデコレータの宣言（書いた順）。
pub(crate) struct Known {
    firsts: HashMap<String, Pointed>,
    decorators: HashMap<String, Vec<Decorator>>,
}

impl Known {
    pub(crate) fn new(decls: &[(usize, &str, Decl)]) -> Known {
        let mut known = Known {
            firsts: HashMap::new(),
            decorators: HashMap::new(),
        };
        for (_, _, decl) in decls {
            let (name, pointed) = match decl {
                Decl::State(decl) => (&decl.name, Pointed::State),
                Decl::Effect(decl) if decl.implicit => (&decl.name, Pointed::ImplicitEffect),
                Decl::Effect(decl) => (&decl.name, Pointed::Effect),
                Decl::Read(decl) if decl.implicit => (&decl.name, Pointed::ImplicitRead),
                Decl::Union(decl) if decl.variant == UnionVariant::Set => {
                    let members = decl.members.iter();
                    let targets = members.map(|member| member.target.clone()).collect();
                    (&decl.name, Pointed::Names(targets))
                }
                Decl::Decorator(decl) => {
                    let same = known.decorators.entry(decl.name.clone()).or_default();
                    same.push(decl.clone());
                    (&decl.name, Pointed::Other)
                }
                Decl::Scalar(decl) => (&decl.name, Pointed::Other),
                Decl::Model(decl) => (&decl.name, Pointed::Other),
                Decl::Union(decl) => (&decl.name, Pointed::Other),
                Decl::Exception(decl) => (&decl.name, Pointed::Other),
                Decl::Classify(decl) => (&decl.name, Pointed::Other),
                Decl::Ambient(decl) => (&decl.name, Pointed::Other),
                Decl::Read(decl) => (&decl.name, Pointed::Other),
                Decl::Op(decl) => (&decl.name, Pointed::Other),
            };
            known.firsts.entry(name.clone()).or_insert(pointed);
        }
        known
    }

    /// 種類 `kind` の要素に付けた適用の、運ぶ宣言。
    pub(crate) fn carrier(
        &self,
        application: &Application,
        kind: &DecoratorTarget,
    ) -> Option<&Decorator> {
        let same = self.decorators.get(&application.decorator)?;
        match application.via {
            Some(_) => same.first(),
            None => same.iter().find(|decl| decl.targets.contains(kind)),
        }
    }

    /// 呼び出しに付けた適用の、運ぶ宣言のうち、層になる `decorator fn`。
    pub(crate) fn layer(&self, application: &Application) -> Option<&Decorator> {
        let carrier = self.carrier(application, &DecoratorTarget::Op)?;
        carrier.fn_.then_some(carrier)
    }

    fn state(&self, name: &str) -> String {
        match self.firsts.get(name) {
            Some(Pointed::State) => name.to_string(),
            _ => MISSING_STATE.to_string(),
        }
    }

    fn effect(&self, name: &str) -> String {
        match self.firsts.get(name) {
            Some(Pointed::Effect | Pointed::ImplicitEffect) => name.to_string(),
            _ => MISSING_EFFECT.to_string(),
        }
    }

    pub(crate) fn effects(&self, name: &str) -> Vec<String> {
        match self.firsts.get(name) {
            Some(Pointed::Names(members)) => {
                members.iter().map(|member| self.effect(member)).collect()
            }
            _ => vec![self.effect(name)],
        }
    }
}

/// 引数の値が挙げる、宣言の名前。名前を挙げない値は、代わり一つ。
fn named(value: &ArgValue) -> Vec<String> {
    match value {
        ArgValue::List(list) => list.items.iter().flat_map(named).collect(),
        ArgValue::Ref(value) => vec![value.target.clone()],
        ArgValue::Refs(value) => value.targets.clone(),
        _ => vec![MISSING_DECL.to_string()],
    }
}

/// `$param:名前` の綴りの、引数の値の名前。
pub(crate) fn passed(application: &Application, spelled: &str) -> Option<Vec<String>> {
    let param = spelled.strip_prefix("$param:")?;
    let args = application.args.iter().filter(|arg| arg.param == param);
    Some(args.flat_map(|arg| named(&arg.value)).collect())
}

/// op の宣言か、呼び出しに付けた適用が運ぶ、`reads` と `effects`。
pub(crate) fn brought(known: &Known, decorators: &[Application]) -> (Vec<ReadRef>, Vec<EffectRef>) {
    let mut reads = Vec::new();
    let mut effects = Vec::new();
    for application in decorators {
        let Some(carrier) = known.carrier(application, &DecoratorTarget::Op) else {
            continue;
        };
        for read in &carrier.reads {
            let names = match read {
                ReadRef::Direct(read) => passed(application, &read.state),
                ReadRef::Named(_) => None,
            };
            match names {
                Some(names) => names.iter().for_each(|name| {
                    let state = known.state(name);
                    once(&mut reads, ReadRef::Direct(DirectRead { state }));
                }),
                None => once(&mut reads, read.clone()),
            }
        }
        for effect in &carrier.effects {
            let names = match effect {
                EffectRef::Named(effect) => passed(application, &effect.effect),
                EffectRef::Direct(_) => None,
            };
            match names {
                Some(names) => {
                    names
                        .iter()
                        .flat_map(|name| known.effects(name))
                        .for_each(|effect| {
                            once(&mut effects, EffectRef::Named(NamedEffect { effect }))
                        })
                }
                None => once(&mut effects, effect.clone()),
            }
        }
    }
    (reads, effects)
}

/// 適用 `application` が、op に、`reads` か `effects` を、一つ以上運ぶか。
pub(crate) fn brings(known: &Known, application: &Application) -> bool {
    let (reads, effects) = brought(known, std::slice::from_ref(application));
    !reads.is_empty() || !effects.is_empty()
}

/// 宣言に、当てはめる項目: read の `state`、effect の `target` と `writes`。
#[derive(Default)]
struct Host {
    state: Option<String>,
    target: Option<EffectTarget>,
    writes: Option<Vec<String>>,
}

/// 宣言と引数に付けた適用が運ぶ、呼び出し。
fn calls(
    known: &Known,
    kind: &DecoratorTarget,
    decorators: &[Application],
    params: &[OpParam],
    host: &Host,
) -> Vec<CarriedCall> {
    let on_decl = decorators.iter().enumerate().map(|(index, application)| {
        let from = CarriedFrom::Decl(DeclOrigin {
            index: index as i64,
        });
        (application, kind, from)
    });
    let on_params = params.iter().flat_map(|param| {
        let applied = param.decorators.iter().enumerate();
        applied.map(|(index, application)| {
            let from = CarriedFrom::Param(ParamOrigin {
                param: param.name.clone(),
                index: index as i64,
            });
            (application, &DecoratorTarget::Param, from)
        })
    });
    let mut found = Vec::new();
    for (application, kind, from) in on_decl.chain(on_params) {
        let Some(carrier) = known.carrier(application, kind) else {
            continue;
        };
        for callee in &carrier.implicit_calls {
            let pointed = match callee {
                Callee::Read(callee) => known.firsts.get(&callee.read),
                Callee::Effect(callee) => match &callee.effect {
                    EffectRef::Named(effect) => known.firsts.get(&effect.effect),
                    EffectRef::Direct(_) => None,
                },
                _ => None,
            };
            let read = matches!(pointed, Some(Pointed::ImplicitRead));
            let effect = matches!(pointed, Some(Pointed::ImplicitEffect));
            found.push(CarriedCall {
                callee: callee.clone(),
                from: from.clone(),
                state: host.state.clone().filter(|_| read),
                target: host.target.clone().filter(|_| effect),
                writes: host.writes.clone().filter(|_| effect),
            });
        }
    }
    found
}

/// op、read、effect の宣言の `carried` を埋める。
pub(crate) fn carry(decls: &mut [(usize, &str, Decl)]) {
    let known = Known::new(decls);
    for (_, _, decl) in decls {
        match decl {
            Decl::Op(decl) => {
                let (reads, effects) = brought(&known, &decl.decorators);
                decl.carried.reads = reads;
                decl.carried.effects = effects;
                let host = Host::default();
                let kind = DecoratorTarget::Op;
                decl.carried.calls = calls(&known, &kind, &decl.decorators, &decl.params, &host);
            }
            Decl::Read(decl) => {
                let host = Host {
                    state: decl.state.clone(),
                    ..Host::default()
                };
                let kind = DecoratorTarget::Read;
                decl.carried.calls = calls(&known, &kind, &decl.decorators, &decl.params, &host);
            }
            Decl::Effect(decl) => {
                let host = Host {
                    target: decl.target.clone(),
                    writes: decl.writes.clone(),
                    ..Host::default()
                };
                let kind = DecoratorTarget::Effect;
                decl.carried.calls = calls(&known, &kind, &decl.decorators, &decl.params, &host);
            }
            _ => {}
        }
    }
}
