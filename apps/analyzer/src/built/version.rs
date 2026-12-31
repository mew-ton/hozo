use super::*;

pub(super) const VERSION: &str = "0.48";

/// 代わりの名前の頭。`$` と `:` は識別子に書けないので、宣言の名前と重ならない。
pub(crate) const MISSING_PREFIX: &str = "$missing:";
pub(crate) const MISSING_TYPE: &str = "$missing:type";
pub(super) const MISSING_SCALAR: &str = "$missing:scalar";
pub(crate) const MISSING_MODEL: &str = "$missing:model";
pub(crate) const MISSING_STATE: &str = "$missing:state";

pub(crate) fn fqn(namespace: &str, name: &str) -> String {
    if namespace.is_empty() {
        name.to_string()
    } else {
        format!("{namespace}.{name}")
    }
}

pub(super) fn pos(at: &Position) -> Pos {
    Pos {
        line: at.line,
        col: at.col,
    }
}

pub(crate) fn span(file: &str, start: &Position, end: &Position) -> Span {
    Span {
        file: file.to_string(),
        start: pos(start),
        end: pos(end),
    }
}

pub(crate) fn core(name: &str) -> Option<CoreName> {
    Some(match name {
        "string" => CoreName::String,
        "boolean" => CoreName::Boolean,
        "int" => CoreName::Int,
        "float" => CoreName::Float,
        "datetime" => CoreName::Datetime,
        "date" => CoreName::Date,
        "time" => CoreName::Time,
        "duration" => CoreName::Duration,
        "unknown" => CoreName::Unknown,
        _ => return None,
    })
}

pub(crate) fn literal(token: &Token) -> Literal {
    let text = token.text.as_str();
    if text.starts_with('"') {
        return Literal::String(StringLiteral {
            value: unquoted(text),
        });
    }
    if let Ok(value) = text.parse::<bool>() {
        return Literal::Boolean(BooleanLiteral { value });
    }
    if let Ok(value) = text.parse::<i64>() {
        return Literal::Int(IntLiteral { value });
    }
    // 範囲外の整数は LIT_REQ1 の誤りで、宣言ごと落ちているので、残りは小数
    Literal::Float(FloatLiteral {
        value: text.parse().unwrap_or_default(),
    })
}

/// 名前が指す、その位置で受け付ける宣言。
pub(crate) fn target<'a>(
    names: &'a Names,
    name: &Token,
    namespace: &str,
    place: Place,
) -> Option<&'a Entry> {
    match names.index().lookup(name, namespace) {
        Lookup::Found(entry)
            if entry
                .sort
                .is_some_and(|sort| place.accepts(sort, entry.implicit)) =>
        {
            Some(entry)
        }
        _ => None,
    }
}

pub(super) fn optional(of: Type) -> Type {
    match of {
        Type::Optional(_) => of,
        _ => Type::Optional(Box::new(OptionalType { of })),
    }
}

pub(super) fn array(of: Type) -> Type {
    Type::Array(Box::new(ArrayType { of }))
}

pub(crate) fn lowered(
    names: &Names,
    expr: &TypeExpr,
    namespace: &str,
    place: Place,
    missing: &str,
) -> Type {
    let mut found = match &expr.prefix {
        TypePrefix::Named(name) => match core(&name.text) {
            Some(name) => Type::Core(CoreType { name }),
            None => Type::Ref(RefType {
                target: match target(names, name, namespace, place) {
                    Some(entry) => fqn(&entry.namespace, &entry.name.text),
                    None => missing.to_string(),
                },
            }),
        },
        TypePrefix::Literal(token) => Type::Literal(LiteralType {
            literal: literal(token),
        }),
        TypePrefix::Shaped(shaped) => {
            let inner = lowered(names, &shaped.inner, namespace, place, missing);
            match shaped.shape.text.as_str() {
                "list" => array(inner),
                "nullable" => optional(inner),
                _ => inner,
            }
        }
    };
    for suffix in &expr.suffixes {
        // `??` は、字句一つ
        found = if suffix.text == "[" {
            array(found)
        } else {
            optional(found)
        };
    }
    let Some(first) = expr.cases.first() else {
        return found;
    };
    Type::Case(Box::new(CaseType {
        classify: case_classify(names, first, namespace)
            .unwrap_or_else(|| MISSING_CLASSIFY.to_string()),
        cases: expr
            .cases
            .iter()
            .map(|case| case_name(case).to_string())
            .collect(),
        of: found,
    }))
}

