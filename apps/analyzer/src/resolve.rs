//! 名前の解決（`spec/analyzer.hozo` の葉 `uses` と `lookup`）。

use crate::generated::{
    AnyType, ArmType, CaseTyping, ClassifySubject, Clause, DecoratorDecl, DecoratorParam,
    EffectTarget, Entry, FileRead, KindRef, Lookup, Member, Modifiers, Param, ParamType, Placed,
    Token, Tree, TypeExpr, TypeOrKeyword, TypePrefix,
};
use crate::table::CORE_NAMES;
use crate::tags;

/// 葉 `uses`。
pub(crate) fn uses(tree: &Tree) -> Vec<Token> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(model) => {
            modifiers(&model.modifiers, &mut found);
            found.extend(model.base.clone());
            members(&model.members, &mut found);
        }
        Tree::Scalar(scalar) => {
            modifiers(&scalar.modifiers, &mut found);
            typed(&scalar.base, &mut found);
        }
        Tree::Union(union) => {
            modifiers(&union.modifiers, &mut found);
            for member in &union.members {
                match &member.type_ {
                    None => found.push(member.name.clone()),
                    Some(ArmType::Typed(expr)) => typed(expr, &mut found),
                    Some(ArmType::Inline(inner)) => members(inner, &mut found),
                }
            }
        }
        Tree::State(state) => {
            modifiers(&state.modifiers, &mut found);
            typed(&state.type_, &mut found);
        }
        Tree::Ambient(ambient) => {
            modifiers(&ambient.modifiers, &mut found);
            typed(&ambient.type_, &mut found);
        }
        Tree::Op(op) => {
            modifiers(&op.modifiers, &mut found);
            params(&op.params, &mut found);
            if let Some(type_) = &op.type_ {
                returned(type_.returns.as_ref(), &mut found);
                clauses(&type_.clauses, &[], &mut found);
            }
        }
        Tree::Read(read) => {
            modifiers(&read.modifiers, &mut found);
            params(&read.params, &mut found);
            returned(read.type_.returns.as_ref(), &mut found);
            found.push(read.type_.target.clone());
        }
        Tree::Effect(effect) => {
            modifiers(&effect.modifiers, &mut found);
            params(&effect.params, &mut found);
            returned(effect.type_.returns.as_ref(), &mut found);
            found.extend(effect.type_.throws.iter().cloned());
            found.push(match &effect.type_.target {
                EffectTarget::Builtin(builtin) => builtin.target.clone(),
                EffectTarget::Transition(transition) => transition.subject.clone(),
            });
        }
        Tree::Exception(exception) => {
            modifiers(&exception.modifiers, &mut found);
            params(&exception.params, &mut found);
            if let Some(shape) = &exception.shape {
                typed(shape, &mut found);
            }
        }
        Tree::Classify(classify) => {
            modifiers(&classify.modifiers, &mut found);
            if let ClassifySubject::Types(types) = &classify.subject {
                for expr in types {
                    typed(expr, &mut found);
                }
            }
            for case in &classify.cases {
                modifiers(&case.modifiers, &mut found);
                for typing in &case.typings {
                    match typing {
                        CaseTyping::Value(value) => {
                            typed(&value.subject, &mut found);
                            returned(Some(&value.type_), &mut found);
                        }
                        CaseTyping::Exception(exception) => {
                            found.extend(exception.exceptions.iter().cloned());
                        }
                    }
                }
            }
        }
        Tree::Decorator(DecoratorDecl::Fn(decorator)) => {
            modifiers(&decorator.modifiers, &mut found);
            let all = || decorator.params.iter().chain(&decorator.rest);
            decorator_params(all(), &mut found);
            // その宣言の引数の名前: 包む相手を受ける引数、引数、残りの引数
            let own: Vec<&str> = decorator
                .wrapped
                .iter()
                .chain(all().map(|param| &param.name))
                .map(|name| name.text.as_str())
                .collect();
            clauses(&decorator.clauses, &own, &mut found);
        }
        Tree::Decorator(DecoratorDecl::For(decorator)) => {
            modifiers(&decorator.modifiers, &mut found);
            decorator_params(decorator.params.iter().chain(&decorator.rest), &mut found);
            for target in &decorator.targets {
                kind(target, &mut found);
            }
        }
        Tree::Decorator(DecoratorDecl::Alias(alias)) => {
            modifiers(&alias.modifiers, &mut found);
            found.push(alias.target.name.clone());
        }
        Tree::Bind(bind) => found.push(bind.name.clone()),
    }
    found
}

/// 修飾に書いた名前: 説明のコメントの中の、文章のあるデコレータのタグの名前、デコレータの適用の名前。
fn modifiers(modifiers: &Modifiers, found: &mut Vec<Token>) {
    if let Some(doc) = &modifiers.doc {
        found.extend(tags::decorator_names(doc));
    }
    let applied = modifiers.decorators.iter();
    found.extend(applied.map(|decorator| decorator.name.clone()));
}

