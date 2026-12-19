//! IR の組み立て（ANALYZER_REQ27・ANALYZER_REQ28）と、scalar の元の判定（ANALYZER_REQ29）。

use std::collections::HashMap;

use hozo_common::generated::Position;
use hozo_ir::generated::{
    ArrayType, BooleanLiteral, CoreName, CoreType, Decl, FloatLiteral, IntLiteral, Literal,
    LiteralType, Namespace, OptionalType, Pos, Program, RefType, Scalar, Span, StringLiteral, Type,
};

use crate::ambient::hozo::analyzer::{ScalarDecl, Tree, TypeExpr, TypePrefix};
use crate::generated::{ParseError, Rule, Token};
use crate::headed::{Entry, Sort};
use crate::literal::unquoted;
use crate::message::error;
use crate::names::Names;
use crate::resolve::{bare, Lookup, Place};

const VERSION: &str = "0.40";

/// 指す宣言が一つに決まらない名前の代わり。`$` と `:` は識別子に書けないので、宣言の名前と重ならない。
const MISSING_TYPE: &str = "$missing:type";
const MISSING_SCALAR: &str = "$missing:scalar";

fn fqn(namespace: &str, name: &str) -> String {
    if namespace.is_empty() {
        name.to_string()
    } else {
        format!("{namespace}.{name}")
    }
}

fn pos(at: &Position) -> Pos {
    Pos {
        line: at.line,
        col: at.col,
    }
}

fn span(file: &str, start: &Position, end: &Position) -> Span {
    Span {
        file: file.to_string(),
        start: pos(start),
        end: pos(end),
    }
}

fn core(name: &str) -> Option<CoreName> {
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

fn literal(token: &Token) -> Literal {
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
fn target<'a>(names: &'a Names, name: &Token, namespace: &str, place: Place) -> Option<&'a Entry> {
    match names.index().lookup(name, namespace) {
        Lookup::Found(entry) if entry.sort.is_some_and(|sort| place.accepts(sort)) => Some(entry),
        _ => None,
    }
}

fn optional(of: Type) -> Type {
    match of {
        Type::Optional(_) => of,
        _ => Type::Optional(Box::new(OptionalType { of })),
    }
}

fn array(of: Type) -> Type {
    Type::Array(Box::new(ArrayType { of }))
}

fn lowered(names: &Names, expr: &TypeExpr, namespace: &str, place: Place, missing: &str) -> Type {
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
    found
}

fn base(names: &Names, expr: &TypeExpr, namespace: &str) -> Type {
    if bare(expr) {
        lowered(names, expr, namespace, Place::ScalarBase, MISSING_SCALAR)
    } else {
        lowered(names, expr, namespace, Place::Type, MISSING_TYPE)
    }
}

/// IR に入る scalar の宣言一つ。
struct Written<'a> {
    /// 仕様、語彙の順に、ファイルの順と宣言の並びで数えた番号。
    order: usize,
    file: &'a str,
    namespace: &'a str,
    start: &'a Position,
    decl: &'a ScalarDecl,
}

fn scalar(names: &Names, written: &Written<'_>) -> Scalar {
    let Written {
        order: _,
        file,
        namespace,
        start,
        decl,
    } = written;
    Scalar {
        name: fqn(namespace, &decl.name.text),
        description: None,
        decorators: Vec::new(),
        span: span(file, start, &decl.range.end),
        project: None,
        exported: decl.modifiers.exported.is_some(),
        ambient: decl.ambient.as_ref().map(|_| true),
        base: decl.base.as_ref().map(|expr| base(names, expr, namespace)),
    }
}

/// ブロックに書いた名前空間の名前（グローバルを先頭に、名前の要素の並びが最初に現れた順）。
fn namespaces(names: &Names) -> Vec<String> {
    let written: Vec<&str> = names.headings().collect();
    let mut seen = vec![String::new()];
    for name in &written {
        let ends = name
            .match_indices('.')
            .map(|(at, _)| at)
            .chain([name.len()]);
        for end in ends {
            if !seen.iter().any(|known| known == &name[..end]) {
                seen.push(name[..end].to_string());
            }
        }
    }
    seen.retain(|name| name.is_empty() || written.contains(&name.as_str()));
    seen
}

