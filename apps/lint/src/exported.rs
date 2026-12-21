//! `export` の見せ方（NS_REQ6）と、デコレータの引数に渡した、別の名前空間の op（NS_REQ4）。

use hozo_ir::generated::{
    ArgValue, ArmBody, Atom, Call, CallArg, Callee, CaseKind, ClassifySubject, Decl, EffectRef,
    EffectTarget, Expr, Match, MatchSubject, ParamType, Program, ReadRef, Statement, ThrowBody,
    Type, Wiring,
};

use crate::generated::{LintError, Rule};
use crate::{error, find};

/// `export` の宣言 `unit` が、別のプロジェクトに見せる宣言のうち、`export` のないもの。位置は、`export` のない宣言。
///
/// - 数えるのは、`export` を書ける種類の宣言（op、model、scalar、union、exception、classify、decorator）。語彙の宣言と、
///   その場で書いた model は、数えない。
/// - IR で、`unit` より前にある `export` の宣言が見せる宣言は、数えない。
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

/// 宣言に `export` があるか。`export` を書けない種類の宣言は、`None`。
fn exported(decl: &Decl) -> Option<bool> {
    match decl {
        Decl::Op(x) => Some(x.exported),
        Decl::Model(x) => Some(x.exported),
        Decl::Scalar(x) => Some(x.exported),
        Decl::Union(x) => Some(x.exported),
        Decl::Exception(x) => Some(x.exported),
        Decl::Classify(x) => Some(x.exported),
        Decl::Decorator(x) => Some(x.exported),
        _ => None,
    }
}

/// IR で、`unit` より前にある `export` の宣言のどれかが、FQN `name` の宣言を見せるか。
fn shown_before(program: &Program, unit: &Decl, name: &str) -> bool {
    program
        .namespaces
        .iter()
        .flat_map(|namespace| &namespace.decls)
        .take_while(|decl| *decl != unit)
        .filter(|decl| exported(decl) == Some(true))
        .any(|decl| {
            shown(program, decl)
                .found
                .iter()
                .any(|(found, _)| found == name)
        })
}

/// 宣言一つが見せる宣言: FQN と、見せ方。見つけた順で、同じ FQN は、最初の見せ方だけ。
struct Shown<'a> {
    program: &'a Program,
    found: Vec<(String, String)>,
}

/// `export` の宣言 `decl` が見せる宣言。
fn shown<'a>(program: &'a Program, decl: &Decl) -> Shown<'a> {
    let mut shown = Shown {
        program,
        found: Vec::new(),
    };
    match decl {
        Decl::Op(op) => {
            for param in &op.params {
                shown.type_(&param.type_, "引数の型");
            }
            if let Some(returns) = &op.returns {
                shown.type_(returns, "戻り値の型");
            }
            for exception in &op.signature.exceptions {
                shown.add(exception, "例外");
            }
            for application in &op.decorators {
                let Some(decorator) = find::decorator(program, &application.decorator) else {
                    continue;
                };
                for clause in &decorator.outer_throws {
                    for exception in &clause.exceptions {
                        for name in substituted(exception, &application.args) {
                            shown.add(name, "外から見た例外");
                        }
                    }
                }
            }
            shown.effects(&op.signature.effects);
            for state in &op.signature.reads {
                shown.state(state, &format!("読む状態 {state} の型"));
            }
        }
        Decl::Model(model) => {
            for field in &model.fields {
                shown.type_(&field.type_, &format!("フィールド {} の型", field.name));
            }
            if let Some(index) = &model.index {
                shown.type_(&index.key, "インデックスのキーの型");
                shown.type_(&index.value, "インデックスの値の型");
            }
            if let Some(extends) = &model.extends {
                shown.add(&extends.base, "元の model");
            }
        }
        Decl::Scalar(scalar) => {
            if let Some(base) = &scalar.base {
                shown.type_(base, "元の型");
            }
        }
        Decl::Union(union) => {
            for arm in &union.arms {
                shown.type_(&arm.type_, &format!("アーム {} の型", arm.name));
            }
            for member in &union.members {
                shown.add(&member.target, "要素");
            }
        }
        Decl::Exception(exception) => {
            for param in &exception.params {
                shown.type_(&param.type_, &format!("引数 {} の型", param.name));
            }
            if let Some(shape) = &exception.shape {
                shown.reference(shape, "形の型");
            }
            shown.body(exception.body.as_ref());
        }
        Decl::Classify(classify) => {
            match &classify.subject {
                ClassifySubject::Type(subject) => shown.type_(&subject.type_, "対象の型"),
                ClassifySubject::Op(subject) => shown.add(&subject.op, "対象の op"),
                ClassifySubject::States(subject) => {
                    for state in &subject.states {
                        shown.state(state, &format!("対象の状態 {state} の型"));
                    }
                }
                ClassifySubject::Exception(_) => {}
            }
            for case in &classify.cases {
                for typing in &case.as_ {
                    shown.type_(&typing.type_, &format!("ケース {} の as の型", case.name));
                }
                for exception in case.exceptions.iter().flatten() {
                    shown.add(exception, &format!("ケース {} の例外", case.name));
                }
            }
        }
        Decl::Decorator(decorator) => {
            for param in &decorator.params {
                match &param.type_ {
                    ParamType::Type(typed) => {
                        for type_ in &typed.types {
                            shown.type_(type_, &format!("引数 {} の型", param.name));
                        }
                    }
                    ParamType::Any(any) => {
                        if let Some(case) = &any.case {
                            shown.case(case, &format!("引数 {} の case of ", param.name));
                        }
                    }
                }
            }
            for case in &decorator.case_targets {
                shown.case(case, "付ける先の case of ");
            }
            for clause in decorator.throws.iter().chain(&decorator.outer_throws) {
                for exception in &clause.exceptions {
                    shown.add(exception, "throws の例外");
                }
            }
            for clause in &decorator.catches {
                for exception in &clause.exceptions {
                    shown.add(exception, "catches の例外");
                }
            }
            shown.effects(&decorator.effects);
            for read in &decorator.reads {
                match read {
                    ReadRef::Named(named) => shown.read(&named.read),
                    ReadRef::Direct(direct) => {
                        shown.state(&direct.state, &format!("読む状態 {} の型", direct.state));
                    }
                }
            }
            shown.body(decorator.body.as_ref());
            if let Some(alias) = &decorator.alias {
                shown.add(&alias.target, "別名が指すデコレータ");
            }
        }
        Decl::State(_) | Decl::Effect(_) | Decl::Read(_) | Decl::Ambient(_) => {}
    }
    shown
}

