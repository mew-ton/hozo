use super::*;

pub(super) fn decorator_of(tree: &Tree) -> Option<&DecoratorDecl> {
    match tree {
        Tree::Decorator(decl) => Some(decl),
        _ => None,
    }
}

pub(super) fn bind_of(tree: &Tree) -> Option<&BindDecl> {
    match tree {
        Tree::Bind(decl) => Some(decl),
        _ => None,
    }
}

/// 宣言一つの、名前を読む所。
pub(super) struct Site<'a> {
    pub(super) names: &'a Names,
    pub(super) clauses: Clauses<'a>,
    /// 節の名前の、最初の要素になる、引数の名前。
    pub(super) own: Vec<String>,
}

impl Site<'_> {
    pub(super) fn namespace(&self) -> &str {
        self.clauses.namespace
    }

    pub(super) fn param(&self, param: &DecoratorParam, rest: bool) -> Param {
        let (type_, optional) = match &param.type_ {
            tree::ParamType::Any(any) => {
                let (of, case) = match &any.kind {
                    KindRef::Case(kind) => (
                        AnyOf::Case,
                        Some(case_kind(self.names, self.namespace(), kind)),
                    ),
                    KindRef::Word(word) | KindRef::Function(word, _) => {
                        let of = match word.text.as_str() {
                            "exception" => AnyOf::Exception,
                            "effect" => AnyOf::Effect,
                            "state" => AnyOf::State,
                            "op" => AnyOf::Op,
                            "model" => AnyOf::Model,
                            "ambient" => AnyOf::Ambient,
                            // 文法が、ほかの語を、通さない
                            _ => AnyOf::Variant,
                        };
                        (of, None)
                    }
                };
                // `on` は、効果の引数の制約
                let on = any.on.as_ref().filter(|_| of == AnyOf::Effect).map(|at| {
                    let (state, operation) = operated(at);
                    EffectOn {
                        state: match target(self.names, &state, self.namespace(), Place::State) {
                            Some(state) => fqn(&state.namespace, &state.name.text),
                            None => MISSING_STATE.to_string(),
                        },
                        // 文法が、最後の要素を、操作に限る
                        operation: operation.unwrap_or(hozo_ir::generated::Operation::Delete),
                    }
                });
                let ambient = any.of.as_ref().map(|expr| {
                    let place = Place::ParamType;
                    lowered(self.names, expr, self.namespace(), place, MISSING_TYPE)
                });
                let type_ = ParamType::Any(AnyParam {
                    of,
                    on,
                    case,
                    ambient,
                });
                (type_, any.optional.is_some())
            }
            tree::ParamType::Types(exprs) => {
                let mut optional = false;
                let types = exprs
                    .iter()
                    .map(|expr| {
                        let place = Place::ParamType;
                        match lowered(self.names, expr, self.namespace(), place, MISSING_TYPE) {
                            Type::Optional(inner) => {
                                optional = true;
                                inner.of
                            }
                            other => other,
                        }
                    })
                    .collect();
                (ParamType::Type(TypeParam { types }), optional)
            }
        };
        Param {
            name: param.name.text.clone(),
            type_,
            optional: optional && !rest,
            rest,
        }
    }

    /// 最初の要素が、引数の名前なら、`$param:` の綴り。
    pub(super) fn own(&self, name: &Token) -> Option<String> {
        let first = elements(&name.text).next()?;
        let own = self.own.iter().any(|own| own == first);
        own.then(|| format!("$param:{first}"))
    }

    pub(super) fn exceptions(&self, listed: &[Token]) -> Vec<String> {
        let opened = self.clauses.opened;
        let each = listed.iter().flat_map(|name| match self.own(name) {
            Some(own) => vec![own],
            None => opened.exceptions(name, self.namespace()),
        });
        each.collect()
    }

    pub(super) fn catches(&self, clause: &tree::CatchesClause) -> CatchesClause {
        let halts = clause.target.as_ref().map(|name| {
            let effect = || match self.clauses.pointed(name) {
                Some((Sort::Effect, effect)) => effect,
                _ => MISSING_EFFECT.to_string(),
            };
            self.own(name).unwrap_or_else(effect)
        });
        CatchesClause {
            exceptions: self.exceptions(&clause.exceptions),
            mode: match clause.handling.text.as_str() {
                "recovers" => CatchMode::Recovers,
                "halts" => CatchMode::Halts,
                _ => CatchMode::Ignores,
            },
            halts,
        }
    }

    pub(super) fn params(
        &self,
        params: &[DecoratorParam],
        rest: Option<&DecoratorParam>,
    ) -> Vec<Param> {
        let listed = params.iter().map(|param| self.param(param, false));
        listed
            .chain(rest.map(|param| self.param(param, true)))
            .collect()
    }
}

/// 節の並びから組む項目。
#[derive(Default)]
pub(super) struct Carried {
    pub(super) throws: Vec<ThrowsClause>,
    pub(super) outer_throws: Vec<ThrowsClause>,
    pub(super) catches: Vec<CatchesClause>,
    pub(super) reads: Vec<ReadRef>,
    pub(super) effects: Vec<EffectRef>,
    pub(super) implicit_calls: Vec<hozo_ir::generated::Callee>,
}

pub(super) fn carried(site: &Site<'_>, clauses: &[Clause]) -> Carried {
    let mut found = Carried::default();
    for clause in clauses {
        match clause {
            Clause::Throws(clause) => {
                let throws = ThrowsClause {
                    exceptions: site.exceptions(&clause.exceptions),
                    relations: relations(clause),
                };
                match clause.outer {
                    Some(_) => found.outer_throws.push(throws),
                    None => found.throws.push(throws),
                }
            }
            Clause::Catches(clause) => found.catches.push(site.catches(clause)),
            Clause::Reads(listed) => listed.iter().for_each(|name| {
                let read = match site.own(name) {
                    Some(state) => ReadRef::Direct(DirectRead { state }),
                    None => site.clauses.read(name),
                };
                once(&mut found.reads, read);
            }),
            Clause::Effects(listed) => {
                found
                    .effects
                    .extend(listed.iter().flat_map(|name| match site.own(name) {
                        Some(effect) => vec![EffectRef::Named(NamedEffect { effect })],
                        None => site.clauses.effects(name),
                    }))
            }
            Clause::ImplicitCalls(_, listed) => listed
                .iter()
                .for_each(|name| once(&mut found.implicit_calls, site.clauses.callee(name))),
            // デコレータの節には、ない
            Clause::Calls(_) => {}
        }
    }
    found
}

pub(super) fn decorator_target(word: &str) -> DecoratorTarget {
    match word {
        "op" => DecoratorTarget::Op,
        "field" => DecoratorTarget::Field,
        "state" => DecoratorTarget::State,
        "exception" => DecoratorTarget::Exception,
        "scalar" => DecoratorTarget::Scalar,
        "model" => DecoratorTarget::Model,
        "union" => DecoratorTarget::Union,
        "effect" => DecoratorTarget::Effect,
        "read" => DecoratorTarget::Read,
        "param" => DecoratorTarget::Param,
        "classify" => DecoratorTarget::Classify,
        "ambient" => DecoratorTarget::Ambient,
        "call" => DecoratorTarget::Call,
        // 文法が、ほかの語を、通さない
        _ => DecoratorTarget::Decorator,
    }
}
