//! 宣言の出力が使う、別の名前空間か、別のプロジェクトの宣言（ANALYZER_REQ103）。

use std::collections::HashMap;

use hozo_ir::generated::{
    ArmBody, Call, Callee, Classify, ClassifySubject, DecidedBy, Decl, Exception, Expr, Match, Op,
    OpParam, Statement, ThrowBody, Type, Use,
};

/// 名前が指す宣言。同じ名前の宣言が、二つ以上あれば、最初のもの。
struct Known<'d> {
    first: HashMap<&'d str, (&'d str, &'d Decl)>,
}

/// 宣言一つの `uses` を、最初に出た順で、集める。
struct Found<'k, 'd> {
    known: &'k Known<'d>,
    /// 宣言の名前空間。
    space: &'d str,
    /// 指した宣言。同じ名前空間のものも含む。最初に出た順。
    reached: Vec<&'d Decl>,
    uses: Vec<Use>,
}

fn name(decl: &Decl) -> &str {
    match decl {
        Decl::Model(d) => &d.name,
        Decl::Scalar(d) => &d.name,
        Decl::Union(d) => &d.name,
        Decl::State(d) => &d.name,
        Decl::Exception(d) => &d.name,
        Decl::Effect(d) => &d.name,
        Decl::Read(d) => &d.name,
        Decl::Classify(d) => &d.name,
        Decl::Decorator(d) => &d.name,
        Decl::Op(d) => &d.name,
        Decl::Ambient(d) => &d.name,
    }
}

fn project(decl: &Decl) -> Option<i64> {
    match decl {
        Decl::Model(d) => d.project,
        Decl::Scalar(d) => d.project,
        Decl::Union(d) => d.project,
        Decl::State(d) => d.project,
        Decl::Exception(d) => d.project,
        Decl::Effect(d) => d.project,
        Decl::Read(d) => d.project,
        Decl::Classify(d) => d.project,
        Decl::Decorator(d) => d.project,
        Decl::Op(d) => d.project,
        Decl::Ambient(d) => d.project,
    }
}

fn slot(decl: &mut Decl) -> Option<&mut Vec<Use>> {
    match decl {
        Decl::Model(d) => Some(&mut d.uses),
        Decl::Scalar(d) => Some(&mut d.uses),
        Decl::Union(d) => Some(&mut d.uses),
        Decl::State(d) => Some(&mut d.uses),
        Decl::Exception(d) => Some(&mut d.uses),
        Decl::Effect(d) => Some(&mut d.uses),
        Decl::Read(d) => Some(&mut d.uses),
        Decl::Classify(d) => Some(&mut d.uses),
        Decl::Op(d) => Some(&mut d.uses),
        Decl::Decorator(_) | Decl::Ambient(_) => None,
    }
}

impl<'d> Known<'d> {
    fn op(&self, name: &str) -> Option<&'d Op> {
        match self.first.get(name) {
            Some((_, Decl::Op(op))) => Some(op),
            _ => None,
        }
    }

    fn exception(&self, name: &str) -> Option<&'d Exception> {
        match self.first.get(name) {
            Some((_, Decl::Exception(exception))) => Some(exception),
            _ => None,
        }
    }

    /// 例外を対象にする分類。
    fn exception_classify(&self, name: &str) -> Option<&'d Classify> {
        match self.first.get(name) {
            Some((_, Decl::Classify(classify))) => Some(classify)
                .filter(|classify| matches!(classify.subject, ClassifySubject::Exception(_))),
            _ => None,
        }
    }

    /// 述語で決まる分類。状態を対象にする分類は、除く（ANALYZER_REQ103）。
    fn predicate(&self, name: &str) -> Option<&'d Classify> {
        match self.first.get(name) {
            Some((_, Decl::Classify(classify))) => Some(classify).filter(|classify| {
                classify.decided_by == DecidedBy::Predicate
                    && !matches!(classify.subject, ClassifySubject::States(_))
            }),
            _ => None,
        }
    }
}

impl Found<'_, '_> {
    fn decl(&mut self, name: &str) {
        let Some(&(space, target)) = self.known.first.get(name) else {
            return;
        };
        if !self.reached.iter().any(|each| std::ptr::eq(*each, target)) {
            self.reached.push(target);
        }
        let project = project(target);
        let own = project.is_none() && space == self.space;
        if own || self.uses.iter().any(|used| used.decl == name) {
            return;
        }
        self.uses.push(Use {
            decl: name.to_string(),
            namespace: space.to_string(),
            project,
        });
    }

