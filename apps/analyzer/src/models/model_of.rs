use super::*;

pub(super) fn model_of(tree: &Tree) -> Option<&ModelDecl> {
    match tree {
        Tree::Model(decl) => Some(decl),
        _ => None,
    }
}

/// `extends` の先。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Base {
    /// `extends` を書いていない。
    Unwritten,
    /// 代わりに写る。
    Missing,
    Model(usize),
}

pub(super) fn fields(members: &[Member]) -> impl Iterator<Item = &FieldTree> {
    members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    })
}

pub(super) fn overrides(members: &[Member]) -> impl Iterator<Item = &Override> {
    members.iter().filter_map(|member| match member {
        Member::Override(overridden) => Some(overridden),
        _ => None,
    })
}

pub(super) fn index(members: &[Member]) -> Option<&Index> {
    members.iter().find_map(|member| match member {
        Member::Index(index) => Some(index),
        _ => None,
    })
}

impl Body<'_> {
    pub(super) fn typed(&self, expr: &TypeExpr) -> Type {
        lowered(self.names, expr, self.namespace, Place::Type, MISSING_TYPE)
    }

    /// 本体に書いたフィールド（書いた順）。
    pub(crate) fn fields(&self) -> Vec<Field> {
        fields(self.members)
            .map(|field| {
                let start = match field.modifiers.decorators.first() {
                    Some(decorator) => &decorator.range.start,
                    None => &field.name.range.start,
                };
                Field {
                    name: field.name.text.clone(),
                    description: described(self.names, self.namespace, &field.modifiers),
                    type_: self.typed(&field.type_),
                    decorators: applied(
                        self.names,
                        (self.file, self.namespace),
                        "field",
                        &[],
                        &field.modifiers,
                    ),
                    span: span(self.file, start, &field.range.end),
                }
            })
            .collect()
    }

    pub(super) fn index(&self) -> Option<ModelIndex> {
        index(self.members).map(|index| ModelIndex {
            name: index.name.text.clone(),
            key: self.typed(&index.key),
            value: self.typed(&index.value),
            span: span(self.file, &index.range.start, &index.range.end),
        })
    }
}

/// 元の model の `fields` にある名前への `override` 一つ。
pub(super) struct Touched<'a> {
    pub(super) tree: &'a Override,
    /// 元の model のフィールド。
    pub(super) base: &'a Field,
    /// 同じ名前への、最初の `override` か。
    pub(super) first: bool,
}

/// 展開したフィールドの並びと、当てた `override` の名前。
#[derive(Clone, Default)]
pub(super) struct Expanded {
    pub(super) fields: Vec<Field>,
    pub(super) removed: Vec<String>,
    pub(super) overridden: Vec<String>,
}

pub(super) struct Models<'a> {
    pub(super) names: &'a Names,
    pub(super) decls: Vec<Written<'a, ModelDecl>>,
    /// model の `name` から、宣言の番号へ。
    pub(super) first: HashMap<String, usize>,
    pub(super) bases: Vec<Base>,
    /// 継承が循環する model か。
    pub(super) cyclic: Vec<bool>,
    pub(super) expanded: Vec<Expanded>,
}
