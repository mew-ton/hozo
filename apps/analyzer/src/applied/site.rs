use super::*;

impl Site<'_> {
    pub(super) fn pointed(&self, name: &Token) -> Option<&Entry> {
        target(self.names, name, self.namespace, Place::Unjudged)
    }

    /// 名前 `name` が、宣言の引数の名前でなく、名前だけの union を指すか。
    pub(super) fn is_set(&self, name: &Token) -> bool {
        let own = self.own.iter().any(|own| own == &name.text);
        !own && self
            .pointed(name)
            .is_some_and(|entry| entry.sort == Some(Sort::Names))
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

    pub(super) fn value(&self, written: &tree::ArgValue) -> ArgValue {
        match written {
            tree::ArgValue::List(list) => ArgValue::List(ListValue {
                items: list.items.iter().map(|item| self.value(item)).collect(),
            }),
            tree::ArgValue::Record(record) => ArgValue::Record(RecordValue {
                fields: record
                    .fields
                    .iter()
                    .map(|field| ArgField {
                        name: field.name.text.clone(),
                        value: self.value(&field.value),
                    })
                    .collect(),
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
                [term] if !self.is_set(term) => self.reference(term),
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
    pub(super) fn lowered(&self, written: &[tree::Arg]) -> Vec<Written> {
        written
            .iter()
            .map(|arg| {
                let name = arg.name.as_ref().map(|name| name.text.clone());
                (name, self.value(&arg.value))
            })
            .collect()
    }

    /// 名前が指す、デコレータの宣言の並びと、その完全な名前。
    pub(super) fn declared(&self, name: &Token) -> Option<(String, &[Shape])> {
        let pointed = named(self.pointed(name)?);
        let shapes = self.names.decorations().0.get(&pointed)?;
        Some((pointed, shapes))
    }

    /// ケースの絞り `kind`（書いた名前空間は `namespace`）が、classify `of` に当たるか。
    pub(super) fn narrowed_to(
        &self,
        kind: &tree::CaseKind,
        namespace: &str,
        of: Classified<'_>,
    ) -> bool {
        of.taken_by(&case_kind(self.names, namespace, kind))
    }

    /// 宣言 `shape` が、付けた要素に当たるか。
    pub(super) fn fits(&self, shape: &Shape) -> bool {
        match shape {
            Shape::Plain {
                targets,
                cases,
                namespace,
                calls,
                ..
            } => {
                let narrowed = |of| {
                    let fits = |kind| self.narrowed_to(kind, namespace, of);
                    cases.iter().any(fits)
                };
                let wrapping = *calls && self.kind == "call" && self.wraps;
                (wrapping || targets.iter().any(|kind| kind == self.kind))
                    && self.of.is_none_or(narrowed)
            }
            Shape::Alias(target, namespace) => {
                let alias = Site {
                    names: self.names,
                    file: self.file,
                    namespace,
                    kind: "decorator",
                    own: &[],
                    of: None,
                    wraps: false,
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
    pub(super) fn unfit(&self, name: &Token) -> bool {
        let fits = |(_, shapes): (String, &[Shape])| shapes.iter().any(|shape| self.fits(shape));
        self.declared(name).is_some_and(|declared| !fits(declared))
    }

    /// 名前 `name` の指す宣言に、呼び出しに付けられる `decorator fn` があるか。
    pub(super) fn wrapping(&self, name: &Token) -> bool {
        let shapes = self
            .declared(name)
            .map(|(_, shapes)| shapes)
            .unwrap_or_default();
        shapes
            .iter()
            .any(|shape| matches!(shape, Shape::Plain { calls: true, .. }))
    }

    /// 名前付きデコレータの、`=` の後ろの名前 `name` の指す、先頭のデコレータの宣言と、その完全な名前。
    pub(super) fn original(&self, name: &Token) -> Option<(String, &Shape)> {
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

    pub(super) fn application(
        &self,
        name: &Token,
        written: Vec<Written>,
        span: Span,
    ) -> Application {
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
                    wraps: false,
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

pub(super) fn members<'a>(members: &'a [tree::Member], found: &mut Vec<Placed<'a>>) {
    for member in members {
        let modifiers = match member {
            tree::Member::Field(field) => &field.modifiers,
            tree::Member::Override(field) => &field.modifiers,
            tree::Member::Index(_) => continue,
        };
        found.push(("field", modifiers.doc.as_ref(), &modifiers.decorators, None));
    }
}

pub(super) fn params<'a>(params: &'a [tree::Param], found: &mut Vec<Placed<'a>>) {
    for param in params {
        found.push(("param", None, &param.decorators, None));
    }
}

pub(super) fn head<'a>(kind: &'static str, modifiers: &'a Modifiers) -> Placed<'a> {
    (kind, modifiers.doc.as_ref(), &modifiers.decorators, None)
}
