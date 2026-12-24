//! デコレータの適用の IR（ANALYZER_REQ62）と、付けた要素に当たる宣言のない適用（ANALYZER_REQ86）。

use std::collections::HashMap;

use hozo_ir::generated::{
    Application, Arg, ArgValue, CaseKind, CaseValue, Classify, ClassifySubject, Decl,
    DurationLiteral, ListValue, Literal, LiteralValue, RefValue, RefsValue, Span, StringLiteral,
    Type, VariantValue,
};

use crate::ambient::hozo::analyzer::{self as tree, DecoratorDecl, Modifiers, Tree};
use crate::built::{fqn, literal, missing, span, target};
use crate::classifies;
use crate::decorators::{case_kind, MISSING_DECORATOR};
use crate::docs::MISSING_DECL;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::{targets, Entry, Sort};
use crate::lexeme::{duration_nanos, lexeme, Lexeme};
use crate::message::{error, shown};
use crate::names::Names;
use crate::resolve::Place;
use crate::tags::decorator_tags;
use crate::unions::{member_targets, MISSING_MEMBER};

enum Shape {
    Plain {
        /// 付け先の種類。
        targets: Vec<String>,
        /// 付け先に書いた、ケースの絞りと、書いた名前空間。
        cases: Vec<tree::CaseKind>,
        namespace: String,
        /// 残りの引数を除く、引数の名前。
        params: Vec<String>,
        rest: Option<String>,
    },
    /// 名前付きデコレータの、`=` の後ろの適用と、書いた名前空間。
    Alias(tree::Decorator, String),
}

fn narrowings(decl: &DecoratorDecl) -> Vec<tree::CaseKind> {
    let DecoratorDecl::For(decl) = decl else {
        return Vec::new();
    };
    let cases = decl.targets.iter().filter_map(|target| match target {
        tree::KindRef::Case(kind) => Some(kind.clone()),
        _ => None,
    });
    cases.collect()
}

/// デコレータの宣言（完全な名前ごとに、書いた順）。
pub(crate) struct Decorations(HashMap<String, Vec<Shape>>);

impl Decorations {
    pub(crate) fn new<'a>(trees: impl Iterator<Item = (&'a str, &'a Tree)>) -> Decorations {
        let mut found: HashMap<String, Vec<Shape>> = HashMap::new();
        for (namespace, tree) in trees {
            let Tree::Decorator(decl) = tree else {
                continue;
            };
            let listed = |params: &[tree::DecoratorParam]| -> Vec<String> {
                params.iter().map(|param| param.name.text.clone()).collect()
            };
            let plain = |params: &[tree::DecoratorParam], rest: &Option<tree::DecoratorParam>| {
                Shape::Plain {
                    targets: targets(tree).unwrap_or_default(),
                    cases: narrowings(decl),
                    namespace: namespace.to_string(),
                    params: listed(params),
                    rest: rest.as_ref().map(|param| param.name.text.clone()),
                }
            };
            let (name, shape) = match decl {
                DecoratorDecl::Fn(decl) => (&decl.name, plain(&decl.params, &decl.rest)),
                DecoratorDecl::For(decl) => (&decl.name, plain(&decl.params, &decl.rest)),
                DecoratorDecl::Alias(decl) => (
                    &decl.name,
                    Shape::Alias(decl.target.clone(), namespace.to_string()),
                ),
            };
            found
                .entry(fqn(namespace, &name.text))
                .or_default()
                .push(shape);
        }
        Decorations(found)
    }
}

/// ケースを持つ classify の、`name` と、対象の型（`TypeSubject` のときだけ）。
#[derive(Clone, Copy)]
pub(crate) struct Classified<'a> {
    pub(crate) name: &'a str,
    pub(crate) subject: Option<&'a Type>,
}