    fn type_(&mut self, type_: &Type) {
        match type_ {
            Type::Ref(reference) => self.decl(&reference.target),
            Type::Optional(optional) => self.type_(&optional.of),
            Type::Array(array) => self.type_(&array.of),
            Type::Case(case) => self.type_(&case.of),
            Type::Core(_) | Type::Literal(_) | Type::Never(_) => {}
        }
    }

    fn params(&mut self, params: &[OpParam]) {
        for param in params {
            self.type_(&param.type_);
        }
    }

    fn signature(&mut self, op: &Op) {
        self.params(&op.params);
        if let Some(returns) = &op.returns {
            self.type_(returns);
        }
    }

    /// 絞り込み型の、述語で決まる分類。
    fn narrowing(&mut self, type_: &Type) {
        let Type::Case(case) = type_ else { return };
        if let Some(classify) = self.known.predicate(&case.classify) {
            self.decl(&classify.name);
        }
    }

    fn call(&mut self, call: &Call) {
        let Callee::Op(callee) = &call.callee else {
            return;
        };
        if let Some(op) = self.known.op(&callee.op) {
            self.signature(op);
        }
    }

    /// `throw` が名指す例外と、その引数の型。受けた例外の投げ直しは、例外を名指さない。
    fn throw(&mut self, throw: &ThrowBody) {
        self.decl(&throw.exception);
        if let Some(exception) = self.known.exception(&throw.exception) {
            self.params(&exception.params);
        }
    }

    fn match_(&mut self, match_: &Match) {
        for arm in &match_.arms {
            match &arm.body {
                ArmBody::Call(called) => self.call(&called.call),
                ArmBody::Block(block) => {
                    self.statements(&block.statements);
                    if let Some(value) = &block.value {
                        self.expr(value);
                    }
                }
                ArmBody::Throw(thrown) => self.throw(thrown),
                ArmBody::Atom(_) | ArmBody::None(_) => {}
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(called) => self.call(&called.call),
            Expr::Match(matched) => self.match_(&matched.match_),
            Expr::Atom(_) => {}
        }
    }

    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::Val(val) => {
                    if let Some(expr) = &val.expr {
                        self.expr(expr);
                    }
                    if let Some(type_) = &val.type_ {
                        self.type_(type_);
                    }
                }
                Statement::Assign(assign) => self.expr(&assign.expr),
                Statement::Collect(collect) => self.expr(&collect.expr),
                Statement::Return(returned) => self.expr(&returned.expr),
                Statement::Call(called) => self.call(&called.call),
                Statement::Match(matched) => self.match_(&matched.match_),
                Statement::Disjoint(disjoint) => {
                    for arm in &disjoint.arms {
                        self.statements(&arm.statements);
                    }
                }
                Statement::For(each) => self.statements(&each.body),
                Statement::Try(tried) => {
                    self.statements(&tried.body);
                    self.statements(&tried.catch.body);
                }
                Statement::Throw(thrown) => self.throw(&thrown.throw),
            }
        }
    }

    /// 本体の `match` に使う、述語で決まる分類と、例外の分類のアームが受けるケースの例外。
    fn matched(&mut self, statements: &[Statement]) {
        let mut found = Vec::new();
        matches(statements, &mut found);
        for match_ in found {
            if let Some(classify) = self.known.predicate(&match_.classify) {
                self.decl(&classify.name);
            }
            let Some(classify) = self.known.exception_classify(&match_.classify) else {
                continue;
            };
            for arm in &match_.arms {
                for case in classify
                    .cases
                    .iter()
                    .filter(|case| arm.cases.contains(&case.name))
                {
                    for exception in case.exceptions.iter().flatten() {
                        self.decl(exception);
                    }
                }
            }
        }
    }

    /// 型か例外の宣言の中の型。
    fn inside(&mut self, decl: &Decl) {
        match decl {
            Decl::Model(model) => {
                for field in &model.fields {
                    self.type_(&field.type_);
                }
                if let Some(index) = &model.index {
                    self.type_(&index.key);
                    self.type_(&index.value);
                }
            }
            Decl::Scalar(scalar) => {
                if let Some(base) = &scalar.base {
                    self.type_(base);
                }
            }
            Decl::Union(union) => {
                for arm in &union.arms {
                    self.type_(&arm.type_);
                }
            }
            Decl::Exception(exception) => {
                self.params(&exception.params);
                if let Some(shape) = &exception.shape {
                    self.decl(shape);
                }
            }
            _ => {}
        }
    }

    fn of(&mut self, decl: &Decl) {
        match decl {
            Decl::Model(_) | Decl::Scalar(_) | Decl::Union(_) | Decl::Exception(_) => {
                self.inside(decl)
            }
            Decl::State(state) => self.type_(&state.type_),
            Decl::Read(read) => {
                self.params(&read.params);
                self.type_(&read.returns);
            }
            Decl::Effect(effect) => {
                self.params(&effect.params);
                for exception in &effect.throws {
                    self.decl(exception);
                }
                for param in &effect.params {
                    self.narrowing(&param.type_);
                }
            }
            Decl::Classify(classify) => {
                match &classify.subject {
                    ClassifySubject::Type(subject) => self.type_(&subject.type_),
                    ClassifySubject::Op(subject) => self.type_(&subject.type_),
                    ClassifySubject::States(_) | ClassifySubject::Exception(_) => {}
                }
                for case in &classify.cases {
                    for typing in &case.as_ {
                        self.type_(&typing.type_);
                    }
                }
            }
            Decl::Op(op) => {
                self.signature(op);
                for exception in &op.signature.exceptions {
                    self.decl(exception);
                }
                match &op.body {
                    Some(body) => {
                        self.statements(&body.statements);
                        self.matched(&body.statements);
                        // 本体で作る値と読む値の型は、指した型の中を辿った先にもある
                        let mut next = 0;
                        while let Some(&decl) = self.reached.get(next) {
                            self.inside(decl);
                            next += 1;
                        }
                    }
                    None => {
                        if let Some(returns) = &op.returns {
                            self.narrowing(returns);
                        }
                    }
                }
            }
            Decl::Decorator(_) | Decl::Ambient(_) => {}
        }
    }
}

