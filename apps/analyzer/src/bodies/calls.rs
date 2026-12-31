//! 呼び出しと throw を写し、値を返さない式（never）を見分ける。

use super::*;

impl Body<'_> {
    /// 受ける側の型 `to` の位置に書いた値と、その入るアーム。
    pub(super) fn put(&self, atom: &tree::Atom, to: Option<&Type>) -> (Atom, Option<ArmRef>) {
        let mut atom = self.atom(atom);
        let arm = self.place(&mut atom, to);
        (atom, arm)
    }

    /// `taken` は、相手の引数の型。`checked` は、引数の型と数を、確かめるか。
    pub(super) fn args(
        &self,
        written: &[tree::Atom],
        params: &[String],
        taken: &dyn Fn(&str) -> Option<Type>,
        checked: bool,
    ) -> Vec<CallArg> {
        let extra = written.get(params.len());
        let mut params = params.iter();
        let found = written
            .iter()
            .map(|written| {
                let param = params.next();
                let to = param.and_then(|param| taken(param));
                let (value, arm) = self.put(written, to.as_ref());
                let key = self.rooting(&value);
                let key = key.map(|(root, _, path)| (root, path.to_vec()));
                let position = match (&self.subject, key) {
                    (Some(subject), Some(key)) if subject == &key => Position::Subject,
                    _ => Position::Arg,
                };
                if checked {
                    self.check(written, &value, to.as_ref(), position);
                }
                CallArg {
                    param: match param {
                        Some(param) => param.clone(),
                        None => MISSING_PARAM.to_string(),
                    },
                    value,
                    arm,
                }
            })
            .collect();
        if let (true, Some(extra)) = (checked, extra) {
            let message = "引数が、相手の引数より多い";
            self.mistake(Rule::TypeReq4, value_token(extra), message);
        }
        found
    }

    /// 宣言 `name` の、引数 `param` の型。
    pub(super) fn taken(&self, name: &str, param: &str) -> Option<Type> {
        let params = match self.firsts.get(name)? {
            Decl::Op(decl) => &decl.params,
            Decl::Read(decl) => &decl.params,
            Decl::Effect(decl) => &decl.params,
            Decl::Exception(decl) => &decl.params,
            _ => return None,
        };
        let found = params.iter().find(|each| each.name == param)?;
        Some(found.type_.clone())
    }

    /// 呼び出し先と、相手の引数の名前。
    pub(super) fn callee(&self, name: &Token) -> (Callee, Vec<String>) {
        let missing = || {
            let op = MISSING_FN.to_string();
            (Callee::Op(OpCallee { op }), Vec::new())
        };
        if self.wrapped == Some(name.text.as_str()) {
            return (Callee::Proceed(ProceedCallee {}), Vec::new());
        }
        self.called_name(name);
        let first = elements(&name.text).next().unwrap_or_default();
        if self.local(first).is_some() {
            return missing();
        }
        if let Some((sort, pointed)) = self.pointed(name) {
            let taken = match self.seen.get(&pointed) {
                Some(Seen::Op(params, _) | Seen::Taking(params)) => params.clone(),
                _ => Vec::new(),
            };
            if matches!(sort, Sort::Op | Sort::Read | Sort::Effect) {
                self.refer_whole(name.clone());
            }
            match sort {
                Sort::Op => return (Callee::Op(OpCallee { op: pointed }), taken),
                Sort::Read => return (Callee::Read(ReadCallee { read: pointed }), taken),
                Sort::Effect => {
                    let effect = EffectRef::Named(NamedEffect { effect: pointed });
                    return (Callee::Effect(EffectCallee { effect }), taken);
                }
                _ => {}
            }
        }
        if let (state, Some(operation)) = operated(name) {
            let shown = |entry: &&crate::headed::Entry| !self.names.hidden_from(self.file, entry);
            let found = target(self.names, &state, self.namespace, Place::State);
            if let Some(state) = found.filter(shown) {
                let taken = match operation {
                    Operation::Delete => Vec::new(),
                    _ => vec!["value".to_string()],
                };
                let before = elements(&name.text).count() - 1;
                self.refer(piece(name, 0, before), state);
                let state = fqn(&state.namespace, &state.name.text);
                let effect = EffectRef::Direct(DirectEffect { state, operation });
                return (Callee::Effect(EffectCallee { effect }), taken);
            }
        }
        missing()
    }

    pub(super) fn call(&self, call: &tree::Call) -> Call {
        let (callee, params) = self.callee(&call.name);
        if matches!(callee, Callee::Proceed(_)) {
            self.proceeded(call);
        }
        let taken = |param: &str| match &callee {
            Callee::Op(callee) => self.taken(&callee.op, param),
            Callee::Read(callee) => self.taken(&callee.read, param),
            Callee::Effect(callee) => match &callee.effect {
                EffectRef::Named(effect) => self.taken(&effect.effect, param),
                EffectRef::Direct(effect) => match self.firsts.get(&effect.state) {
                    Some(Decl::State(state)) => Some(state.element.clone()),
                    _ => None,
                },
            },
            Callee::Proceed(_) => None,
        };
        let checked = match &callee {
            Callee::Op(callee) => callee.op != MISSING_FN,
            Callee::Read(_) => true,
            Callee::Effect(callee) => match &callee.effect {
                EffectRef::Named(_) => true,
                // list の state の `put` と `delete` は、直には呼べない: 引数を、確かめない。
                EffectRef::Direct(effect) => !matches!(
                    (self.firsts.get(&effect.state), &effect.operation),
                    (Some(Decl::State(state)), Operation::Put | Operation::Delete)
                        if state.shape == StateShape::List
                ),
            },
            Callee::Proceed(_) => false,
        };
        let args = self.args(&call.args, &params, &taken, checked);
        let bound = match (&self.binding, &callee) {
            (Some(binding), Callee::Op(callee)) => binding.bound(self.namespace, &callee.op, &args),
            _ => Vec::new(),
        };
        if checked {
            let at = Token {
                text: call.name.text.clone(),
                range: call.range.clone(),
            };
            self.unfilled(&params, &taken, &args, &bound, at);
        }
        let wraps = !matches!(
            callee,
            Callee::Read(_) | Callee::Effect(_) | Callee::Proceed(_)
        );
        let place = (self.file, self.namespace);
        let decorators = applied_to_call(self.names, place, &call.decorators, wraps);
        Call {
            callee,
            args,
            bound,
            decorators,
            seen: None,
            span: self.span(&call.range),
        }
    }

    pub(super) fn throw(&self, throw: &tree::Throw) -> ThrowBody {
        let name = &throw.exception;
        let (exception, caught, params) = if self.local(&name.text) == Some(true) {
            self.refer_local(name.clone());
            (String::new(), Some(name.text.clone()), Vec::new())
        } else {
            match self.looked(name) {
                Looked::Decl(pointed) if pointed.sort == Sort::Exception => {
                    let params = match self.seen.get(&pointed.name) {
                        Some(Seen::Taking(params)) => params.clone(),
                        _ => Vec::new(),
                    };
                    self.refer_whole(name.clone());
                    (pointed.name, None, params)
                }
                looked => {
                    match looked {
                        Looked::Nothing => self.unfound(name),
                        Looked::Decl(_) => self.unaccepted(name),
                        Looked::Unsettled => {}
                    }
                    (MISSING_EXCEPTION.to_string(), None, Vec::new())
                }
            }
        };
        let checked = caught.is_none() && exception != MISSING_EXCEPTION;
        let taken = |param: &str| self.taken(&exception, param);
        if caught.is_some() && !throw.args.is_empty() {
            let message = format!("受けた例外 {} の throw に、引数は、書けない", name.text);
            self.mistake(Rule::WireReq16, name.clone(), &message);
        }
        let args = self.args(&throw.args, &params, &taken, checked);
        if checked {
            let at = Token {
                text: "throw".to_string(),
                range: throw.range.clone(),
            };
            self.unfilled(&params, &taken, &args, &[], at);
        }
        ThrowBody {
            exception,
            args,
            caught,
            span: self.span(&throw.range),
        }
    }

    pub(super) fn never_call(&self, call: &Call) -> bool {
        match &call.callee {
            Callee::Op(callee) => matches!(self.seen.get(&callee.op), Some(Seen::Op(_, true))),
            _ => false,
        }
    }

    pub(super) fn call_holds(&self, call: &Call) -> Holds {
        match &call.callee {
            Callee::Op(callee) => match self.firsts.get(&callee.op) {
                Some(Decl::Op(op)) => match &op.returns {
                    None => Holds::Void,
                    Some(Type::Never(_)) => Holds::Never,
                    Some(_) => Holds::Value,
                },
                _ => Holds::Unsettled,
            },
            Callee::Effect(_) => Holds::Void,
            Callee::Read(_) => Holds::Value,
            Callee::Proceed(_) => Holds::Unsettled,
        }
    }

    pub(super) fn match_holds(&self, found: &Match) -> Holds {
        let arms: Vec<Holds> = found
            .arms
            .iter()
            .map(|arm| match &arm.body {
                ArmBody::Throw(_) => Holds::Never,
                ArmBody::Call(body) => self.call_holds(&body.call),
                ArmBody::Atom(_) | ArmBody::None(_) => Holds::Value,
                ArmBody::Block(body) if body.never => Holds::Never,
                // `return` の、値のない式は、その式の誤り。`return` で終わらないブロックは、ブロックの形の誤り。
                ArmBody::Block(_) => Holds::Unsettled,
            })
            .collect();
        let has = |holds: Holds| arms.contains(&holds);
        if has(Holds::Value) {
            Holds::Value
        } else if has(Holds::Unsettled) {
            Holds::Unsettled
        } else if has(Holds::Void) {
            Holds::Void
        } else {
            Holds::Never
        }
    }

    pub(super) fn holds(&self, expr: &Expr) -> Holds {
        match expr {
            Expr::Call(expr) => self.call_holds(&expr.call),
            Expr::Match(expr) => self.match_holds(&expr.match_),
            Expr::Atom(_) => Holds::Value,
        }
    }

    /// ANALYZER_REQ99: `into` は、値を受ける先の呼び名。返らない式は、`rejects_never` が真のときだけ、誤り。
    pub(super) fn valued(
        &self,
        written: &tree::Expr,
        placed: &Expr,
        into: &str,
        rejects_never: bool,
    ) {
        let reason = match self.holds(placed) {
            Holds::Void => "値を持たない",
            Holds::Never if rejects_never => "決して返らない",
            _ => return,
        };
        let message = format!("{into}式は、{reason}");
        self.mistake(Rule::WireReq2, expr_token(written), &message);
    }

    pub(super) fn never_match(&self, found: &Match) -> bool {
        !found.arms.is_empty()
            && found.arms.iter().all(|arm| match &arm.body {
                ArmBody::Throw(_) => true,
                ArmBody::Call(body) => self.never_call(&body.call),
                ArmBody::Block(body) => body.never,
                ArmBody::Atom(_) | ArmBody::None(_) => false,
            })
    }

    pub(super) fn never_expr(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Call(expr) => self.never_call(&expr.call),
            Expr::Match(expr) => self.never_match(&expr.match_),
            Expr::Atom(_) => false,
        }
    }

    pub(super) fn never(&self, statements: &[Statement]) -> bool {
        match statements.last() {
            Some(Statement::Throw(_)) => true,
            Some(Statement::Call(last)) => self.never_call(&last.call),
            Some(Statement::Match(last)) => self.never_match(&last.match_),
            _ => false,
        }
    }
}
