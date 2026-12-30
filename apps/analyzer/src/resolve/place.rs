use super::*;

impl Place {
    /// この位置が、種類 `sort` の宣言を、受け付けるか。`implicit` は、その宣言に、`implicit` が付くか。
    pub(crate) fn accepts(self, sort: Sort, implicit: bool) -> bool {
        match self {
            Place::Type => matches!(sort, Sort::Model | Sort::Scalar | Sort::Arms),
            Place::ScalarBase => sort == Sort::Scalar,
            Place::ModelBase => sort == Sort::Model,
            Place::Thrown => matches!(sort, Sort::Exception | Sort::Names),
            Place::Halted => sort == Sort::Effect,
            Place::Effect => matches!(sort, Sort::Effect | Sort::Names),
            Place::Read => matches!(sort, Sort::Read | Sort::State),
            Place::Decorator => sort == Sort::Decorator,
            Place::Member => matches!(sort, Sort::Exception | Sort::Effect | Sort::Names),
            Place::State => sort == Sort::State,
            Place::Subject => matches!(
                sort,
                Sort::Model | Sort::Scalar | Sort::Arms | Sort::Op | Sort::State | Sort::States
            ),
            Place::ParamType => {
                matches!(sort, Sort::Model | Sort::Scalar | Sort::Arms | Sort::Names)
            }
            Place::Transition => matches!(sort, Sort::State | Sort::States),
            Place::Called => matches!(sort, Sort::Op | Sort::Read | Sort::Effect) && !implicit,
            Place::ImplicitCalled => matches!(sort, Sort::Op | Sort::Read | Sort::Effect),
            Place::Target | Place::Case | Place::Row => false,
            Place::Unjudged => true,
        }
    }
}

pub(super) struct Found(pub(super) Vec<Use>);

impl Found {
    pub(super) fn push(&mut self, name: &Token, place: Place) {
        self.0.push(Use {
            name: name.clone(),
            place,
        });
    }

    pub(super) fn extend<'a>(&mut self, names: impl IntoIterator<Item = &'a Token>, place: Place) {
        for name in names {
            self.push(name, place);
        }
    }
}

pub(super) fn arms<'a>(arms: &'a MatchArms, found: &mut Vec<&'a TypeExpr>) {
    let bodies = arms.arms.iter().map(|arm| &arm.body);
    for body in bodies.chain(arms.rest.iter().map(|arm| &arm.body)) {
        if let ArmBody::Block(block) = body {
            statements(&block.statements, found);
        }
    }
}

pub(super) fn value<'a>(expr: &'a Expr, found: &mut Vec<&'a TypeExpr>) {
    if let Expr::Match(matched) = expr {
        arms(&matched.body, found);
    }
}

pub(super) fn statements<'a>(written: &'a [Stmt], found: &mut Vec<&'a TypeExpr>) {
    for statement in written {
        match &statement.form {
            StmtForm::Val(decl) => {
                found.extend(decl.names.iter().filter_map(|name| name.type_.as_ref()));
                if let Some(expr) = &decl.value {
                    value(expr, found);
                }
            }
            StmtForm::Assign(assign) => value(&assign.value, found),
            StmtForm::Collect(collect) => value(&collect.value, found),
            StmtForm::Return(expr) => value(expr, found),
            StmtForm::Call(_) => {}
            StmtForm::Match(matched) => arms(&matched.body, found),
            StmtForm::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    match arm {
                        Arm::Block(block) => statements(&block.statements, found),
                        Arm::Single(single) => statements(std::slice::from_ref(single), found),
                    }
                }
            }
            StmtForm::For(looped) => statements(&looped.body.statements, found),
            StmtForm::Try(tried) => {
                statements(&tried.body.statements, found);
                match &tried.handler {
                    Handler::Block(block) => statements(&block.statements, found),
                    Handler::Arms(handled) => arms(&handled.body, found),
                }
            }
        }
    }
}

/// 配線の本体の `val` の型の式内の名前と、呼び出しの前の適用の名前。
pub(super) fn body(block: Option<&Block>, found: &mut Found) {
    for expr in block.map(val_types).unwrap_or_default() {
        typed(expr, Place::Type, found);
    }
    for call in block.map(called::written).unwrap_or_default() {
        let applied = call.decorators.iter();
        found.extend(applied.map(|decorator| &decorator.name), Place::Decorator);
    }
}