/// scalar の宣言（IR の並び）。
fn scalars(names: &Names) -> Vec<Written<'_>> {
    let spaces = namespaces(names);
    let mut found: Vec<(usize, Written<'_>)> = names
        .trees()
        .enumerate()
        .filter_map(|(order, (file, placed))| match &placed.tree {
            Tree::Scalar(decl) => {
                let at = spaces.iter().position(|name| name == &placed.namespace)?;
                let written = Written {
                    order,
                    file,
                    namespace: placed.namespace.as_str(),
                    start: &placed.start,
                    decl,
                };
                Some((at, written))
            }
            _ => None,
        })
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, written)| written).collect()
}

/// ANALYZER_REQ27・ANALYZER_REQ28
pub(crate) fn built(names: &Names) -> Program {
    let mut spaces: Vec<Namespace> = namespaces(names)
        .into_iter()
        .map(|name| Namespace {
            name,
            description: None,
            decls: Vec::new(),
        })
        .collect();
    for written in scalars(names) {
        let owner = spaces
            .iter_mut()
            .find(|space| space.name == written.namespace);
        if let Some(space) = owner {
            space.decls.push(Decl::Scalar(scalar(names, &written)));
        }
    }
    Program {
        version: VERSION.to_string(),
        namespaces: spaces,
        binds: Vec::new(),
        projects: Vec::new(),
        vocabulary_owners: Vec::new(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Walk {
    Unseen,
    Walking,
    Done,
}

/// ANALYZER_REQ29
pub(crate) fn valid_scalar_bases(names: &Names) -> Vec<ParseError> {
    let decls = scalars(names);
    // 同じ名前の宣言は、先頭だけが、名前の指す先
    let mut first: HashMap<String, usize> = HashMap::new();
    for (at, written) in decls.iter().enumerate() {
        first
            .entry(fqn(written.namespace, &written.decl.name.text))
            .or_insert(at);
    }
    // 名前だけの元が指す scalar の宣言
    let parents: Vec<Option<usize>> = decls
        .iter()
        .map(|written| {
            let expr = written.decl.base.as_ref().filter(|expr| bare(expr))?;
            let TypePrefix::Named(name) = &expr.prefix else {
                return None;
            };
            let entry = target(names, name, written.namespace, Place::ScalarBase)?;
            (entry.sort == Some(Sort::Scalar))
                .then(|| first.get(&fqn(&entry.namespace, &entry.name.text)).copied())?
        })
        .collect();

    let mut state = vec![Walk::Unseen; decls.len()];
    let mut cyclic = vec![false; decls.len()];
    for start in 0..decls.len() {
        let mut at = start;
        let mut path = Vec::new();
        while state[at] == Walk::Unseen {
            state[at] = Walk::Walking;
            path.push(at);
            match parents[at] {
                Some(next) if state[next] == Walk::Walking => cyclic[at] = true,
                Some(next) => at = next,
                None => {}
            }
        }
        for seen in path {
            state[seen] = Walk::Done;
        }
    }

    let mut found: Vec<(usize, ParseError)> = decls
        .iter()
        .enumerate()
        .filter_map(|(at, written)| {
            let decl = written.decl;
            let expr = decl.base.as_ref()?;
            let wrong = !bare(expr) || cyclic[at] || {
                let TypePrefix::Named(name) = &expr.prefix else {
                    return None;
                };
                let ambient = decl.ambient.is_some();
                match core(&name.text) {
                    Some(_) => ambient,
                    None => parents[at]
                        .is_some_and(|parent| decls[parent].decl.ambient.is_some() != ambient),
                }
            };
            let at_token = match &expr.prefix {
                TypePrefix::Named(token) | TypePrefix::Literal(token) => token,
                TypePrefix::Shaped(shaped) => &shaped.shape,
            };
            wrong.then(|| {
                let name = &decl.name.text;
                let message = if cyclic[at] {
                    format!("scalar {name} の継承が、循環している")
                } else if decl.ambient.is_some() {
                    format!("scalar {name} の extends の先に書けるのは、別の ambient の scalar だけ")
                } else {
                    format!(
                        "scalar {name} の extends の先に書けるのは、核の型か、ambient でない scalar だけ"
                    )
                };
                let found = error(Rule::TypeReq9, written.file, at_token.clone(), message);
                (written.order, found)
            })
        })
        .collect();
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, error)| error).collect()
}
