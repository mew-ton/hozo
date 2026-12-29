use super::*;

impl<'a> Subjects<'a> {
    pub(super) fn new(names: &'a Names) -> Subjects<'a> {
        let mut states = HashMap::new();
        for written in written(names, state_of) {
            let built = state(names, &written);
            states.entry(built.name).or_insert(built.type_);
        }
        Subjects {
            names,
            ops: first_named(written(names, op_of), |decl| &decl.name),
            opened: Opened::new(names),
            states,
            arms: arm_types(names),
        }
    }

    /// `name` の指す宣言が、アームを持つ union なら、そのアームの型。
    pub(super) fn arms(&self, name: &str) -> Option<&Vec<Type>> {
        let armed = self.names.index().sort(name) == Some(Sort::Arms);
        self.arms.get(name).filter(|_| armed)
    }

    /// 名前だけの型の式が指す、種類 `sort` の宣言。
    pub(super) fn pointed(
        &self,
        expr: &TypeExpr,
        namespace: &str,
        sort: Sort,
    ) -> Option<&'a Entry> {
        match &expr.prefix {
            TypePrefix::Named(name) if bare(expr) => {
                target(self.names, name, namespace, Place::Unjudged)
                    .filter(|entry| entry.sort == Some(sort))
            }
            _ => None,
        }
    }

    /// `fn` の宣言 `op` の、戻り値の型の式。`void` と `never` は、型の式でない。
    pub(super) fn value(&self, op: &str) -> Option<(&Written<'a, OpDecl>, &'a TypeExpr)> {
        let written = self.ops.get(op)?;
        match written.decl.type_.as_ref()?.returns.as_ref()? {
            TypeOrKeyword::Typed(expr) => Some((written, expr)),
            TypeOrKeyword::Keyword(_) => None,
        }
    }

    pub(super) fn valued(&self, op: &str) -> bool {
        self.value(op).is_some()
    }

    pub(super) fn returned(&self, op: &str) -> Type {
        match self.value(op) {
            Some((written, expr)) => lowered(
                self.names,
                expr,
                written.namespace,
                Place::Type,
                MISSING_TYPE,
            ),
            None => stand_in(),
        }
    }

    /// 型の式が、名前だけで指す state の `name` と、その `type`。
    pub(super) fn stated(&self, expr: &TypeExpr, namespace: &str) -> (String, Type) {
        let found = self
            .pointed(expr, namespace, Sort::State)
            .and_then(|entry| {
                let name = fqn(&entry.namespace, &entry.name.text);
                let type_ = self.states.get(&name)?.clone();
                Some((name, type_))
            });
        found.unwrap_or_else(|| (MISSING_STATE.to_string(), stand_in()))
    }

    /// 対象と、対象の型。
    pub(super) fn subject(
        &self,
        written: &tree::ClassifySubject,
        namespace: &str,
    ) -> (ClassifySubject, Type) {
        let exprs = match written {
            tree::ClassifySubject::Never(_) => {
                let never = Type::Never(NeverType {});
                return (
                    ClassifySubject::Type(TypeSubject { type_: never }),
                    stand_in(),
                );
            }
            tree::ClassifySubject::AnyException(_) => {
                return (ClassifySubject::Exception(ExceptionSubject {}), stand_in());
            }
            tree::ClassifySubject::Types(exprs) => exprs,
        };
        if let [expr] = exprs.as_slice() {
            if let Some(entry) = self.pointed(expr, namespace, Sort::Op) {
                let op = fqn(&entry.namespace, &entry.name.text);
                let type_ = self.returned(&op);
                let subject = OpSubject {
                    op,
                    type_: type_.clone(),
                };
                return (ClassifySubject::Op(subject), type_);
            }
            if self.pointed(expr, namespace, Sort::State).is_none() {
                let type_ = lowered(self.names, expr, namespace, Place::Type, MISSING_TYPE);
                let subject = TypeSubject {
                    type_: type_.clone(),
                };
                return (ClassifySubject::Type(subject), type_);
            }
        }
        let states = exprs
            .iter()
            .map(|expr| self.stated(expr, namespace).0)
            .collect();
        (
            ClassifySubject::States(StatesSubject { states }),
            stand_in(),
        )
    }