/// 修飾内の名前（説明コメント内のデコレータタグ名とデコレータ適用名）。
pub(super) fn modifiers(modifiers: &Modifiers, found: &mut Found) {
    if let Some(doc) = &modifiers.doc {
        found.extend(&tags::decorator_names(doc), Place::Decorator);
    }
    let applied = modifiers.decorators.iter();
    found.extend(applied.map(|decorator| &decorator.name), Place::Decorator);
}

/// 節内の名前（宣言自身の引数名で始まるものは除く）。
pub(super) fn clauses(clauses: &[Clause], own: &[&str], found: &mut Found) {
    let mut names: Vec<(&Token, Place)> = Vec::new();
    for clause in clauses {
        let (tokens, place): (&[Token], Place) = match clause {
            Clause::Throws(throws) => (&throws.exceptions, Place::Thrown),
            Clause::Catches(catches) => {
                let halted = catches.target.iter().map(|name| (name, Place::Halted));
                names.extend(catches.exceptions.iter().map(|name| (name, Place::Thrown)));
                names.extend(halted);
                continue;
            }
            Clause::Reads(elements) => (elements, Place::Read),
            Clause::Effects(elements) => (elements, Place::Effect),
            Clause::Calls(called) => (called, Place::Called),
            Clause::ImplicitCalls(_, called) => (called, Place::ImplicitCalled),
        };
        names.extend(tokens.iter().map(|name| (name, place)));
    }
    for (name, place) in names {
        if !own.contains(&first(&name.text)) {
            found.push(name, place);
        }
    }
}

pub(super) fn first(name: &str) -> &str {
    name.split_once('.').map_or(name, |(head, _)| head)
}

/// 型の式内の宣言参照名（形の語・リテラル・核の型は除く）。
pub(super) fn typed(expr: &TypeExpr, place: Place, found: &mut Found) {
    match &expr.prefix {
        TypePrefix::Named(name) => {
            if !CORE_NAMES.contains(&name.text.as_str()) {
                found.push(name, place);
            }
        }
        TypePrefix::Literal(_) => {}
        TypePrefix::Shaped(shaped) => typed(&shaped.inner, place, found),
    }
    found.extend(&expr.cases, Place::Case);
}

pub(super) fn returned(returns: Option<&TypeOrKeyword>, place: Place, found: &mut Found) {
    if let Some(TypeOrKeyword::Typed(expr)) = returns {
        typed(expr, place, found);
    }
}

pub(super) fn members(members: &[Member], found: &mut Found) {
    for member in members {
        match member {
            Member::Field(field) => {
                modifiers(&field.modifiers, found);
                typed(&field.type_, Place::Type, found);
            }
            Member::Override(overridden) => {
                modifiers(&overridden.modifiers, found);
                returned(overridden.type_.as_ref(), Place::Type, found);
            }
            Member::Index(index) => {
                typed(&index.key, Place::Type, found);
                typed(&index.value, Place::Type, found);
            }
        }
    }
}

pub(super) fn params(params: &[Param], found: &mut Found) {
    for param in params {
        let applied = param.decorators.iter();
        found.extend(applied.map(|decorator| &decorator.name), Place::Decorator);
        typed(&param.type_, Place::Type, found);
    }
}

pub(super) fn decorator_params<'a>(
    params: impl Iterator<Item = &'a DecoratorParam>,
    found: &mut Found,
) {
    for param in params {
        match &param.type_ {
            ParamType::Types(types) => {
                for expr in types {
                    typed(expr, Place::Unjudged, found);
                }
            }
            ParamType::Any(AnyType {
                kind: of,
                on,
                of: ambient,
                ..
            }) => {
                kind(of, found);
                found.extend(on, Place::Unjudged);
                if let Some(ambient) = ambient {
                    typed(ambient, Place::Unjudged, found);
                }
            }
        }
    }
}

pub(super) fn kind(kind: &KindRef, found: &mut Found) {
    if let KindRef::Case(case) = kind {
        returned(case.subject.as_ref(), Place::Unjudged, found);
    }
}
