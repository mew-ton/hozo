//! 宣言の中のもの（フィールドと、分類のケース）を、配線の本体に書いた名前から探す。解析は、これらを参照にしない。

use hozo_common::generated::{Position as At, SourceFile};
use hozo_ir::generated::{Decl, Match, Program, Span, Statement, Type};

use crate::walk::{bodies, decls, holds, nested, span_of, word};

/// 宣言の中のもの一つ: そのファイルと、名前の字句の始まりと終わり。
pub(crate) struct Member {
    pub file: String,
    pub start: At,
    pub end: At,
}

/// ファイル `file` の位置 `at` の名前が指す、フィールドか、分類のケース。
///
/// | 名前 | 指すもの |
/// |---|---|
/// | `.` でつないだ名前（`order.total`）の、二つ目からの要素 | 一つ目の要素の型から、要素ごとにフィールドをたどった、その要素のフィールド |
/// | `match` のアームの中の、そのアームのケースの名前 | `match` の分類の、そのケース |
///
/// - 一つ目の要素の型は、カーソルを `span` に含む宣言の、同じ名前の引数、本体の `val`、`for` の変数の型。なければ、
///   見ている名前空間の、同じ名前の `state` の要素の型。
/// - 型をたどるときは、`T?` と、ケースで絞った型は、中の型にする。model でなければ、たどれない。
/// - フィールドとケースの名前の字句は、その `span` の中で、最初に、名前の後ろに（空白を挟んで）`?`、`:`、`;`、`}` が続く所。
pub(crate) fn member(
    program: &Program,
    viewer: &str,
    file: &SourceFile,
    files: &[SourceFile],
    at: &At,
) -> Option<Member> {
    let decl = decls(program).find(|decl| holds(span_of(decl), &file.path, at))?;
    field(program, viewer, decl, file, files, at).or_else(|| case(program, decl, file, files, at))
}

fn field(
    program: &Program,
    viewer: &str,
    decl: &Decl,
    file: &SourceFile,
    files: &[SourceFile],
    at: &At,
) -> Option<Member> {
    let (path, index) = dotted(&file.content, at)?;
    let mut typ = local(decl, &path[0]).or_else(|| state(program, viewer, &path[0]))?;
    let mut found = None;
    for name in &path[1..=index] {
        let model = model(program, &typ)?;
        let field = model.fields.iter().find(|field| &field.name == name)?;
        typ = field.type_.clone();
        found = Some((name.clone(), field.span.clone()));
    }
    let (name, span) = found?;
    placed(files, &span, &name, &['?', ':'])
}

fn case(
    program: &Program,
    decl: &Decl,
    file: &SourceFile,
    files: &[SourceFile],
    at: &At,
) -> Option<Member> {
    let (name, _) = word(&file.content, at)?;
    let matches = bodies(decl)
        .into_iter()
        .flat_map(matches)
        .collect::<Vec<_>>();
    let arm = matches.iter().find_map(|matched| {
        let arm = matched
            .arms
            .iter()
            .find(|arm| holds(&arm.span, &file.path, at))?;
        Some((*matched, arm))
    });
    let (matched, arm) = arm?;
    if !arm.cases.contains(&name) {
        return None;
    }
    let classify = decls(program).find_map(|decl| match decl {
        Decl::Classify(classify) if classify.name == matched.classify => Some(classify),
        _ => None,
    })?;
    let case = classify.cases.iter().find(|case| case.name == name)?;
    placed(files, &case.span, &name, &[':', ';', '}', ','])
}

/// 宣言 `decl` の、名前が `name` の引数、本体の `val`、`for` の変数の型。
fn local(decl: &Decl, name: &str) -> Option<Type> {
    let params = match decl {
        Decl::Op(op) => op.params.as_slice(),
        Decl::Effect(effect) => effect.params.as_slice(),
        Decl::Read(read) => read.params.as_slice(),
        Decl::Exception(exception) => exception.params.as_slice(),
        _ => &[],
    };
    if let Some(param) = params.iter().find(|param| param.name == name) {
        return Some(param.type_.clone());
    }
    bodies(decl)
        .into_iter()
        .find_map(|statements| bound(statements, name))
}

fn bound(statements: &[Statement], name: &str) -> Option<Type> {
    statements.iter().find_map(|statement| {
        let here = match statement {
            Statement::Val(val) if val.name == name => val.type_.clone(),
            Statement::For(each) if each.var == name => Some(each.var_type.clone()),
            _ => None,
        };
        here.or_else(|| {
            nested(statement)
                .into_iter()
                .find_map(|inner| bound(inner, name))
        })
    })
}