    pub(super) fn narrowed(&self, subject: &Type, to: &Type) -> NarrowBy {
        if matches!(subject, Type::Optional(inner) if equal(&inner.of, to)) {
            return NarrowBy::Presence;
        }
        if let Type::Ref(named) = subject {
            let arms = self.arms(&named.target);
            if arms.is_some_and(|arms| arms.iter().any(|arm| equal(arm, to))) {
                return NarrowBy::Variant;
            }
        }
        let present = match subject {
            Type::Optional(inner) => &inner.of,
            other => other,
        };
        if let (Type::Ref(named), Type::Literal(_)) = (present, to) {
            let arms = self.arms(&named.target);
            if arms.is_some_and(|arms| arms.iter().any(|arm| equal(arm, to))) {
                return NarrowBy::Variant;
            }
        }
        let boolean = matches!(present, Type::Core(core) if core.name == CoreName::Boolean);
        let flag =
            matches!(to, Type::Literal(literal) if matches!(literal.literal, Literal::Boolean(_)));
        if boolean && flag {
            return NarrowBy::Literal;
        }
        NarrowBy::Predicate
    }

    pub(super) fn typed(
        &self,
        written: &Written<'_, ClassifyDecl>,
        stated: bool,
        subject: &Type,
        typing: &ValueTyping,
    ) -> Typed {
        let (state, subject) = if stated {
            let (state, type_) = self.stated(&typing.subject, written.namespace);
            (Some(state), type_)
        } else {
            (None, subject.clone())
        };
        let (by, type_, typed) = match &typing.type_ {
            TypeOrKeyword::Keyword(word) if word.text == "none" => {
                (NarrowBy::None, subject.clone(), false)
            }
            TypeOrKeyword::Keyword(_) => (NarrowBy::Else, subject.clone(), false),
            TypeOrKeyword::Typed(expr) => {
                let to = lowered(
                    self.names,
                    expr,
                    written.namespace,
                    Place::Type,
                    MISSING_TYPE,
                );
                (self.narrowed(&subject, &to), to, true)
            }
        };
        Typed {
            typing: CaseTyping {
                state,
                type_,
                by,
                span: span(written.file, &typing.range.start, &typing.range.end),
            },
            subject,
            written: typed,
        }
    }

