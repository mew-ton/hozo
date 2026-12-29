use super::*;

impl Shown<'_> {
    pub(super) fn add(&mut self, name: &str, how: &str) {
        if !self.found.iter().any(|(found, _)| found == name) {
            self.found.push((name.to_string(), how.to_string()));
        }
    }

    /// 型が名指しする宣言。その場で書いた model は、フィールドの型を数える。
    pub(super) fn type_(&mut self, type_: &Type, how: &str) {
        match type_ {
            Type::Ref(reference) => self.reference(&reference.target, how),
            Type::Optional(optional) => self.type_(&optional.of, how),
            Type::Array(array) => self.type_(&array.of, how),
            Type::Case(case) => {
                self.type_(&case.of, how);
                self.add(&case.classify, &format!("{how}を絞り込む分類"));
            }
            Type::Core(_) | Type::Literal(_) | Type::Never(_) => {}
        }
    }

    pub(super) fn reference(&mut self, target: &str, how: &str) {
        let program = self.program;
        match find::model(program, target) {
            Some(model) if model.synthesized_from.is_some() => {
                for field in &model.fields {
                    self.type_(
                        &field.type_,
                        &format!("{how}の、フィールド {} の型", field.name),
                    );
                }
            }
            _ => self.add(target, how),
        }
    }

    pub(super) fn state(&mut self, state: &str, how: &str) {
        let program = self.program;
        if let Some(state) = find::state(program, state) {
            self.type_(&state.type_, how);
        }
    }

    pub(super) fn case(&mut self, case: &CaseKind, how: &str) {
        if let Some(classify) = &case.classify {
            self.add(classify, &format!("{how}の分類"));
        }
        if let Some(subject) = &case.subject {
            self.type_(subject, &format!("{how}の型"));
        }
    }

    /// 効果が書き込む状態の型と、遷移の分類と、行の遷移の分類と、行の引数の型。
    pub(super) fn effects(&mut self, effects: &[EffectRef]) {
        let program = self.program;
        for effect in effects {
            let named = match effect {
                EffectRef::Direct(direct) => {
                    let state = &direct.state;
                    self.state(state, &format!("効果が書き込む状態 {state} の型"));
                    continue;
                }
                EffectRef::Named(named) => named,
            };
            let Some(declared) = find::effect(program, &named.effect) else {
                continue;
            };
            for state in declared.writes.iter().flatten() {
                self.state(state, &format!("効果が書き込む状態 {state} の型"));
            }
            let name = &named.effect;
            if let Some(EffectTarget::Transition(transition)) = &declared.target {
                self.add(&transition.of, &format!("効果 {name} の遷移の分類"));
            }
            if let Some(row) = &declared.row {
                if let Some(classify) = &row.classify {
                    self.add(classify, &format!("効果 {name} の行の遷移の分類"));
                }
                for param in declared
                    .params
                    .iter()
                    .filter(|param| param.name == row.param)
                {
                    self.type_(&param.type_, &format!("効果 {name} の行の引数の型"));
                }
            }
        }
    }

    /// read の、引数と結果の型と、読む状態の型。
    pub(super) fn read(&mut self, name: &str) {
        let program = self.program;
        let Some(read) = find::read(program, name) else {
            return;
        };
        for param in &read.params {
            self.type_(
                &param.type_,
                &format!("read {name} の引数 {} の型", param.name),
            );
        }
        self.type_(&read.returns, &format!("read {name} の結果の型"));
        if let Some(state) = &read.state {
            self.state(state, &format!("read {name} が読む状態 {state} の型"));
        }
    }

    /// 本体が、じかに名指しする宣言。本体が呼ぶ op の中は、数えない。
    ///
    /// 値の型は、`val` の型と、並びのリテラルの型と、`match` の絞り込みの型から数える。`for` の変数と `??` の型は、並びと左の値が
    /// 見せる。アームの値を作る union は、呼び出しと `throw` の引数と、レコードのフィールドから数える。`val`、代入、`collect`、
    /// `return`、並びの要素、`??` のものは、入れる先の `val` か、並びか、左の値の型が見せる。
    pub(super) fn body(&mut self, body: Option<&Wiring>) {
        if let Some(body) = body {
            self.statements(&body.statements);
        }
    }

    pub(super) fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::Val(x) => {
                    if let Some(type_) = &x.type_ {
                        self.type_(type_, "本体の値の型");
                    }
                    if let Some(expr) = &x.expr {
                        self.expr(expr);
                    }
                }
                Statement::Assign(x) => self.expr(&x.expr),
                Statement::Collect(x) => self.expr(&x.expr),
                Statement::Return(x) => self.expr(&x.expr),
                Statement::Call(x) => self.call(&x.call),
                Statement::Match(x) => self.match_(&x.match_),
                Statement::Disjoint(x) => {
                    for arm in &x.arms {
                        self.statements(&arm.statements);
                    }
                }
                Statement::For(x) => {
                    self.atom(&x.of);
                    self.statements(&x.body);
                }
                Statement::Try(x) => {
                    self.statements(&x.body);
                    self.statements(&x.catch.body);
                }
                Statement::Throw(x) => self.throw(&x.throw),
            }
        }
    }

    pub(super) fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(x) => self.call(&x.call),
            Expr::Match(x) => self.match_(&x.match_),
            Expr::Atom(x) => self.atom(&x.atom),
        }
    }

    pub(super) fn match_(&mut self, match_: &Match) {
        self.add(&match_.classify, "本体の match / catch の分類");
        if let MatchSubject::Value(subject) = &match_.subject {
            self.atom(&subject.atom);
        }
        for arm in &match_.arms {
            for narrowed in &arm.narrowed {
                self.type_(&narrowed.type_, "本体の値の型");
            }
            match &arm.body {
                ArmBody::Call(x) => self.call(&x.call),
                ArmBody::Atom(x) => self.atom(&x.atom),
                ArmBody::Throw(x) => self.throw(x),
                ArmBody::Block(x) => {
                    self.statements(&x.statements);
                    if let Some(value) = &x.value {
                        self.expr(value);
                    }
                }
                ArmBody::None(_) => {}
            }
        }
    }

    pub(super) fn call(&mut self, call: &Call) {
        let program = self.program;
        self.args(&call.args);
        match &call.callee {
            Callee::Op(callee) => self.add(&callee.op, "本体が呼ぶ op"),
            Callee::Read(callee) => self.read(&callee.read),
            Callee::Effect(callee) => {
                self.effects(std::slice::from_ref(&callee.effect));
                if let EffectRef::Named(named) = &callee.effect {
                    let name = &named.effect;
                    for param in find::effect(program, name).iter().flat_map(|x| &x.params) {
                        self.type_(
                            &param.type_,
                            &format!("本体が呼ぶ効果 {name} の引数 {} の型", param.name),
                        );
                    }
                }
            }
            Callee::Proceed(_) => {}
        }
    }

    pub(super) fn throw(&mut self, throw: &ThrowBody) {
        self.add(&throw.exception, "本体が名指しする例外");
        self.args(&throw.args);
    }

    pub(super) fn args(&mut self, args: &[CallArg]) {
        for arg in args {
            self.atom(&arg.value);
            self.arm(arg.arm.as_ref());
        }
    }

    pub(super) fn arm(&mut self, arm: Option<&hozo_ir::generated::ArmRef>) {
        if let Some(arm) = arm {
            self.add(&arm.union, "本体が、アームの値を作る union");
        }
    }

    pub(super) fn atom(&mut self, atom: &Atom) {
        let program = self.program;
        match atom {
            Atom::State(x) => {
                self.state(&x.state, &format!("本体が触れる状態 {} の型", x.state));
            }
            Atom::Ambient(x) => {
                if let Some(Decl::Ambient(ambient)) = find::decl(program, &x.ambient) {
                    self.type_(
                        &ambient.type_,
                        &format!("本体が読む ambient {} の型", x.ambient),
                    );
                }
            }
            Atom::Caught(x) => {
                for exception in &x.exceptions {
                    self.add(exception, "本体が名指しする例外");
                }
            }
            Atom::Record(x) => {
                for field in &x.fields {
                    self.atom(&field.value);
                    self.arm(field.arm.as_ref());
                }
            }
            Atom::List(x) => {
                self.type_(&x.type_, "本体の値の型");
                for item in &x.items {
                    self.atom(&item.value);
                }
            }
            Atom::Coalesce(x) => {
                self.atom(&x.value);
                self.atom(&x.fallback);
            }
            Atom::Name(_) | Atom::Literal(_) | Atom::None(_) => {}
        }
    }
}