impl<'a> Classified<'a> {
    pub(crate) fn new(classify: &'a Classify) -> Classified<'a> {
        Classified {
            name: &classify.name,
            subject: match &classify.subject {
                ClassifySubject::Type(subject) => Some(&subject.type_),
                _ => None,
            },
        }
    }

    /// ケースの絞り `kind` が、この classify に当たるか。
    pub(crate) fn taken_by(&self, kind: &CaseKind) -> bool {
        match (&kind.classify, &kind.subject) {
            (Some(classify), _) => classify == self.name,
            (None, Some(subject)) => {
                let same = |type_: &Type| missing(type_) || type_ == subject;
                missing(subject) || self.subject.is_some_and(same)
            }
            (None, None) => true,
        }
    }
}

/// 適用を付けた要素。
pub(crate) struct Site<'a> {
    pub(crate) names: &'a Names,
    pub(crate) file: &'a str,
    pub(crate) namespace: &'a str,
    /// 付け先の種類。
    pub(crate) kind: &'a str,
    /// 値に、名前を書ける、宣言の引数の名前。
    pub(crate) own: &'a [String],
    /// 付けた要素が、ケースなら、その classify。
    pub(crate) of: Option<Classified<'a>>,
}

/// 書いた引数一つの、名前（位置の引数は、`None`）と値。
type Written = (Option<String>, ArgValue);

/// 引数の表。`params` と `rest` は、宣言の引数の名前。
fn args(written: Vec<Written>, params: &[String], rest: Option<&String>) -> Vec<Arg> {
    let mut found: Vec<Arg> = Vec::new();
    for (at, (name, value)) in written.into_iter().enumerate() {
        let param = match (name, params.get(at), rest) {
            (Some(name), ..) => name,
            (None, Some(param), _) => param.clone(),
            (None, None, Some(rest)) => {
                // 位置の引数は、名前を書いた引数より前に並ぶので、まとめる先は、末尾
                if at == params.len() {
                    found.push(Arg {
                        param: rest.clone(),
                        value: ArgValue::List(ListValue { items: Vec::new() }),
                    });
                }
                if let Some(ArgValue::List(list)) = found.last_mut().map(|arg| &mut arg.value) {
                    list.items.push(value);
                }
                continue;
            }
            (None, None, None) => continue,
        };
        found.push(Arg { param, value });
    }
    found
}

fn named(entry: &Entry) -> String {
    fqn(&entry.namespace, &entry.name.text)
}

fn is_literal(token: &Token) -> bool {
    matches!(
        lexeme(&token.text),
        Lexeme::Str | Lexeme::Int | Lexeme::Float
    ) || token.text == "true"
        || token.text == "false"
}