    /// `as else` と `as none` の型: 残りのアームが、ちょうど一つなら、そのアームの型。
    pub(super) fn rest(&self, typed: &Typed, all: &[&Typed]) -> Option<Type> {
        let Type::Ref(named) = &typed.subject else {
            return None;
        };
        let mut left = self.arms(&named.target)?.iter().filter(|arm| {
            !all.iter().any(|other| {
                other.typing.by == NarrowBy::Variant
                    && other.typing.state == typed.typing.state
                    && equal(&other.typing.type_, arm)
            })
        });
        let only = left.next()?;
        left.next().is_none().then(|| only.clone())
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn classify(&self, written: &Written<'_, ClassifyDecl>) -> Classify {
        let decl = written.decl;
        let (subject, subject_type) = self.subject(&decl.subject, written.namespace);
        let stated = matches!(subject, ClassifySubject::States(_));
        let excepted = matches!(subject, ClassifySubject::Exception(_));
        let mut cases: Vec<Vec<Typed>> = decl
            .cases
            .iter()
            .map(|case| {
                case.typings
                    .iter()
                    .filter_map(|typing| match typing {
                        tree::CaseTyping::Value(typing) => {
                            Some(self.typed(written, stated, &subject_type, typing))
                        }
                        tree::CaseTyping::Exception(_) => None,
                    })
                    .collect()
            })
            .collect();
        let rests: Vec<Vec<Option<Type>>> = {
            let all: Vec<&Typed> = cases.iter().flatten().collect();
            cases
                .iter()
                .map(|typings| {
                    typings
                        .iter()
                        .map(|typed| (!typed.written).then(|| self.rest(typed, &all)).flatten())
                        .collect()
                })
                .collect()
        };
        for (typings, rests) in cases.iter_mut().zip(rests) {
            for (typed, rest) in typings.iter_mut().zip(rests) {
                if let Some(rest) = rest {
                    typed.typing.type_ = rest;
                }
            }
        }
        let decided_by = match &decl.subject {
            tree::ClassifySubject::Never(_) => DecidedBy::None,
            tree::ClassifySubject::AnyException(_) => DecidedBy::Type,
            tree::ClassifySubject::Types(_) => {
                let single = match &subject {
                    ClassifySubject::States(states) => states.states.len() == 1,
                    _ => true,
                };
                let typed = cases.iter().all(|typings| {
                    !typings.is_empty()
                        && typings
                            .iter()
                            .all(|typed| typed.typing.by != NarrowBy::Predicate)
                });
                let distinct = cases.iter().enumerate().all(|(at, typings)| {
                    typings.iter().filter(|typed| typed.written).all(|typed| {
                        !cases[at + 1..]
                            .iter()
                            .flatten()
                            .filter(|other| other.written)
                            .any(|other| equal(&typed.typing.type_, &other.typing.type_))
                    })
                });
                if single && typed && distinct {
                    DecidedBy::Type
                } else {
                    DecidedBy::Predicate
                }
            }
        };
        let first = |by: NarrowBy| {
            let narrowed = |typed: &Typed| typed.typing.by == by;
            cases
                .iter()
                .position(|typings| typings.iter().any(narrowed))
        };
        let one = match &subject {
            ClassifySubject::States(states) => states.states.len() == 1,
            _ => true,
        };
        // 残りのケースが、値がないことだけに当たるのは、ほかのケースが、どれも、値があることで決まるとき
        let rest = first(NarrowBy::Else).filter(|rest| {
            let mut others = cases.iter().enumerate().filter(|(at, _)| at != rest);
            let present = |(_, typings): (usize, &Vec<Typed>)| {
                let presence = |typed: &Typed| typed.typing.by == NarrowBy::Presence;
                !typings.is_empty() && typings.iter().all(presence)
            };
            one && cases.len() > 1 && others.all(present)
        });
        let absent = first(NarrowBy::None)
            .or(rest)
            .map(|at| decl.cases[at].name.text.clone());
        let place = (written.file, written.namespace);
        let name = fqn(written.namespace, &decl.name.text);
        let of = Classified {
            name: &name,
            subject: match &subject {
                ClassifySubject::Type(subject) => Some(&subject.type_),
                _ => None,
            },
        };
        let cases = decl
            .cases
            .iter()
            .zip(cases)
            .map(|(case, typings)| {
                let start = match case.modifiers.decorators.first() {
                    Some(decorator) => &decorator.range.start,
                    None => &case.name.range.start,
                };
                let exceptions = excepted.then(|| {
                    case.typings
                        .iter()
                        .filter_map(|typing| match typing {
                            tree::CaseTyping::Exception(typing) => Some(&typing.exceptions),
                            tree::CaseTyping::Value(_) => None,
                        })
                        .flatten()
                        .flat_map(|name| self.opened.exceptions(name, written.namespace))
                        .collect()
                });
                let rest = excepted.then(|| {
                    case.typings.iter().any(|typing| {
                        matches!(typing, tree::CaseTyping::Exception(typing) if typing.rest.is_some())
                    })
                });
                ClassifyCase {
                    name: case.name.text.clone(),
                    description: described(self.names, written.namespace, &case.modifiers),
                    decorators: applied_to_case(self.names, place, of, &case.modifiers),
                    as_: typings.into_iter().map(|typed| typed.typing).collect(),
                    exceptions,
                    rest,
                    span: span(written.file, start, &case.range.end),
                }
            })
            .collect();
        Classify {
            uses: Vec::new(),
            name,
            description: described(self.names, written.namespace, &decl.modifiers),
            decorators: applied(self.names, place, "classify", &[], &decl.modifiers),
            span: span(written.file, written.start, &decl.range.end),
            project: None,
            exported: decl.modifiers.exported.is_some(),
            subject,
            cases,
            decided_by,
            absent,
        }
    }
}