/// 見ている名前空間 `viewer` の、名前が `name` の `state` の要素の型。
fn state(program: &Program, viewer: &str, name: &str) -> Option<Type> {
    let full = match viewer {
        "" => name.to_string(),
        viewer => format!("{viewer}.{name}"),
    };
    decls(program).find_map(|decl| match decl {
        Decl::State(state) if state.name == full => Some(state.element.clone()),
        _ => None,
    })
}

/// 型 `typ` の model。`T?` と、ケースで絞った型は、中の型。
fn model<'a>(program: &'a Program, typ: &Type) -> Option<&'a hozo_ir::generated::Model> {
    match typ {
        Type::Optional(optional) => model(program, &optional.of),
        Type::Case(narrowed) => model(program, &narrowed.of),
        Type::Ref(reference) => decls(program).find_map(|decl| match decl {
            Decl::Model(model) if model.name == reference.target => Some(model),
            _ => None,
        }),
        _ => None,
    }
}

/// 文の並びの中の、`match`。
fn matches(statements: &[Statement]) -> Vec<&Match> {
    let mut all = Vec::new();
    for statement in statements {
        match statement {
            Statement::Match(matched) => all.push(&matched.match_),
            Statement::Val(val) => {
                if let Some(hozo_ir::generated::Expr::Match(matched)) = &val.expr {
                    all.push(&matched.match_);
                }
            }
            _ => {}
        }
        for inner in nested(statement) {
            all.extend(matches(inner));
        }
    }
    all
}

/// `span` の中の、名前 `name` の字句: 最初に、名前の後ろに（空白を挟んで）`after` のどれかが続く所。
fn placed(files: &[SourceFile], span: &Span, name: &str, after: &[char]) -> Option<Member> {
    let file = files.iter().find(|file| file.path == span.file)?;
    let chars = within(
        &file.content,
        (span.start.line, span.start.col),
        (span.end.line, span.end.col),
    );
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let name: Vec<char> = name.chars().collect();
    let found = (0..chars.len()).find(|&i| {
        let fits = chars[i..]
            .iter()
            .map(|(_, c)| *c)
            .take(name.len())
            .eq(name.iter().copied());
        let before = i == 0 || !word(chars[i - 1].1);
        let mut rest = chars[i + name.len().min(chars.len() - i)..]
            .iter()
            .map(|(_, c)| *c);
        let next = rest.find(|c| !c.is_whitespace());
        fits && before && next.is_some_and(|c| after.contains(&c))
    })?;
    let start = chars[found].0.clone();
    let end = At {
        line: start.line,
        col: start.col + i64::try_from(name.len()).ok()?,
    };
    Some(Member {
        file: file.path.clone(),
        start,
        end,
    })
}

/// `content` の、位置 `start` から `end` の前まで（行と列）の文字と、その位置。
fn within(content: &str, start: (i64, i64), end: (i64, i64)) -> Vec<(At, char)> {
    let mut all = Vec::new();
    for (row, line) in content.split('\n').enumerate() {
        let line_no = i64::try_from(row).unwrap_or(i64::MAX - 1) + 1;
        for (index, c) in line.chars().chain(['\n']).enumerate() {
            let at = At {
                line: line_no,
                col: i64::try_from(index).unwrap_or(i64::MAX - 1) + 1,
            };
            let key = (at.line, at.col);
            if start <= key && key < end {
                all.push((at, c));
            }
        }
    }
    all
}

/// 位置 `at` の、`.` でつないだ名前の要素と、カーソルのある要素の添字。
fn dotted(content: &str, at: &At) -> Option<(Vec<String>, usize)> {
    let line = content
        .split('\n')
        .nth(usize::try_from(at.line - 1).ok()?)?;
    let chars: Vec<char> = line.chars().collect();
    let inside = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let col = usize::try_from(at.col - 1).ok()?;
    if !chars.get(col).is_some_and(|c| inside(*c) && *c != '.') {
        return None;
    }
    let start = (0..=col).rev().take_while(|i| inside(chars[*i])).last()?;
    let end = (col..chars.len())
        .take_while(|i| inside(chars[*i]))
        .last()?;
    let written: String = chars[start..=end].iter().collect();
    let index = chars[start..col].iter().filter(|c| **c == '.').count();
    Some((written.split('.').map(str::to_string).collect(), index))
}