impl Site<'_> {
    fn pointed(&self, name: &Token) -> Option<&Entry> {
        target(self.names, name, self.namespace, Place::Unjudged)
    }

    /// 値に書いた名前 `name` の、値。
    pub(crate) fn reference(&self, name: &Token) -> ArgValue {
        let text = name.text.as_str();
        if self.own.iter().any(|own| own == text) {
            return ArgValue::Ref(RefValue {
                target: format!("$param:{text}"),
            });
        }
        if let Some(entry) = self.pointed(name) {
            return ArgValue::Ref(RefValue {
                target: named(entry),
            });
        }
        let holder = text.rsplit_once('.').and_then(|(head, last)| {
            let head = Token {
                text: head.to_string(),
                range: name.range.clone(),
            };
            Some((self.pointed(&head)?, last))
        });
        match holder {
            Some((entry, arm)) if entry.sort == Some(Sort::Arms) => {
                ArgValue::Variant(VariantValue {
                    union: named(entry),
                    arm: arm.to_string(),
                })
            }
            Some((entry, case))
                if matches!(
                    entry.sort,
                    Some(Sort::Classify | Sort::Raised | Sort::States)
                ) =>
            {
                ArgValue::Case(CaseValue {
                    classify: named(entry),
                    case: case.to_string(),
                })
            }
            _ => ArgValue::Ref(RefValue {
                target: MISSING_DECL.to_string(),
            }),
        }
    }

    fn value(&self, written: &tree::ArgValue) -> ArgValue {
        match written {
            tree::ArgValue::List(list) => ArgValue::List(ListValue {
                items: list.items.iter().map(|item| self.value(item)).collect(),
            }),
            tree::ArgValue::Terms(terms) => match terms.as_slice() {
                [term] if lexeme(&term.text) == Lexeme::Duration => {
                    ArgValue::Literal(LiteralValue {
                        literal: Literal::Duration(DurationLiteral {
                            value: duration_nanos(&term.text),
                        }),
                    })
                }
                [term] if is_literal(term) => ArgValue::Literal(LiteralValue {
                    literal: literal(term),
                }),
                [term] => self.reference(term),
                terms => {
                    let members = member_targets(self.names);
                    let opened = |entry: &Entry| -> Vec<String> {
                        let listed = members.get(&named(entry)).into_iter().flatten();
                        listed
                            .map(|(target, _)| match target.as_str() {
                                MISSING_MEMBER => MISSING_DECL.to_string(),
                                target => target.to_string(),
                            })
                            .collect()
                    };
                    ArgValue::Refs(RefsValue {
                        targets: terms
                            .iter()
                            .flat_map(|term| match self.pointed(term) {
                                Some(entry) if entry.sort == Some(Sort::Names) => opened(entry),
                                Some(entry) => vec![named(entry)],
                                None => vec![MISSING_DECL.to_string()],
                            })
                            .collect(),
                    })
                }
            },
        }
    }

    /// 書いた引数の、名前と値。
    fn lowered(&self, written: &[tree::Arg]) -> Vec<Written> {
        written
            .iter()
            .map(|arg| {
                let name = arg.name.as_ref().map(|name| name.text.clone());
                (name, self.value(&arg.value))
            })
            .collect()
    }

    /// 名前が指す、デコレータの宣言の並びと、その完全な名前。
    fn declared(&self, name: &Token) -> Option<(String, &[Shape])> {
        let pointed = named(self.pointed(name)?);
        let shapes = self.names.decorations().0.get(&pointed)?;
        Some((pointed, shapes))
    }

    /// ケースの絞り `kind`（書いた名前空間は `namespace`）が、classify `of` に当たるか。
    fn narrowed_to(&self, kind: &tree::CaseKind, namespace: &str, of: Classified<'_>) -> bool {
        of.taken_by(&case_kind(self.names, namespace, kind))
    }

    /// 宣言 `shape` が、付けた要素に当たるか。
    fn fits(&self, shape: &Shape) -> bool {
        match shape {
            Shape::Plain {
                targets,
                cases,
                namespace,
                ..
            } => {
                let narrowed = |of| {
                    let fits = |kind| self.narrowed_to(kind, namespace, of);
                    cases.iter().any(fits)
                };
                targets.iter().any(|kind| kind == self.kind) && self.of.is_none_or(narrowed)
            }
            Shape::Alias(target, namespace) => {
                let alias = Site {
                    names: self.names,
                    file: self.file,
                    namespace,
                    kind: "decorator",
                    own: &[],
                    of: None,
                };
                match alias.original(&target.name) {
                    Some((_, shape @ Shape::Plain { .. })) => self.fits(shape),
                    _ => true,
                }
            }
        }
    }

    /// 要素の前の適用 `name` の指す宣言の、完全な名前と、同じ名前の宣言の中の番号。
    pub(crate) fn hit(&self, name: &Token) -> Option<(String, usize)> {
        let (name, shapes) = self.declared(name)?;
        let at = shapes.iter().position(|shape| self.fits(shape))?;
        Some((name, at))
    }

    /// 適用の名前 `name` が、デコレータの宣言を指すのに、付けた要素に当たる宣言がないか。
    fn unfit(&self, name: &Token) -> bool {
        let fits = |(_, shapes): (String, &[Shape])| shapes.iter().any(|shape| self.fits(shape));
        self.declared(name).is_some_and(|declared| !fits(declared))
    }

    /// 名前付きデコレータの、`=` の後ろの名前 `name` の指す、先頭のデコレータの宣言と、その完全な名前。
    fn original(&self, name: &Token) -> Option<(String, &Shape)> {
        let entry = self.pointed(name)?;
        if entry.sort != Some(Sort::Decorator) {
            return None;
        }
        let name = named(entry);
        let shapes = self.names.decorations().0.get(&name)?;
        Some((name, &shapes[0]))
    }

    /// 名前付きデコレータの、`=` の後ろの名前 `name` の指す宣言の、完全な名前。
    pub(crate) fn origin(&self, name: &Token) -> Option<String> {
        self.pointed(name).map(named)
    }

    /// 名前付きデコレータの、`=` の後ろの適用の、元のデコレータの `name` と、引数。
    pub(crate) fn alias_target(&self, target: &tree::Decorator) -> (String, Vec<Arg>) {
        let Some((name, shape)) = self.original(&target.name) else {
            return (MISSING_DECORATOR.to_string(), Vec::new());
        };
        let written = self.lowered(&target.args);
        let args = match shape {
            Shape::Plain { params, rest, .. } => args(written, params, rest.as_ref()),
            Shape::Alias(..) => args(written, &[], None),
        };
        (name, args)
    }

    fn application(&self, name: &Token, written: Vec<Written>, span: Span) -> Application {
        let hit = self.declared(name).and_then(|(name, shapes)| {
            let shape = shapes.iter().find(|shape| self.fits(shape))?;
            Some((name, shape))
        });
        match hit {
            Some((name, Shape::Plain { params, rest, .. })) => Application {
                decorator: name,
                via: None,
                args: args(written, params, rest.as_ref()),
                span,
            },
            Some((name, Shape::Alias(target, namespace))) => {
                let alias = Site {
                    names: self.names,
                    file: self.file,
                    namespace,
                    kind: "decorator",
                    own: &[],
                    of: None,
                };
                let (decorator, args) = alias.alias_target(target);
                Application {
                    decorator,
                    via: Some(name),
                    args,
                    span,
                }
            }
            None => Application {
                decorator: MISSING_DECORATOR.to_string(),
                via: None,
                args: Vec::new(),
                span,
            },
        }
    }

    /// 説明のコメントのタグ、要素の前の適用の順。
    pub(crate) fn applied(
        &self,
        doc: Option<&Token>,
        written: &[tree::Decorator],
    ) -> Vec<Application> {
        let mut found = Vec::new();
        for (name, text) in doc.map(decorator_tags).unwrap_or_default() {
            let mut start = name.range.start.clone();
            // 名前の前の `@`
            start.col -= 1;
            let text = ArgValue::Literal(LiteralValue {
                literal: Literal::String(StringLiteral { value: text }),
            });
            let span = span(self.file, &start, &name.range.end);
            found.push(self.application(&name, vec![(None, text)], span));
        }
        for decorator in written {
            let range = &decorator.range;
            let span = span(self.file, &range.start, &range.end);
            found.push(self.application(&decorator.name, self.lowered(&decorator.args), span));
        }
        found
    }
}

