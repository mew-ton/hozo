//! IR の組み立て（ANALYZER_REQ27・ANALYZER_REQ28・ANALYZER_REQ40・ANALYZER_REQ52）と、scalar の元の判定（ANALYZER_REQ29）。model は [`crate::models`]。

use std::collections::{HashMap, HashSet};

use hozo_common::generated::{Position, Range};
use hozo_ir::generated::{
    Ambient, ArrayType, BooleanLiteral, CaseType, CoreName, CoreType, Decl, DecoratorTarget,
    FloatLiteral, IntLiteral, Literal, LiteralType, Namespace, NamespaceConfigs, OpParam,
    OptionalType, Pos, Program, Project, RefType, Scalar, Span, State, StateShape, StringLiteral,
    Type,
};
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer::{
    AmbientDecl, Clause, OpDecl, Param, ScalarDecl, StateDecl, Tree, TypeExpr, TypePrefix,
};
use crate::applied::{self, applied, Site};
use crate::arguments;
use crate::binds::Binding;
use crate::bodies;
use crate::carried;
use crate::classifies;
use crate::comments;
use crate::decorators;
use crate::docs::{described, doc_of};
use crate::effects::{self, MISSING_CLASSIFY};
use crate::exceptions;
use crate::generated::{
    BuiltCalls, ParseError, Rule, Token, ValidAppliedValuesCalls, ValidCommentTagsCalls,
    ValidPlacedValuesCalls, ValidRelationsCalls,
};
use crate::headed::{Entry, Sort};
use crate::lexeme::elements;
use crate::literal::unquoted;
use crate::message::error;
use crate::models;
use crate::names::Names;
use crate::ops;
use crate::reads;
use crate::resolve::{bare, Lookup, Place};
use crate::signed;
use crate::unions;

const VERSION: &str = "0.42";

/// 代わりの名前の頭。`$` と `:` は識別子に書けないので、宣言の名前と重ならない。
pub(crate) const MISSING_PREFIX: &str = "$missing:";
pub(crate) const MISSING_TYPE: &str = "$missing:type";
const MISSING_SCALAR: &str = "$missing:scalar";
pub(crate) const MISSING_MODEL: &str = "$missing:model";
pub(crate) const MISSING_STATE: &str = "$missing:state";

