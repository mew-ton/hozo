//! 名前の解決（`spec/analyzer.hozo` の葉 `uses` と `lookup`）。

use crate::generated::{
    ArmType, DecoratorDecl, DecoratorParam, Entry, FileRead, Lookup, Member, Param, ParamType,
    Placed, Token, Tree, TypeExpr, TypeOrKeyword, TypePrefix,
};
use crate::table::CORE_NAMES;

/// 葉 `uses`。
pub(crate) fn uses(tree: &Tree) -> Vec<Token> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(model) => {
            found.extend(model.base.clone());
            members(&model.members, &mut found);
        }
        Tree::Scalar(scalar) => typed(&scalar.base, &mut found),
        Tree::Union(union) => {
            for member in &union.members {
                match &member.type_ {
                    None => found.push(member.name.clone()),
                    Some(ArmType::Typed(expr)) => typed(expr, &mut found),
                    Some(ArmType::Inline(inner)) => members(inner, &mut found),
                }
            }
        }
        Tree::State(state) => typed(&state.type_, &mut found),
        Tree::Ambient(ambient) => typed(&ambient.type_, &mut found),
        Tree::Op(op) => {
            params(&op.params, &mut found);
            returned(
                op.type_.as_ref().and_then(|t| t.returns.as_ref()),
                &mut found,
            );
        }
        Tree::Read(read) => {
            params(&read.params, &mut found);
            returned(read.type_.returns.as_ref(), &mut found);
        }
        Tree::Effect(effect) => {
            params(&effect.params, &mut found);
            returned(effect.type_.returns.as_ref(), &mut found);
        }
        Tree::Exception(exception) => {
            params(&exception.params, &mut found);
            if let Some(shape) = &exception.shape {
                typed(shape, &mut found);
            }
        }
        Tree::Decorator(DecoratorDecl::Fn(decorator)) => {
            decorator_params(decorator.params.iter().chain(&decorator.rest), &mut found);
        }
        Tree::Decorator(DecoratorDecl::For(decorator)) => {
            decorator_params(decorator.params.iter().chain(&decorator.rest), &mut found);
        }
        Tree::Decorator(DecoratorDecl::Alias(_)) | Tree::Classify(_) | Tree::Bind(_) => {}
    }
    found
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
            Member::Field(field) => typed(&field.type_, found),
            Member::Override(overridden) => returned(overridden.type_.as_ref(), found),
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
        if let ParamType::Types(types) = &param.type_ {
            for expr in types {
                typed(expr, found);
            }
        }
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