/// 引数の名前（書いた順）。
pub(crate) fn owned(params: &[tree::Param]) -> Vec<String> {
    params.iter().map(|param| param.name.text.clone()).collect()
}

/// 種類 `kind` の要素の、修飾に書いた適用の IR。`own` は、値に、名前を書ける、宣言の引数の名前。
pub(crate) fn applied(
    names: &Names,
    (file, namespace): (&str, &str),
    kind: &str,
    own: &[String],
    modifiers: &Modifiers,
) -> Vec<Application> {
    let site = Site {
        names,
        file,
        namespace,
        kind,
        own,
        of: None,
    };
    site.applied(modifiers.doc.as_ref(), &modifiers.decorators)
}

/// classify `of` のケースの、修飾に書いた適用の IR。
pub(crate) fn applied_to_case(
    names: &Names,
    (file, namespace): (&str, &str),
    of: Classified<'_>,
    modifiers: &Modifiers,
) -> Vec<Application> {
    let site = Site {
        names,
        file,
        namespace,
        kind: "case",
        own: &[],
        of: Some(of),
    };
    site.applied(modifiers.doc.as_ref(), &modifiers.decorators)
}

/// 呼び出し式に書いた適用の IR。
pub(crate) fn applied_to_call(
    names: &Names,
    (file, namespace): (&str, &str),
    written: &[tree::Decorator],
) -> Vec<Application> {
    let site = Site {
        names,
        file,
        namespace,
        kind: "call",
        own: &[],
        of: None,
    };
    site.applied(None, written)
}