/// 節に書いた名前: 例外の名前、`halts` の後ろの名前、`reads` と `effects` の要素。`own`（その宣言の引数の名前）は、足さない。
fn clauses(clauses: &[Clause], own: &[&str], found: &mut Vec<Token>) {
    let mut names: Vec<&Token> = Vec::new();
    for clause in clauses {
        match clause {
            Clause::Throws(throws) => names.extend(&throws.exceptions),
            Clause::Catches(catches) => {
                names.extend(&catches.exceptions);
                names.extend(&catches.target);
            }
            Clause::Reads(elements) | Clause::Effects(elements) => names.extend(elements),
        }
    }
    found.extend(
        names
            .into_iter()
            .filter(|name| !own.contains(&name.text.as_str()))
            .cloned(),
    );
}

/// 型の式一つに書いた名前。形の語と、リテラルと、核の型の名前は、足さない。
fn typed(expr: &TypeExpr, found: &mut Vec<Token>) {
    match &expr.prefix {
        TypePrefix::Named(name) => {
            if !CORE_NAMES.contains(&name.text.as_str()) {
                found.push(name.clone());
            }
        }
        TypePrefix::Literal(_) => {}
        TypePrefix::Shaped(shaped) => typed(&shaped.inner, found),
    }
}

fn returned(returns: Option<&TypeOrKeyword>, found: &mut Vec<Token>) {
    if let Some(TypeOrKeyword::Typed(expr)) = returns {
        typed(expr, found);
    }
}

fn members(members: &[Member], found: &mut Vec<Token>) {
    for member in members {
        match member {
            Member::Field(field) => {
                modifiers(&field.modifiers, found);
                typed(&field.type_, found);
            }
            Member::Override(overridden) => {
                modifiers(&overridden.modifiers, found);
                returned(overridden.type_.as_ref(), found);
            }
            Member::Index(index) => {
                typed(&index.key, found);
                typed(&index.value, found);
            }
        }
    }
}

fn params(params: &[Param], found: &mut Vec<Token>) {
    for param in params {
        typed(&param.type_, found);
    }
}

fn decorator_params<'a>(params: impl Iterator<Item = &'a DecoratorParam>, found: &mut Vec<Token>) {
    for param in params {
        match &param.type_ {
            ParamType::Types(types) => {
                for expr in types {
                    typed(expr, found);
                }
            }
            ParamType::Any(AnyType { kind: of, on, .. }) => {
                kind(of, found);
                found.extend(on.clone());
            }
        }
    }
}

/// 種類（`KindRef`）に書いた名前: `case of` の後ろの型。
fn kind(kind: &KindRef, found: &mut Vec<Token>) {
    if let KindRef::Case(case) = kind {
        returned(case.subject.as_ref(), found);
    }
}

/// 葉 `lookup`。名前空間の名前は、名前空間のブロックの名前（`Heading.name`）。
pub(crate) fn lookup(
    name: &Token,
    placed: &Placed,
    spec: &FileRead,
    vocabulary: &FileRead,
) -> Lookup {
    let declared = |namespace: &str, name: &str| -> Option<&Entry> {
        spec.entries
            .iter()
            .chain(&vocabulary.entries)
            .find(|entry| entry.declaration.namespace == namespace && entry.name.text == name)
    };
    let is_namespace = |name: &str| {
        spec.spaces
            .iter()
            .chain(&vocabulary.spaces)
            .any(|space| space.heading.name == name)
    };
    // 名前が指す宣言: 修飾しない名前は、書いた所の名前空間、なければ、ファイルの直下。修飾した名前は、いちばん外側から
    let target = |text: &str| match text.rsplit_once('.') {
        None => declared(&placed.namespace, text).or_else(|| declared("", text)),
        Some((namespace, last)) => declared(namespace, last),
    };
    let text = name.text.as_str();
    let Some((namespace, _)) = text.rsplit_once('.') else {
        return match target(text) {
            Some(entry) => Lookup::Found(entry.clone()),
            None if is_namespace(text) => Lookup::Namespace,
            None => Lookup::Missing,
        };
    };
    // 途中までか、全体が、名前空間の名前でもあり、宣言でもある
    let ends = text
        .match_indices('.')
        .map(|(at, _)| at)
        .chain([text.len()]);
    for end in ends {
        let path = &text[..end];
        let (outer, inner) = path.rsplit_once('.').unwrap_or(("", path));
        if is_namespace(path) && declared(outer, inner).is_some() {
            return Lookup::Ambiguous;
        }
    }
    match target(text) {
        Some(entry) => Lookup::Found(entry.clone()),
        None if is_namespace(text) => Lookup::Namespace,
        None if !is_namespace(namespace) && target(namespace).is_some() => Lookup::Member,
        None => Lookup::Missing,
    }
}
