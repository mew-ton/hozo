use super::*;

/// 型の式の頭の名前。形の語は、中の型の式の名前。
pub(super) fn head(expr: &TypeExpr) -> Option<&Token> {
    match &expr.prefix {
        TypePrefix::Named(name) => Some(name),
        TypePrefix::Shaped(shaped) => head(&shaped.inner),
        TypePrefix::Literal(_) => None,
    }
}

/// 型の式の頭の名前が、何を指すかの決まった名前か。決まらないのは、見つからない名前、二つ以上に当たる名前、頭に誤りのある
/// 宣言を指す名前。
pub(super) fn settled(names: &Names, expr: &TypeExpr, namespace: &str) -> bool {
    head(expr).is_none_or(|name| {
        crate::built::core(&name.text).is_some()
            || match names.index().lookup(name, namespace) {
                Lookup::Found(entry) => entry.sort.is_some(),
                Lookup::Namespace | Lookup::Reached(..) => true,
                Lookup::Missing | Lookup::Ambiguous => false,
            }
    })
}

pub(super) fn subjects(decl: &ClassifyDecl) -> &[TypeExpr] {
    match &decl.subject {
        tree::ClassifySubject::Types(exprs) => exprs,
        _ => &[],
    }
}

/// 残りのケースを書けない理由。書ける classify なら、ない。
pub(super) fn unremaining(
    tables: &Subjects,
    classify: &Classify,
    subject: &Type,
    many: bool,
) -> Option<&'static str> {
    let stated = matches!(classify.subject, ClassifySubject::States(_));
    let others = others(classify);
    let typings = || others.iter().flat_map(|case| &case.as_);
    if many {
        return Some("対象が二つ以上の、状態の分類には、書けない");
    }
    if others.is_empty() {
        return Some("ほかのケースが、一つもない");
    }
    let none = |typing: &CaseTyping| typing.by == NarrowBy::None;
    if classify.cases.iter().any(|case| case.as_.iter().any(none)) {
        return Some("as none のケースのある分類には、残りがない");
    }
    if others.iter().any(|case| case.as_.is_empty()) {
        return Some("as を持たないケースのある分類には、書けない");
    }
    if typings().any(|typing| typing.by == NarrowBy::Predicate) {
        return Some("型で決まらないケースのある分類には、書けない");
    }
    let repeated = others.iter().enumerate().any(|(at, case)| {
        case.as_.iter().any(|typing| {
            others[at + 1..]
                .iter()
                .flat_map(|other| &other.as_)
                .any(|other| {
                    let absence = !stated
                        && typing.by == NarrowBy::Presence
                        && other.by == NarrowBy::Presence;
                    !absence && equal(&typing.type_, &other.type_)
                })
        })
    });
    if repeated {
        return Some("同じ型を、二つのケースが書いた分類には、書けない");
    }
    if let Type::Ref(named) = subject {
        let covered = tables.arms(&named.target).is_some_and(|arms| {
            arms.iter().all(|arm| {
                typings().any(|typing| typing.by == NarrowBy::Variant && equal(&typing.type_, arm))
            })
        });
        if covered {
            return Some("ほかのケースが、union のアームを、すべて書いていて、残りがない");
        }
    }
    let flagged = |value: bool| {
        typings().any(|typing| {
            matches!(&typing.type_, Type::Literal(literal)
                if matches!(&literal.literal, Literal::Boolean(flag) if flag.value == value))
        })
    };
    let boolean = matches!(subject, Type::Core(core) if core.name == CoreName::Boolean);
    if boolean && flagged(true) && flagged(false) {
        return Some("ほかのケースが、true と false を、どちらも書いていて、残りがない");
    }
    None
}

/// `as else` も、`as none` も書かないケース。
pub(super) fn others(classify: &Classify) -> Vec<&ClassifyCase> {
    classify
        .cases
        .iter()
        .filter(|case| {
            !case
                .as_
                .iter()
                .any(|typing| matches!(typing.by, NarrowBy::Else | NarrowBy::None))
        })
        .collect()
}

/// `as none` を書ける classify か。
pub(super) fn absent(classify: &Classify) -> bool {
    let others = others(classify);
    !matches!(classify.subject, ClassifySubject::States(_))
        && !others.is_empty()
        && others.iter().all(|case| {
            !case.as_.is_empty()
                && case
                    .as_
                    .iter()
                    .all(|typing| typing.by == NarrowBy::Presence)
        })
}