/// 適用を書ける所: 付け先の種類と、そこに書いた、説明のコメントと、適用。
pub(crate) type Placed<'a> = (&'static str, Option<&'a Token>, &'a [tree::Decorator]);

fn collect_call_sites<'a>(statements: &'a [tree::Stmt], found: &mut Vec<Placed<'a>>) {
    fn in_expr<'a>(expr: &'a tree::Expr, found: &mut Vec<Placed<'a>>) {
        match expr {
            tree::Expr::Call(call) => {
                if !call.decorators.is_empty() {
                    found.push(("call", None, call.decorators.as_slice()));
                }
            }
            tree::Expr::Match(matched) => in_arms(&matched.body, found),
            tree::Expr::Atom(_) => {}
        }
    }
    fn in_arm_body<'a>(body: &'a tree::ArmBody, found: &mut Vec<Placed<'a>>) {
        match body {
            tree::ArmBody::Call(call) => {
                if !call.decorators.is_empty() {
                    found.push(("call", None, call.decorators.as_slice()));
                }
            }
            tree::ArmBody::Block(block) => collect_call_sites(&block.statements, found),
            tree::ArmBody::Atom(_) | tree::ArmBody::Throw(_) => {}
        }
    }
    fn in_arms<'a>(arms: &'a tree::MatchArms, found: &mut Vec<Placed<'a>>) {
        for arm in &arms.arms {
            in_arm_body(&arm.body, found);
        }
        if let Some(else_arm) = &arms.rest {
            in_arm_body(&else_arm.body, found);
        }
    }
    for stmt in statements {
        match &stmt.form {
            tree::StmtForm::Call(call) => {
                if !call.decorators.is_empty() {
                    found.push(("call", None, call.decorators.as_slice()));
                }
            }
            tree::StmtForm::Val(val) => {
                if let Some(value) = &val.value {
                    in_expr(value, found);
                }
            }
            tree::StmtForm::Assign(assign) => in_expr(&assign.value, found),
            tree::StmtForm::Collect(collect) => in_expr(&collect.value, found),
            tree::StmtForm::Return(expr) => in_expr(expr, found),
            tree::StmtForm::Match(matched) => in_arms(&matched.body, found),
            tree::StmtForm::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    match arm {
                        tree::Arm::Block(block) => collect_call_sites(&block.statements, found),
                        tree::Arm::Single(single) => {
                            collect_call_sites(std::slice::from_ref(single), found);
                        }
                    }
                }
            }
            tree::StmtForm::For(looped) => collect_call_sites(&looped.body.statements, found),
            tree::StmtForm::Try(tried) => {
                collect_call_sites(&tried.body.statements, found);
                match &tried.handler {
                    tree::Handler::Block(block) => collect_call_sites(&block.statements, found),
                    tree::Handler::Arms(arms) => in_arms(&arms.body, found),
                }
            }
        }
    }
}