/// デコレータの節に書いた例外の名前 `name` が指す例外: 引数の名前（`$param:` で始まる）なら、適用が、その引数に渡した名前。
fn substituted<'a>(name: &'a str, args: &'a [hozo_ir::generated::Arg]) -> Vec<&'a str> {
    let Some(param) = name.strip_prefix("$param:") else {
        return vec![name];
    };
    args.iter()
        .filter(|arg| arg.param == param)
        .flat_map(|arg| targets(&arg.value))
        .collect()
}

/// 引数の値が指す宣言の FQN。
fn targets(value: &ArgValue) -> Vec<&str> {
    match value {
        ArgValue::Ref(value) => vec![value.target.as_str()],
        ArgValue::Refs(value) => value.targets.iter().map(String::as_str).collect(),
        ArgValue::List(value) => value.items.iter().flat_map(targets).collect(),
        ArgValue::Literal(_) | ArgValue::Variant(_) | ArgValue::Case(_) => Vec::new(),
    }
}

impl Shown<'_> {
    fn add(&mut self, name: &str, how: &str) {
        if !self.found.iter().any(|(found, _)| found == name) {
            self.found.push((name.to_string(), how.to_string()));
        }
    }

    /// 型が名指しする宣言。その場で書いた model は、フィールドの型を数える。
    fn type_(&mut self, type_: &Type, how: &str) {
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

    fn reference(&mut self, target: &str, how: &str) {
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

    fn state(&mut self, state: &str, how: &str) {
        let program = self.program;
        if let Some(state) = find::state(program, state) {
            self.type_(&state.type_, how);
        }
    }

    fn case(&mut self, case: &CaseKind, how: &str) {
        if let Some(classify) = &case.classify {
            self.add(classify, &format!("{how}の分類"));
        }
        if let Some(subject) = &case.subject {
            self.type_(subject, &format!("{how}の型"));
        }
    }

    /// 効果が書き込む状態の型と、遷移の分類と、行の遷移の分類と、行の引数の型。
    fn effects(&mut self, effects: &[EffectRef]) {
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
    fn read(&mut self, name: &str) {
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
    fn body(&mut self, body: Option<&Wiring>) {
        if let Some(body) = body {
            self.statements(&body.statements);
        }
    }

    fn statements(&mut self, statements: &[Statement]) {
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

    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(x) => self.call(&x.call),
            Expr::Match(x) => self.match_(&x.match_),
            Expr::Atom(x) => self.atom(&x.atom),
        }
    }

    fn match_(&mut self, match_: &Match) {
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

    fn call(&mut self, call: &Call) {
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

    fn throw(&mut self, throw: &ThrowBody) {
        self.add(&throw.exception, "本体が名指しする例外");
        self.args(&throw.args);
    }

    fn args(&mut self, args: &[CallArg]) {
        for arg in args {
            self.atom(&arg.value);
            self.arm(arg.arm.as_ref());
        }
    }

    fn arm(&mut self, arm: Option<&hozo_ir::generated::ArmRef>) {
        if let Some(arm) = arm {
            self.add(&arm.union, "本体が、アームの値を作る union");
        }
    }

    fn atom(&mut self, atom: &Atom) {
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
        for name in args.iter().flat_map(|arg| targets(&arg.value)) {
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