/// ケースの名前: 最後の要素。
pub(crate) fn case_name(case: &Token) -> &str {
    elements(&case.text).last().unwrap_or_default()
}

/// 絞り込みのケース `case` の、最後の要素の前までが指す、値か op を対象にした classify の `name`。
pub(crate) fn case_classify(names: &Names, case: &Token, namespace: &str) -> Option<String> {
    let (head, _) = case.text.rsplit_once('.')?;
    let head = Token {
        text: head.to_string(),
        ..case.clone()
    };
    let entry = target(names, &head, namespace, Place::Unjudged)?;
    (entry.sort == Some(Sort::Classify)).then(|| fqn(&entry.namespace, &entry.name.text))
}

/// 型が等しいか。`CaseType` の `cases` は、並びの順によらない。
pub(crate) fn same(left: &Type, right: &Type) -> bool {
    match (left, right) {
        (Type::Optional(left), Type::Optional(right)) => same(&left.of, &right.of),
        (Type::Array(left), Type::Array(right)) => same(&left.of, &right.of),
        (Type::Case(left), Type::Case(right)) => {
            left.classify == right.classify
                && same(&left.of, &right.of)
                && left.cases.iter().all(|case| right.cases.contains(case))
                && right.cases.iter().all(|case| left.cases.contains(case))
        }
        _ => left == right,
    }
}

/// 引数の IR（ANALYZER_REQ41）。
pub(crate) fn op_param(
    names: &Names,
    (file, namespace): (&str, &str),
    own: &[String],
    param: &Param,
) -> OpParam {
    let site = Site {
        names,
        file,
        namespace,
        kind: "param",
        own,
        of: None,
        wraps: false,
    };
    let start = match param.decorators.first() {
        Some(decorator) => &decorator.range.start,
        None => &param.name.range.start,
    };
    OpParam {
        name: param.name.text.clone(),
        type_: lowered(names, &param.type_, namespace, Place::Type, MISSING_TYPE),
        decorators: site.applied(None, &param.decorators),
        span: span(file, start, &param.range.end),
    }
}

pub(super) fn base(names: &Names, expr: &TypeExpr, namespace: &str) -> Type {
    if bare(expr) {
        lowered(names, expr, namespace, Place::ScalarBase, MISSING_SCALAR)
    } else {
        lowered(names, expr, namespace, Place::Type, MISSING_TYPE)
    }
}

/// 代わりを含む型か。
pub(crate) fn missing(type_: &Type) -> bool {
    match type_ {
        Type::Ref(named) => named.target.starts_with(MISSING_PREFIX),
        Type::Optional(inner) => missing(&inner.of),
        Type::Array(inner) => missing(&inner.of),
        Type::Case(inner) => inner.classify.starts_with(MISSING_PREFIX) || missing(&inner.of),
        _ => false,
    }
}

/// IR に入る宣言一つ。
pub(crate) struct Written<'a, D> {
    /// 仕様、語彙、別のプロジェクトの順に、ファイルの順と宣言の並びで数えた番号。
    pub(crate) order: usize,
    pub(crate) file: &'a str,
    pub(crate) namespace: &'a str,
    pub(crate) start: &'a Position,
    pub(crate) decl: &'a D,
}

/// 型の式の、最初の字句。
pub(crate) fn first_token(expr: &TypeExpr) -> &Token {
    match &expr.prefix {
        TypePrefix::Named(token) | TypePrefix::Literal(token) => token,
        TypePrefix::Shaped(shaped) => &shaped.shape,
    }
}

/// 誤りを、宣言の番号の順にする。
pub(crate) fn ordered(mut found: Vec<(usize, ParseError)>) -> Vec<ParseError> {
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, error)| error).collect()
}

pub(super) fn scalar(names: &Names, written: &Written<'_, ScalarDecl>) -> Scalar {
    let Written {
        order: _,
        file,
        namespace,
        start,
        decl,
    } = written;
    Scalar {
        uses: Vec::new(),
        name: fqn(namespace, &decl.name.text),
        description: described(names, namespace, &decl.modifiers),
        decorators: applied(names, (file, namespace), "scalar", &[], &decl.modifiers),
        span: span(file, start, &decl.range.end),
        project: None,
        exported: decl.modifiers.exported.is_some(),
        ambient: decl.ambient.as_ref().map(|_| true),
        base: decl.base.as_ref().map(|expr| base(names, expr, namespace)),
    }
}

pub(crate) fn state_of(tree: &Tree) -> Option<&StateDecl> {
    match tree {
        Tree::State(decl) => Some(decl),
        _ => None,
    }
}