/// 文の並びの中の `match`。ブロックの中のものも、含む。
fn matches<'s>(statements: &'s [Statement], found: &mut Vec<&'s Match>) {
    let expr = |expr: &'s Expr, found: &mut Vec<&'s Match>| {
        if let Expr::Match(matched) = expr {
            arms(&matched.match_, found);
        }
    };
    for statement in statements {
        match statement {
            Statement::Val(val) => {
                if let Some(value) = &val.expr {
                    expr(value, found);
                }
            }
            Statement::Assign(assign) => expr(&assign.expr, found),
            Statement::Collect(collect) => expr(&collect.expr, found),
            Statement::Return(returned) => expr(&returned.expr, found),
            Statement::Match(matched) => arms(&matched.match_, found),
            Statement::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    matches(&arm.statements, found);
                }
            }
            Statement::For(each) => matches(&each.body, found),
            Statement::Try(tried) => {
                matches(&tried.body, found);
                matches(&tried.catch.body, found);
            }
            Statement::Call(_) | Statement::Throw(_) => {}
        }
    }
}

/// `match` と、そのアームのブロックの中の `match`。
fn arms<'s>(match_: &'s Match, found: &mut Vec<&'s Match>) {
    found.push(match_);
    for arm in &match_.arms {
        if let ArmBody::Block(block) = &arm.body {
            matches(&block.statements, found);
            if let Some(Expr::Match(matched)) = &block.value {
                arms(&matched.match_, found);
            }
        }
    }
}

/// 宣言ごとの `uses` を埋める。別のプロジェクトから読んだ宣言は、空のまま。
pub(crate) fn fill(decls: &mut [(usize, &str, Decl)]) {
    let found: Vec<Vec<Use>> = {
        let mut first = HashMap::new();
        for (_, space, decl) in decls.iter() {
            first.entry(name(decl)).or_insert((*space, decl));
        }
        let known = Known { first };
        decls
            .iter()
            .map(|(_, space, decl)| {
                let mut found = Found {
                    known: &known,
                    space,
                    reached: Vec::new(),
                    uses: Vec::new(),
                };
                if project(decl).is_none() {
                    found.of(decl);
                }
                found.uses
            })
            .collect()
    };
    for ((_, _, decl), uses) in decls.iter_mut().zip(found) {
        if let Some(slot) = slot(decl) {
            *slot = uses;
        }
    }
}