fn members<'a>(members: &'a [tree::Member], found: &mut Vec<Placed<'a>>) {
    for member in members {
        let modifiers = match member {
            tree::Member::Field(field) => &field.modifiers,
            tree::Member::Override(field) => &field.modifiers,
            tree::Member::Index(_) => continue,
        };
        found.push(("field", modifiers.doc.as_ref(), &modifiers.decorators));
    }
}

fn params<'a>(params: &'a [tree::Param], found: &mut Vec<Placed<'a>>) {
    for param in params {
        found.push(("param", None, &param.decorators));
    }
}

fn head<'a>(kind: &'static str, modifiers: &'a Modifiers) -> Placed<'a> {
    (kind, modifiers.doc.as_ref(), &modifiers.decorators)
}

/// 宣言一つに書いた適用（書いた順）。
pub(crate) fn sites(tree: &Tree) -> Vec<Placed<'_>> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(decl) => {
            found.push(head("model", &decl.modifiers));
            members(&decl.members, &mut found);
        }
        Tree::Scalar(decl) => found.push(head("scalar", &decl.modifiers)),
        Tree::Union(decl) => {
            found.push(head("union", &decl.modifiers));
            for member in &decl.members {
                if let Some(tree::ArmType::Inline(inline)) = &member.type_ {
                    members(&inline.members, &mut found);
                }
            }
        }
        Tree::State(decl) => found.push(head("state", &decl.modifiers)),
        Tree::Exception(decl) => {
            found.push(head("exception", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Effect(decl) => {
            found.push(head("effect", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Read(decl) => {
            found.push(head("read", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Classify(decl) => {
            found.push(head("classify", &decl.modifiers));
            for case in &decl.cases {
                found.push(head("case", &case.modifiers));
            }
        }
        Tree::Op(decl) => {
            found.push(head("op", &decl.modifiers));
            params(&decl.params, &mut found);
            if let Some(body) = &decl.body {
                collect_call_sites(&body.statements, &mut found);
            }
        }
        Tree::Decorator(decl) => {
            let modifiers = match decl {
                DecoratorDecl::Fn(decl) => &decl.modifiers,
                DecoratorDecl::For(decl) => &decl.modifiers,
                DecoratorDecl::Alias(decl) => &decl.modifiers,
            };
            found.push(head("decorator", modifiers));
            if let DecoratorDecl::Fn(decl) = decl {
                if let Some(body) = &decl.body {
                    collect_call_sites(&body.statements, &mut found);
                }
            }
        }
        Tree::Ambient(decl) => found.push(head("ambient", &decl.modifiers)),
        Tree::Bind(_) => {}
    }
    found
}

/// 宣言の並びの番号ごとの、classify。
pub(crate) fn classified<'a>(decls: &'a [(usize, &str, Decl)]) -> HashMap<usize, &'a Classify> {
    let classifies = decls.iter().filter_map(|(order, _, decl)| match decl {
        Decl::Classify(classify) => Some((*order, classify)),
        _ => None,
    });
    classifies.collect()
}

/// ANALYZER_REQ86
pub(crate) fn unfit(names: &Names) -> Vec<ParseError> {
    let classifies = classifies::built(names);
    let classified = classified(&classifies);
    let mut found = Vec::new();
    for (order, (file, placed)) in names.trees().enumerate() {
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        for (kind, doc, written) in sites(&placed.tree) {
            let site = Site {
                names,
                file,
                namespace: &placed.namespace,
                kind,
                own: &[],
                of: of.filter(|_| kind == "case"),
            };
            let tags = doc.map(decorator_tags).unwrap_or_default();
            let tagged = tags.iter().map(|(name, _)| name);
            for name in tagged.chain(written.iter().map(|decorator| &decorator.name)) {
                if site.unfit(name) {
                    let message = format!("{} には、{kind} に付けられる宣言がない", shown(name));
                    found.push(error(Rule::DecReq1, file, name.clone(), message));
                }
            }
        }
    }
    found
}
