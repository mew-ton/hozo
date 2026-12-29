//! 名前が指すものを探し、宣言を指した名前を記録し、名前と項を IR に写す。

use super::*;

impl Body<'_> {
    /// 宣言 `entry` を指す名前 `name` を、参照にする。
    pub(super) fn refer(&self, name: Token, entry: &Entry) {
        self.referred.borrow_mut().push(Reference {
            file: self.file.to_string(),
            name,
            target: Declared {
                file: entry.file.clone(),
                namespace: entry.namespace.clone(),
                name: entry.name.clone(),
            },
            local: false,
        });
    }

    /// 見えている名前 `name` を、それを宣言した字句への参照にする（ANALYZER_REQ111）。
    pub(super) fn refer_local(&self, name: Token) {
        let local = self.at(&name.text).map(|at| &self.locals[at]);
        if let Some(declared) = local.and_then(|local| local.declared.clone()) {
            self.referred.borrow_mut().push(Reference {
                file: self.file.to_string(),
                name,
                target: Declared {
                    file: self.file.to_string(),
                    namespace: self.namespace.to_string(),
                    name: declared,
                },
                local: true,
            });
        }
    }

    /// 名前 `name` の全体が指す宣言を、参照にする。
    pub(super) fn refer_whole(&self, name: Token) {
        if let Lookup::Found(entry) = self.names.index().lookup(&name, self.namespace) {
            self.refer(name, entry);
        }
    }

    /// 書いた順の、宣言を指した名前。
    pub(super) fn referred(&self) -> Vec<Reference> {
        let mut found = self.referred.take();
        let place = |each: &Reference| (each.name.range.start.line, each.name.range.start.col);
        found.sort_by_key(place);
        found.dedup_by_key(|each| place(each));
        found
    }

    /// 名前 `name` の全体が指す宣言。
    pub(super) fn looked(&self, name: &Token) -> Looked {
        match self.names.index().lookup(name, self.namespace) {
            Lookup::Found(entry) if self.names.hidden_from(self.file, entry) => Looked::Nothing,
            Lookup::Found(entry) => match entry.sort {
                Some(sort) => Looked::Decl(Pointed {
                    sort,
                    name: fqn(&entry.namespace, &entry.name.text),
                    foreign: entry.namespace != self.namespace,
                    exported: entry.exported,
                }),
                None => Looked::Unsettled,
            },
            Lookup::Ambiguous => Looked::Unsettled,
            _ => Looked::Nothing,
        }
    }

    /// 名前の、宣言の部分: 宣言を指す先頭のうち、いちばん短いもの。
    pub(super) fn declared(&self, token: &Token, path: &[String]) -> Rooted {
        // 修飾した名前の、最初の要素は、名前空間の名前として先に読むので、同じ名前の宣言を、指さない。
        let spaced = path.len() > 1 && self.names.index().is_namespace(&path[0]);
        for taken in usize::from(spaced) + 1..=path.len() {
            match self.looked(&piece(token, 0, taken)) {
                Looked::Decl(pointed) => return Rooted::Decl(pointed, taken),
                Looked::Unsettled => return Rooted::Unsettled,
                Looked::Nothing => {}
            }
        }
        Rooted::Nothing
    }

    /// 宣言 `pointed` の先の、最初の要素 `first` が、辿れるか。
    pub(super) fn stepped(&self, pointed: &Pointed, first: &str) -> bool {
        match (pointed.sort, self.seen.get(&pointed.name)) {
            (Sort::Arms, Some(Seen::Arms(arms))) => arms.iter().any(|(arm, _)| arm == first),
            (Sort::Classify | Sort::Raised | Sort::States, Some(Seen::Classify(cases))) => {
                cases.iter().any(|(case, _)| case == first)
            }
            (Sort::State, _) => matches!(first, "post" | "put" | "delete"),
            _ => false,
        }
    }

    /// 名前 `token` の、要素 `taken` 個の宣言の部分の後ろにある、辿れない最初の要素の診断。返すのは、診断にしたか。
    pub(super) fn untraversed(&self, token: &Token, pointed: &Pointed, taken: usize) -> bool {
        let rest = token.text.split('.').count() - taken;
        let first = token.text.split('.').nth(taken);
        let lost = match first {
            None => return false,
            Some(first) if !self.stepped(pointed, first) => taken,
            Some(_) if rest > 1 => taken + 1,
            Some(_) => return false,
        };
        let element = piece(token, lost, lost + 1);
        let message = format!(
            "{} の先に、要素 {} は、辿れない",
            piece(token, 0, lost).text,
            element.text
        );
        self.mistake(Rule::ResReq3, element, &message);
        true
    }

    pub(super) fn unfound(&self, token: &Token) {
        let message = format!("{} が、見つからない", token.text);
        self.mistake(Rule::ResReq1, token.clone(), &message);
    }

    pub(super) fn unaccepted(&self, token: &Token) {
        let message = format!("この位置に、{} は、書けない", token.text);
        self.mistake(Rule::ResReq4, token.clone(), &message);
    }

    /// DEC_REQ19: 型を持たない `decorator fn` の引数で始まる名前か。
    pub(super) fn untyped(&self, head: &str, token: &Token) -> bool {
        if !self.untyped.iter().any(|name| name == head) {
            return false;
        }
        let message = format!(
            "デコレータの引数 {head} は、型を一つ書いた値の引数でないので、本体では読めない"
        );
        self.mistake(Rule::DecReq19, piece(token, 0, 1), &message);
        true
    }

    /// ANALYZER_REQ92: 包む相手の呼び出しの、引数と、書いた所。
    pub(super) fn proceeded(&self, call: &tree::Call) {
        if let Some(first) = call.args.first() {
            let message = format!(
                "包んだ関数の呼び出し {}() に、引数は書かない",
                call.name.text
            );
            self.mistake(Rule::DecReq15, value_token(first), &message);
        }
        let at = Token {
            text: call.name.text.clone(),
            range: call.range.clone(),
        };
        if self.confined > 0 {
            let message = format!(
                "包んだ関数の呼び出し {}() は、for と disjoint の中には書けない",
                call.name.text
            );
            return self.mistake(Rule::DecReq15, at, &message);
        }
        let misplaced = self
            .tries
            .iter()
            .any(|first| first.as_ref() != Some(&call.range));
        if misplaced {
            let message = format!(
                "包んだ関数の呼び出し {}() は、catch のブロックには書けず、try のブロックなら、その最初の文",
                call.name.text
            );
            self.mistake(Rule::DecReq15, at, &message);
        }
    }

    /// ANALYZER_REQ81 の、値の位置の名前。
    pub(super) fn value_name(&self, token: &Token) {
        let path: Vec<String> = elements(&token.text).map(str::to_string).collect();
        if self.wrapped == Some(path[0].as_str()) {
            let message = format!("包んだ関数の引数 {} は、呼び出しとしてだけ書ける", path[0]);
            return self.mistake(Rule::DecReq15, piece(token, 0, 1), &message);
        }
        if self.untyped(&path[0], token) {
            return;
        }
        if self.local(&path[0]).is_some() {
            return;
        }
        let (pointed, taken) = match self.declared(token, &path) {
            Rooted::Unsettled => return,
            Rooted::Nothing => return self.unfound(token),
            Rooted::Decl(pointed, taken) => (pointed, taken),
        };
        match pointed.sort {
            Sort::State => {
                if pointed.foreign {
                    let message = format!("別の名前空間のstate {} は、読めない", pointed.name);
                    self.mistake(Rule::ResReq5, piece(token, 0, taken), &message);
                }
                return;
            }
            Sort::Ambient => {
                if pointed.foreign && !pointed.exported {
                    let message = format!(
                        "別の名前空間の export でない ambient の値 {} は、読めない",
                        pointed.name
                    );
                    self.mistake(Rule::ResReq10, piece(token, 0, taken), &message);
                }
                return;
            }
            _ => {}
        }
        if self.untraversed(token, &pointed, taken) {
            return;
        }
        if let (Sort::Arms, Some(Seen::Arms(arms)), Some(last)) =
            (pointed.sort, self.seen.get(&pointed.name), path.get(taken))
        {
            let valued = arms
                .iter()
                .any(|(arm, value)| arm == last && value.is_some());
            if !valued {
                let message = format!(
                    "アーム {} は、型が、リテラルの型でないので、値にならない",
                    token.text
                );
                self.mistake(Rule::ResReq9, token.clone(), &message);
            }
            return;
        }
        self.unaccepted(token);
    }

    /// ANALYZER_REQ81 の、呼び出しの名前。
    pub(super) fn called_name(&self, token: &Token) {
        let path: Vec<String> = elements(&token.text).map(str::to_string).collect();
        if self.wrapped == Some(path[0].as_str()) || self.untyped(&path[0], token) {
            return;
        }
        if self.local(&path[0]).is_some() {
            let atom = self.name_atom(token);
            self.reach(token, &atom);
            if self.atom_type(&atom).is_some_and(|found| !missing(&found)) {
                self.unaccepted(token);
            }
            return;
        }
        let (pointed, taken) = match self.declared(token, &path) {
            Rooted::Unsettled => return,
            Rooted::Nothing => return self.unfound(token),
            Rooted::Decl(pointed, taken) => (pointed, taken),
        };
        if self.untraversed(token, &pointed, taken) {
            return;
        }
        let rest = path.len() - taken;
        match pointed.sort {
            Sort::Op | Sort::Read | Sort::Effect => {
                let implicit = match self.firsts.get(&pointed.name) {
                    Some(Decl::Op(decl)) => decl.implicit,
                    Some(Decl::Read(decl)) => decl.implicit,
                    Some(Decl::Effect(decl)) => decl.implicit,
                    _ => false,
                };
                if implicit {
                    self.unaccepted(token);
                }
            }
            Sort::State if rest == 1 => {
                if pointed.foreign {
                    let message =
                        format!("別の名前空間の state {} の操作は、呼べない", pointed.name);
                    self.mistake(Rule::ResReq5, token.clone(), &message);
                }
            }
            _ => self.unaccepted(token),
        }
    }

    pub(super) fn pointed(&self, name: &Token) -> Option<(Sort, String)> {
        match self.looked(name) {
            Looked::Decl(pointed) => Some((pointed.sort, pointed.name)),
            _ => None,
        }
    }

    pub(super) fn name_atom(&self, token: &Token) -> Atom {
        let path: Vec<String> = elements(&token.text).map(str::to_string).collect();
        let span = self.span(&token.range);
        let written = |path| {
            Atom::Name(NameAtom {
                path,
                span: span.clone(),
            })
        };
        if self.local(&path[0]).is_some() {
            self.refer_local(piece(token, 0, 1));
        }
        match self.local(&path[0]) {
            Some(true) if path.len() > 1 => {
                let inner = self.caught.iter().rev().find(|each| each.name == path[0]);
                let atom = CaughtAtom {
                    name: path[0].clone(),
                    exceptions: inner
                        .map(|found| found.exceptions.clone())
                        .unwrap_or_default(),
                    path: path[1..].to_vec(),
                    span,
                };
                return Atom::Caught(atom);
            }
            Some(_) => return written(path),
            None => {}
        }
        let spaced = path.len() > 1 && self.names.index().is_namespace(&path[0]);
        let declared = (usize::from(spaced) + 1..=path.len()).find_map(|taken| {
            let head = Token {
                text: path[..taken].join("."),
                ..token.clone()
            };
            Some((self.pointed(&head)?, taken))
        });
        let Some(((sort, name), taken)) = declared else {
            return written(path);
        };
        let rest = path[taken..].to_vec();
        let part = || piece(token, 0, taken);
        match (sort, self.seen.get(&name)) {
            (Sort::State, _) => {
                self.refer_whole(part());
                Atom::State(StateAtom {
                    state: name,
                    path: rest,
                    span,
                })
            }
            (Sort::Ambient, _) => {
                self.refer_whole(part());
                Atom::Ambient(AmbientAtom {
                    ambient: name,
                    path: rest,
                    span,
                })
            }
            (Sort::Arms, Some(Seen::Arms(arms))) if rest.len() == 1 => {
                let arm = arms.iter().find(|(arm, _)| arm == &rest[0]);
                match arm.and_then(|(_, value)| value.clone()) {
                    Some(literal) => {
                        self.refer_whole(part());
                        Atom::Literal(LiteralAtom { literal, span })
                    }
                    None => written(path),
                }
            }
            _ => written(path),
        }
    }

    pub(super) fn primary(&self, primary: &tree::Primary) -> Atom {
        match primary {
            tree::Primary::Path(token) => {
                self.value_name(token);
                let atom = self.name_atom(token);
                self.unread(token, &atom);
                self.reach(token, &atom);
                atom
            }
            tree::Primary::Literal(token) => Atom::Literal(LiteralAtom {
                literal: if lexeme(&token.text) == Lexeme::Duration {
                    Literal::Duration(DurationLiteral {
                        value: duration_nanos(&token.text),
                    })
                } else {
                    literal(token)
                },
                span: self.span(&token.range),
            }),
            tree::Primary::None(token) => Atom::None(NoneAtom {
                span: self.span(&token.range),
            }),
            tree::Primary::Record(record) => Atom::Record(RecordAtom {
                fields: record
                    .fields
                    .iter()
                    .map(|field| RecordField {
                        name: field.name.text.clone(),
                        value: match &field.value {
                            Some(value) => self.atom(value),
                            None => {
                                self.value_name(&field.name);
                                let atom = self.name_atom(&field.name);
                                self.unread(&field.name, &atom);
                                atom
                            }
                        },
                        arm: None,
                    })
                    .collect(),
                span: self.span(&record.range),
            }),
            tree::Primary::List(list) => Atom::List(ListAtom {
                type_: missing_type(),
                items: list
                    .items
                    .iter()
                    .map(|item| ListItem {
                        value: self.atom(item),
                        arm: None,
                    })
                    .collect(),
                span: self.span(&list.range),
            }),
        }
    }

    pub(super) fn terms(&self, terms: &[tree::Primary]) -> Atom {
        let [first, rest @ ..] = terms else {
            unreachable!("an atom has a term")
        };
        let Some(last) = rest.last() else {
            return self.primary(first);
        };
        let mut value = self.primary(first);
        self.place(&mut value, None);
        let inner = self.present(&value);
        if inner.is_none() && self.known(&Put::Atom(&value)).is_some() {
            let at = value_token(&tree::Atom {
                terms: vec![first.clone()],
            });
            self.mistake(Rule::TypeReq22, at, "`??` の左が、省略できる型でない");
        }
        let mut fallback = self.terms(rest);
        let arm = self.place(&mut fallback, inner.as_ref());
        if let Some(inner) = &inner {
            let written = tree::Atom {
                terms: rest.to_vec(),
            };
            let to = optional(inner.clone());
            self.check(&written, &fallback, Some(&to), Position::Fallback);
            self.filled(&written, &fallback, Some(&to));
        }
        Atom::Coalesce(Box::new(CoalesceAtom {
            type_: self.coalesced(inner, &fallback),
            value,
            fallback,
            arm,
            span: span(
                self.file,
                &primary_range(first).start,
                &primary_range(last).end,
            ),
        }))
    }

    pub(super) fn atom(&self, atom: &tree::Atom) -> Atom {
        self.terms(&atom.terms)
    }
}