pub(crate) fn fqn(namespace: &str, name: &str) -> String {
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

fn optional(of: Type) -> Type {
    match of {
        Type::Optional(_) => of,
        _ => Type::Optional(Box::new(OptionalType { of })),
    }
}

fn array(of: Type) -> Type {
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

fn base(names: &Names, expr: &TypeExpr, namespace: &str) -> Type {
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
    /// 仕様、語彙の順に、ファイルの順と宣言の並びで数えた番号。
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

/// 誤りを、仕様、語彙の順に、ファイルの順と宣言の並びにする。
pub(crate) fn ordered(mut found: Vec<(usize, ParseError)>) -> Vec<ParseError> {
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, error)| error).collect()
}

fn scalar(names: &Names, written: &Written<'_, ScalarDecl>) -> Scalar {
    let Written {
        order: _,
        file,
        namespace,
        start,
        decl,
    } = written;
    Scalar {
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

/// ANALYZER_REQ40
pub(crate) fn state(names: &Names, written: &Written<'_, StateDecl>) -> State {
    let decl = written.decl;
    let type_ = lowered(
        names,
        &decl.type_,
        written.namespace,
        Place::Type,
        MISSING_TYPE,
    );
    let (shape, element) = match &type_ {
        Type::Array(list) => match &list.of {
            // 列の行は、値を持つので、optional を外す
            Type::Optional(row) => (StateShape::List, row.of.clone()),
            row => (StateShape::List, row.clone()),
        },
        Type::Optional(row) => (StateShape::Nullable, row.of.clone()),
        row => (StateShape::Single, row.clone()),
    };
    State {
        name: fqn(written.namespace, &decl.name.text),
        description: described(names, written.namespace, &decl.modifiers),
        decorators: applied(
            names,
            (written.file, written.namespace),
            "state",
            &[],
            &decl.modifiers,
        ),
        span: span(written.file, written.start, &decl.range.end),
        project: None,
        type_,
        shape,
        element,
    }
}

fn ambient_of(tree: &Tree) -> Option<&AmbientDecl> {
    match tree {
        Tree::Ambient(decl) => Some(decl),
        _ => None,
    }
}

/// ANALYZER_REQ52
fn ambient(names: &Names, written: &Written<'_, AmbientDecl>) -> Ambient {
    let decl = written.decl;
    Ambient {
        name: fqn(written.namespace, &decl.name.text),
        description: described(names, written.namespace, &decl.modifiers),
        decorators: applied(
            names,
            (written.file, written.namespace),
            "ambient",
            &[],
            &decl.modifiers,
        ),
        span: span(written.file, written.start, &decl.range.end),
        project: None,
        type_: lowered(
            names,
            &decl.type_,
            written.namespace,
            Place::Type,
            MISSING_TYPE,
        ),
    }
}

/// ブロックに書いた名前空間の名前（グローバルを先頭に、名前の要素の並びが最初に現れた順）。
fn namespaces(names: &Names) -> Vec<String> {
    let written: Vec<&str> = names
        .headings()
        .map(|heading| heading.name.as_str())
        .collect();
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

/// `pick` が選ぶ宣言（IR の並び）。
pub(crate) fn written<'a, D>(
    names: &'a Names,
    pick: fn(&'a Tree) -> Option<&'a D>,
) -> Vec<Written<'a, D>> {
    let spaces = namespaces(names);
    let mut found: Vec<(usize, Written<'a, D>)> = names
        .trees()
        .enumerate()
        .filter_map(|(order, (file, placed))| {
            let decl = pick(&placed.tree)?;
            let at = spaces.iter().position(|name| name == &placed.namespace)?;
            let written = Written {
                order,
                file,
                namespace: placed.namespace.as_str(),
                start: &placed.start,
                decl,
            };
            Some((at, written))
        })
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, written)| written).collect()
}

fn scalar_of(tree: &Tree) -> Option<&ScalarDecl> {
    match tree {
        Tree::Scalar(decl) => Some(decl),
        _ => None,
    }
}

pub(crate) fn scalars(names: &Names) -> Vec<Written<'_, ScalarDecl>> {
    written(names, scalar_of)
}

/// scalar の `name` から `base` へ。同じ名前の scalar は、先頭だけ。
pub(crate) fn scalar_bases(names: &Names) -> HashMap<String, Option<Type>> {
    let mut found = HashMap::new();
    for written in &scalars(names) {
        let scalar = scalar(names, written);
        found.entry(scalar.name).or_insert(scalar.base);
    }
    found
}

/// 本体と `signature` を入れる前の、IR の宣言（書いた順）。
fn declared(names: &Names) -> Vec<(usize, &str, Decl)> {
    let mut decls: Vec<(usize, &str, Decl)> = scalars(names)
        .iter()
        .map(|written| {
            let decl = Decl::Scalar(scalar(names, written));
            (written.order, written.namespace, decl)
        })
        .collect();
    let states = written(names, state_of);
    decls.extend(states.iter().map(|written| {
        let decl = Decl::State(state(names, written));
        (written.order, written.namespace, decl)
    }));
    let ambients = written(names, ambient_of);
    decls.extend(ambients.iter().map(|written| {
        let decl = Decl::Ambient(ambient(names, written));
        (written.order, written.namespace, decl)
    }));
    decls.extend(exceptions::built(names));
    decls.extend(reads::built(names));
    decls.extend(effects::built(names));
    decls.extend(ops::built(names));
    decls.extend(decorators::built(names));
    decls.extend(classifies::built(names));
    decls.extend(models::built(names));
    decls.extend(unions::built(names));
    decls.sort_by_key(|(order, ..)| *order);
    carried::carry(&mut decls);
    decls
}

/// 配線の本体の、引数と `return` の、型の誤り（ANALYZER_REQ74）。
pub(crate) fn valid_placed_values(
    calls: &dyn ValidPlacedValuesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    bodies::wire(
        &subset,
        names,
        &decorators::binds(names),
        &mut declared(names),
    )
}

/// ANALYZER_REQ95
pub(crate) fn valid_binds(names: &Names) -> Vec<ParseError> {
    let decls = declared(names);
    let binds = decorators::binds(names);
    let binding = Binding {
        binds: &binds,
        firsts: &bodies::firsts(&decls),
        spaces: &bodies::spaces(&decls),
    };
    let mut seen = HashSet::new();
    let ops: Vec<&str> = decls
        .iter()
        .filter_map(|(_, _, decl)| match decl {
            Decl::Op(op) if seen.insert(&op.name) => Some(op.name.as_str()),
            _ => None,
        })
        .collect();
    binding.mistaken(&ops, &decorators::bind_sites(names))
}

/// ANALYZER_REQ97
pub(crate) fn valid_relations(
    calls: &dyn ValidRelationsCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    let mut decls = declared(names);
    bodies::wire(&subset, names, &decorators::binds(names), &mut decls)?;
    signed::sign(&mut decls);
    let starts: HashMap<usize, (&str, &Position)> = written(names, ops::op_of)
        .into_iter()
        .map(|written| (written.order, (written.file, written.start)))
        .collect();
    let mut found = Vec::new();
    for (order, _, decl) in &decls {
        let Decl::Op(op) = decl else {
            continue;
        };
        if op.body.is_none() {
            continue;
        }
        let (Some((exception, effect, said, state)), Some((file, start))) =
            (signed::contradicted(op), starts.get(order))
        else {
            continue;
        };
        let at = Token {
            text: String::new(),
            range: Range {
                start: (*start).clone(),
                end: (*start).clone(),
            },
        };
        let message = format!(
            "op {} の throws の節は、例外 {exception} のとき、効果 {} を、{} と書いているが、本体では、{}",
            op.name,
            signed::effect_name(effect),
            signed::state_word(&said),
            signed::state_word(state),
        );
        found.push(error(Rule::RelReq3, file, at, message));
    }
    Ok(found)
}

/// 範囲 `span` を指す、文字を持たない字句。
fn spot(span: &Span) -> Token {
    let position = |at: &Pos| Position {
        line: at.line,
        col: at.col,
    };
    Token {
        text: String::new(),
        range: Range {
            start: position(&span.start),
            end: position(&span.end),
        },
    }
}

/// ANALYZER_REQ98
pub(crate) fn valid_never_ops(names: &Names) -> Vec<ParseError> {
    let decls = declared(names);
    let known = carried::Known::new(&decls);
    let trees: HashMap<usize, Written<'_, OpDecl>> = written(names, ops::op_of)
        .into_iter()
        .map(|written| (written.order, written))
        .collect();
    let parameterized = |name: &str| {
        let first = decls.iter().find_map(|(_, _, decl)| match decl {
            Decl::Exception(decl) if decl.name == name => Some(decl),
            _ => None,
        });
        first.is_some_and(|decl| !decl.params.is_empty())
    };
    let mut found = Vec::new();
    for (order, _, decl) in &decls {
        let (Decl::Op(op), Some(written)) = (decl, trees.get(order)) else {
            continue;
        };
        if !matches!(op.returns, Some(Type::Never(_))) {
            continue;
        }
        let tree = written.decl;
        let mut report = |at: Token, reason: String| {
            let message = format!("never を返す op {} は、{reason}", op.name);
            found.push(error(Rule::ThrowsReq1, written.file, at, message));
        };
        if tree.body.is_some() {
            report(tree.name.clone(), "本体を持てない".to_string());
        }
        let clauses = tree.type_.iter().flat_map(|type_| &type_.clauses);
        let thrown = clauses
            .filter_map(|clause| match clause {
                Clause::Throws(clause) => clause.exceptions.first(),
                _ => None,
            })
            .next()
            .unwrap_or(&tree.name);
        let mut exceptions: Vec<&String> = Vec::new();
        for exception in op.throws.iter().flat_map(|clause| &clause.exceptions) {
            ops::once(&mut exceptions, exception);
        }
        if exceptions.len() != 1 {
            let reason = format!(
                "throws の節に、例外を、ちょうど一つ書く（書いた例外は、{} 個）",
                exceptions.len()
            );
            report(thrown.clone(), reason);
        }
        if let Some(exception) = exceptions.iter().find(|name| parameterized(name)) {
            let reason = format!("引数を持つ例外 {exception} を、投げられない");
            report(thrown.clone(), reason);
        }
        if let Some(param) = tree.params.first() {
            report(param.name.clone(), "引数を持てない".to_string());
        }
        let applications = op.decorators.iter();
        if let Some(carrying) = applications
            .clone()
            .find(|each| carried::brings(&known, each))
        {
            let reason = format!(
                "reads か effects を運ぶデコレータ {} を、付けられない",
                carrying.decorator
            );
            report(spot(&carrying.span), reason);
        }
        let catching = applications.clone().find(|each| {
            let carrier = known.carrier(each, &DecoratorTarget::Op);
            carrier.is_some_and(|carrier| !carrier.catches.is_empty())
        });
        if let Some(catching) = catching {
            let reason = format!(
                "catches を持つデコレータ {} を、付けられない",
                catching.decorator
            );
            report(spot(&catching.span), reason);
        }
    }
    found
}

/// ANALYZER_REQ86
pub(crate) fn valid_application_targets(names: &Names) -> Vec<ParseError> {
    applied::unfit(names)
}

/// ANALYZER_REQ87
pub(crate) fn valid_application_arguments(names: &Names) -> Vec<ParseError> {
    arguments::miscounted_applications(names, &declared(names))
}

/// ANALYZER_REQ88
pub(crate) fn valid_applied_names(names: &Names) -> Vec<ParseError> {
    arguments::misdirected_applications(names, &declared(names))
}

/// ANALYZER_REQ89
pub(crate) fn valid_comment_tags(
    calls: &dyn ValidCommentTagsCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    let mut decls = declared(names);
    bodies::wire(&subset, names, &decorators::binds(names), &mut decls)?;
    Ok(comments::mistagged(
        names,
        &decls,
        &signed::thrown_outside(&decls),
    ))
}

/// ANALYZER_REQ83
pub(crate) fn valid_applied_values(
    calls: &dyn ValidAppliedValuesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    arguments::wrongly_applied(&subset, names, &declared(names))
}

/// ANALYZER_REQ27
pub(crate) fn built(calls: &dyn BuiltCalls, names: &Names) -> Result<Program, Error> {
    let mut decls = declared(names);
    let binds = decorators::binds(names);
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    bodies::wire(&subset, names, &binds, &mut decls)?;
    signed::sign(&mut decls);
    let mut spaces: Vec<Namespace> = namespaces(names)
        .into_iter()
        .map(|name| Namespace {
            description: names
                .headings()
                .filter(|heading| heading.name == name)
                .find_map(|heading| Some((heading, heading.doc.as_ref()?)))
                // タグの名前は、ブロックを書いた所から探す
                .map(|(heading, comment)| doc_of(names, &heading.outer, comment)),
            name,
            decls: Vec::new(),
        })
        .collect();
    let owners: Vec<Option<usize>> = names
        .trees()
        .map(|(file, _)| names.project_of(file))
        .collect();
    let shown = shown_unions(&decls, &owners);
    for (order, namespace, mut decl) in decls {
        if let Some(project) = owners[order] {
            if !shown_abroad(&decl, &shown) {
                continue;
            }
            mark(&mut decl, project);
        }
        if let Some(space) = spaces.iter_mut().find(|space| space.name == namespace) {
            space.decls.push(decl);
        }
    }
    let projects = names.projects().iter();
    Ok(Program {
        version: VERSION.to_string(),
        namespaces: spaces,
        binds: binds
            .into_iter()
            .filter(|bind| names.project_of(&bind.span.file).is_none())
            .collect(),
        projects: projects
            .map(|(dir, direct)| Project {
                dir: dir.clone(),
                direct: *direct,
                namespaces: NamespaceConfigs(Default::default()),
            })
            .collect(),
        vocabulary_owners: Vec::new(),
    })
}

/// 別のプロジェクトの、`export` の union の `name`。
fn shown_unions(decls: &[(usize, &str, Decl)], owners: &[Option<usize>]) -> HashSet<String> {
    let foreign = decls
        .iter()
        .filter(|(order, _, _)| owners[*order].is_some());
    let unions = foreign.filter_map(|(_, _, decl)| match decl {
        Decl::Union(decl) if decl.exported => Some(decl.name.clone()),
        _ => None,
    });
    unions.collect()
}

/// 別のプロジェクトの宣言 `decl` を、IR に入れるか（ANALYZER_REQ102）。`shown` は、`export` の union の `name`。
fn shown_abroad(decl: &Decl, shown: &HashSet<String>) -> bool {
    match decl {
        Decl::Scalar(decl) => decl.exported,
        Decl::Model(decl) => match &decl.synthesized_from {
            Some(union) => shown.contains(union),
            None => decl.exported,
        },
        Decl::Union(decl) => decl.exported,
        Decl::Exception(decl) => decl.exported,
        Decl::Classify(decl) => decl.exported,
        Decl::Op(decl) => decl.exported,
        Decl::Decorator(decl) => decl.exported,
        Decl::State(_) | Decl::Ambient(_) | Decl::Read(_) | Decl::Effect(_) => true,
    }
}

/// 宣言 `decl` を、別のプロジェクト `project` のものにする: op は、本体を持たない（ANALYZER_REQ102）。
fn mark(decl: &mut Decl, project: usize) {
    let at = Some(project as i64);
    match decl {
        Decl::Scalar(decl) => decl.project = at,
        Decl::Model(decl) => decl.project = at,
        Decl::Union(decl) => decl.project = at,
        Decl::State(decl) => decl.project = at,
        Decl::Exception(decl) => decl.project = at,
        Decl::Classify(decl) => decl.project = at,
        Decl::Ambient(decl) => decl.project = at,
        Decl::Read(decl) => decl.project = at,
        Decl::Effect(decl) => decl.project = at,
        Decl::Op(decl) => {
            decl.project = at;
            decl.body = None;
        }
        Decl::Decorator(decl) => decl.project = at,
    }
}

/// 名前から、その名前の宣言の番号へ。同じ名前の宣言は、先頭だけが、名前の指す先。
pub(crate) fn firsts<D>(
    decls: &[Written<'_, D>],
    name: fn(&D) -> &Token,
) -> HashMap<String, usize> {
    let mut first = HashMap::new();
    for (at, written) in decls.iter().enumerate() {
        first
            .entry(fqn(written.namespace, &name(written.decl).text))
            .or_insert(at);
    }
    first
}

/// scalar の宣言と、名前だけの元が指す scalar の宣言。
pub(crate) struct Scalars<'a> {
    pub(crate) decls: Vec<Written<'a, ScalarDecl>>,
    /// 同じ名前の宣言は、先頭だけが、名前の指す先。
    first: HashMap<String, usize>,
    pub(crate) parents: Vec<Option<usize>>,
}

impl<'a> Scalars<'a> {
    pub(crate) fn new(names: &'a Names) -> Scalars<'a> {
        let decls = scalars(names);
        let first = firsts(&decls, |decl| &decl.name);
        let parents = decls
            .iter()
            .map(|written| {
                let expr = written.decl.base.as_ref().filter(|expr| bare(expr))?;
                let entry = target(
                    names,
                    first_token(expr),
                    written.namespace,
                    Place::ScalarBase,
                )?;
                first.get(&fqn(&entry.namespace, &entry.name.text)).copied()
            })
            .collect();
        Scalars {
            decls,
            first,
            parents,
        }
    }

    /// 宣言の表の scalar が指す、宣言の番号。
    pub(crate) fn at(&self, entry: &Entry) -> Option<usize> {
        self.first
            .get(&fqn(&entry.namespace, &entry.name.text))
            .copied()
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
    let Scalars { decls, parents, .. } = Scalars::new(names);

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

    let found: Vec<(usize, ParseError)> = decls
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
            let at_token = first_token(expr);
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
    ordered(found)
}
