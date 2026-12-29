use super::*;

pub(super) fn classify_of(tree: &Tree) -> Option<&ClassifyDecl> {
    match tree {
        Tree::Classify(decl) => Some(decl),
        _ => None,
    }
}

pub(super) fn stand_in() -> Type {
    Type::Ref(RefType {
        target: MISSING_TYPE.to_string(),
    })
}

/// 宣言の `name` から、その名前の、先頭の宣言へ。
pub(super) fn first_named<'a, D>(
    decls: Vec<Written<'a, D>>,
    name: fn(&D) -> &Token,
) -> HashMap<String, Written<'a, D>> {
    let mut first = HashMap::new();
    for written in decls {
        first
            .entry(fqn(written.namespace, &name(written.decl).text))
            .or_insert(written);
    }
    first
}

/// 分類が、対象と、ケースの型を決めるために引く宣言。
pub(super) struct Subjects<'a> {
    pub(super) names: &'a Names,
    pub(super) ops: HashMap<String, Written<'a, OpDecl>>,
    pub(super) opened: Opened<'a>,
    /// state の `name` から、その `type` へ。
    pub(super) states: HashMap<String, Type>,
    /// union の `name` から、アームの型へ。名前だけの union は、空。
    pub(super) arms: HashMap<String, Vec<Type>>,
}

/// 絞り込み一つと、その対象の型。
pub(super) struct Typed {
    pub(super) typing: CaseTyping,
    pub(super) subject: Type,
    /// `else` と `none` は、書いた型を持たない。
    pub(super) written: bool,
}
