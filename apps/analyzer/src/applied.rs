//! デコレータの適用の IR（ANALYZER_REQ62）。

use std::collections::HashMap;

use hozo_ir::generated::{
    Application, Arg, ArgValue, CaseValue, DurationLiteral, ListValue, Literal, LiteralValue,
    RefValue, RefsValue, Span, StringLiteral, VariantValue,
};

use crate::ambient::hozo::analyzer::{self as tree, DecoratorDecl, Modifiers, Tree};
use crate::built::{fqn, literal, span, target};
use crate::decorators::MISSING_DECORATOR;
use crate::docs::MISSING_DECL;
use crate::generated::Token;
use crate::headed::{targets, Entry, Sort};
use crate::lexeme::{duration_nanos, lexeme, Lexeme};
use crate::names::Names;
use crate::resolve::Place;
use crate::tags::decorator_tags;
use crate::unions::{member_targets, MISSING_MEMBER};

enum Shape {
    Plain {
        /// 付け先の種類。
        targets: Vec<String>,
        /// 残りの引数を除く、引数の名前。
        params: Vec<String>,
        rest: Option<String>,
    },
    /// 名前付きデコレータの、`=` の後ろの適用と、書いた名前空間。
    Alias(tree::Decorator, String),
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

/// 適用を付けた要素。
pub(crate) struct Site<'a> {
    pub(crate) names: &'a Names,
    pub(crate) file: &'a str,
    pub(crate) namespace: &'a str,
    /// 付け先の種類。
    pub(crate) kind: &'a str,
    /// 値に、名前を書ける、宣言の引数の名前。
    pub(crate) own: &'a [String],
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

    fn reference(&self, name: &Token) -> ArgValue {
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

    /// 要素の前の適用 `name` の指す宣言が、名前付きデコレータでなければ、その完全な名前と、同じ名前の宣言の中の番号。
    pub(crate) fn plain(&self, name: &Token) -> Option<(String, usize)> {
        let (name, shapes) = self.declared(name)?;
        let at = shapes.iter().position(|shape| match shape {
            Shape::Plain { targets, .. } => targets.iter().any(|kind| kind == self.kind),
            Shape::Alias(..) => true,
        })?;
        matches!(shapes[at], Shape::Plain { .. }).then_some((name, at))
    }

    /// 名前付きデコレータの、`=` の後ろの名前 `name` の指す、先頭の宣言が、名前付きデコレータでなければ、その完全な名前。
    pub(crate) fn origin(&self, name: &Token) -> Option<String> {
        let entry = self.pointed(name)?;
        let name = named(entry);
        let shapes = self.names.decorations().0.get(&name)?;
        let plain = entry.sort == Some(Sort::Decorator) && matches!(shapes[0], Shape::Plain { .. });
        plain.then_some(name)
    }

    /// 名前付きデコレータの、`=` の後ろの適用の、元のデコレータの `name` と、引数。
    pub(crate) fn alias_target(&self, target: &tree::Decorator) -> (String, Vec<Arg>) {
        let origin = self
            .pointed(&target.name)
            .filter(|entry| entry.sort == Some(Sort::Decorator))
            .and_then(|entry| {
                let name = named(entry);
                let shapes = self.names.decorations().0.get(&name)?;
                Some((name, &shapes[0]))
            });
        let Some((name, shape)) = origin else {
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
            let shape = shapes.iter().find(|shape| match shape {
                Shape::Plain { targets, .. } => targets.iter().any(|kind| kind == self.kind),
                Shape::Alias(..) => true,
            })?;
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
    };
    site.applied(modifiers.doc.as_ref(), &modifiers.decorators)
}
