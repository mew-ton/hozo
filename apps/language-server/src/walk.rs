//! IR の中を歩く: 宣言と、その位置と、本体の文。

use hozo_common::generated::{Position as At, Range as Span_};
use hozo_ir::generated::{ArmBody, Decl, Doc, Expr, Match, Program, Span, Statement};

/// 文 `statement` の中の、文の並び。
pub(crate) fn nested(statement: &Statement) -> Vec<&[Statement]> {
    fn arms(matched: &Match) -> Vec<&[Statement]> {
        let blocks = matched.arms.iter().filter_map(|arm| match &arm.body {
            ArmBody::Block(block) => Some(block.statements.as_slice()),
            _ => None,
        });
        blocks.collect()
    }
    match statement {
        Statement::Val(val) => match &val.expr {
            Some(Expr::Match(matched)) => arms(&matched.match_),
            _ => Vec::new(),
        },
        Statement::Match(matched) => arms(&matched.match_),
        Statement::Disjoint(disjoint) => disjoint
            .arms
            .iter()
            .map(|arm| arm.statements.as_slice())
            .collect(),
        Statement::For(each) => vec![each.body.as_slice()],
        Statement::Try(attempt) => vec![attempt.body.as_slice(), attempt.catch.body.as_slice()],
        _ => Vec::new(),
    }
}

/// 宣言の本体の文の並び。
pub(crate) fn bodies(decl: &Decl) -> Vec<&[Statement]> {
    let body = match decl {
        Decl::Op(op) => &op.body,
        Decl::Decorator(decorator) => &decorator.body,
        Decl::Exception(exception) => &exception.body,
        _ => return Vec::new(),
    };
    body.iter()
        .map(|wiring| wiring.statements.as_slice())
        .collect()
}

pub(crate) fn decls(program: &Program) -> impl Iterator<Item = &Decl> {
    program.namespaces.iter().flat_map(|space| &space.decls)
}

/// `span` が、ファイル `path` の位置 `at` を含むか（両端も含む）。
pub(crate) fn holds(span: &Span, path: &str, at: &At) -> bool {
    let at = (at.line, at.col);
    span.file == path
        && (span.start.line, span.start.col) <= at
        && at <= (span.end.line, span.end.col)
}

/// 位置 `at` の、英数字と `_` の続きと、その範囲。位置に、その文字がなければ、ない。
pub(crate) fn word(content: &str, at: &At) -> Option<(String, Span_)> {
    let line = content
        .split('\n')
        .nth(usize::try_from(at.line - 1).ok()?)?;
    let chars: Vec<char> = line.chars().collect();
    let inside = |c: char| c.is_alphanumeric() || c == '_';
    let col = usize::try_from(at.col - 1).ok()?;
    if !chars.get(col).is_some_and(|c| inside(*c)) {
        return None;
    }
    let start = (0..=col).rev().take_while(|i| inside(chars[*i])).last()?;
    let end = (col..chars.len())
        .take_while(|i| inside(chars[*i]))
        .last()?;
    let point = |col: usize| At {
        line: at.line,
        col: i64::try_from(col).unwrap_or(i64::MAX - 1) + 1,
    };
    let text = chars[start..=end].iter().collect();
    Some((
        text,
        Span_ {
            start: point(start),
            end: point(end + 1),
        },
    ))
}

pub(crate) fn span_of(decl: &Decl) -> &Span {
    match decl {
        Decl::Model(decl) => &decl.span,
        Decl::Scalar(decl) => &decl.span,
        Decl::Union(decl) => &decl.span,
        Decl::State(decl) => &decl.span,
        Decl::Exception(decl) => &decl.span,
        Decl::Effect(decl) => &decl.span,
        Decl::Read(decl) => &decl.span,
        Decl::Classify(decl) => &decl.span,
        Decl::Decorator(decl) => &decl.span,
        Decl::Op(decl) => &decl.span,
        Decl::Ambient(decl) => &decl.span,
    }
}

pub(crate) fn description(decl: &Decl) -> &Option<Doc> {
    match decl {
        Decl::Model(decl) => &decl.description,
        Decl::Scalar(decl) => &decl.description,
        Decl::Union(decl) => &decl.description,
        Decl::State(decl) => &decl.description,
        Decl::Exception(decl) => &decl.description,
        Decl::Effect(decl) => &decl.description,
        Decl::Read(decl) => &decl.description,
        Decl::Classify(decl) => &decl.description,
        Decl::Decorator(decl) => &decl.description,
        Decl::Op(decl) => &decl.description,
        Decl::Ambient(decl) => &decl.description,
    }
}

/// 見ている名前空間: ファイル `path` の位置 `at` を `span` に含む宣言の、名前空間の名前。なければ、空。
pub(crate) fn viewer<'a>(program: &'a Program, path: &str, at: &At) -> &'a str {
    let around = |decl: &Decl| holds(span_of(decl), path, at);
    let space = program
        .namespaces
        .iter()
        .find(|space| space.decls.iter().any(around));
    space.map_or("", |space| space.name.as_str())
}
