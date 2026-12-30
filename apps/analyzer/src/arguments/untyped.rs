use super::*;

/// 型を持たない値として読む名前の、`NameAtom.path`: 字句にならない綴りなので、見えている名前に、当たらない。
pub(super) const UNTYPED: &str = "$untyped";

/// 書いた値の、初めから終わりまでを、字句一つにしたもの。
pub(super) fn token(written: &tree::ArgValue) -> Token {
    match written {
        tree::ArgValue::List(list) => Token {
            text: "[…]".to_string(),
            range: list.range.clone(),
        },
        tree::ArgValue::Record(record) => Token {
            text: "{…}".to_string(),
            range: record.range.clone(),
        },
        tree::ArgValue::Terms(terms) => {
            let texts: Vec<&str> = terms.iter().map(|term| term.text.as_str()).collect();
            match (terms.first(), terms.last()) {
                (Some(first), Some(last)) => Token {
                    text: texts.join(" | "),
                    range: Range {
                        start: first.range.start.clone(),
                        end: last.range.end.clone(),
                    },
                },
                _ => unreachable!("an argument value has a term"),
            }
        }
    }
}

fn is_unknown(type_: &Type) -> bool {
    matches!(bare(type_), Type::Core(core) if core.name == CoreName::Unknown)
}

pub(super) fn is_literal(term: &Token) -> bool {
    matches!(
        lexeme(&term.text),
        Lexeme::Str | Lexeme::Int | Lexeme::Float | Lexeme::Duration
    ) || term.text == "true"
        || term.text == "false"
}

pub(super) struct Checked<'a> {
    pub(super) body: Body<'a>,
    /// 値に、名前を書ける、宣言の引数の名前。読む適用の付け先で替わる。
    pub(super) own: std::cell::Cell<&'a [String]>,
    pub(super) firsts: &'a HashMap<String, Decl>,
}

impl Checked<'_> {
    pub(super) fn atom(&self, written: &tree::ArgValue) -> Atom {
        let name = |path: &str, range: &Range| {
            Atom::Name(NameAtom {
                path: vec![path.to_string()],
                span: self.body.span(range),
            })
        };
        match written {
            tree::ArgValue::List(list) => Atom::List(ListAtom {
                type_: missing_type(),
                items: list
                    .items
                    .iter()
                    .map(|item| ListItem {
                        value: self.atom(item),
                        arm: None,
                    })
                    .collect(),
                span: self.body.span(&list.range),
            }),
            tree::ArgValue::Record(record) => Atom::Record(RecordAtom {
                fields: record
                    .fields
                    .iter()
                    .map(|field| RecordField {
                        name: field.name.text.clone(),
                        value: self.atom(&field.value),
                        arm: None,
                    })
                    .collect(),
                span: self.body.span(&record.range),
            }),
            tree::ArgValue::Terms(terms) => match terms.as_slice() {
                [term] if lexeme(&term.text) == Lexeme::Duration => Atom::Literal(LiteralAtom {
                    literal: Literal::Duration(DurationLiteral {
                        value: duration_nanos(&term.text),
                    }),
                    span: self.body.span(&term.range),
                }),
                [term] if is_literal(term) => Atom::Literal(LiteralAtom {
                    literal: literal(term),
                    span: self.body.span(&term.range),
                }),
                [term] if self.own.get().contains(&term.text) => name(&term.text, &term.range),
                _ => name(UNTYPED, &token(written).range),
            },
        }
    }

    /// 受ける側の型 `to` に書いた値 `written`（読んだ値は `atom`）と、並びの中の、型の誤り。
    pub(super) fn check(&self, written: &tree::ArgValue, atom: &Atom, to: &Type) {
        let put = Put::Atom(atom);
        if !self
            .body
            .judged(&put, to, Position::Arg, &|| token(written))
        {
            return;
        }
        let target = match self.body.slot(&put, Some(to)) {
            Some((_, arm)) => &arm.type_,
            None => to,
        };
        match (written, atom) {
            (tree::ArgValue::List(written), Atom::List(list)) => {
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (written, item) in written.items.iter().zip(&list.items) {
                    self.check(written, &item.value, &inner.of);
                }
            }
            (tree::ArgValue::Record(written), Atom::Record(record)) => {
                let Some(model) = self.body.model(target) else {
                    return;
                };
                for (at, (written, field)) in written.fields.iter().zip(&record.fields).enumerate()
                {
                    let name = &field.name;
                    let earlier = record.fields[..at].iter().any(|each| &each.name == name);
                    match model.fields.iter().find(|each| &each.name == name) {
                        _ if earlier => self.twice(&written.name),
                        None if self.body.open(model) => {}
                        None => {
                            let message =
                                format!("model `{}` に、項目 `{name}` がない", model.name);
                            self.body
                                .mistake(Rule::TypeReq5, written.name.clone(), &message);
                        }
                        Some(found) => self.check(&written.value, &field.value, &found.type_),
                    }
                }
            }
            _ => {}
        }
    }

    fn twice(&self, name: &Token) {
        let message = format!("項目 `{}` を、二度書いている", name.text);
        self.body.mistake(Rule::TypeReq6, name.clone(), &message);
    }

    /// `unknown` の引数が受ける値 `written` の中の、二度書いた項目。
    fn repeated(&self, written: &tree::ArgValue) {
        match written {
            tree::ArgValue::Record(record) => {
                for (at, field) in record.fields.iter().enumerate() {
                    let earlier = record.fields[..at]
                        .iter()
                        .any(|each| each.name.text == field.name.text);
                    if earlier {
                        self.twice(&field.name);
                    }
                    self.repeated(&field.value);
                }
            }
            tree::ArgValue::List(list) => list.items.iter().for_each(|item| self.repeated(item)),
            tree::ArgValue::Terms(_) => {}
        }
    }

    /// 受ける側の型 `to` に書いた値 `written`（読んだ値は `atom`）の中の、最も外のレコードごとの、BIND_REQ4。
    fn filled(&self, written: &tree::ArgValue, atom: &Atom, to: &Type) {
        match (written, atom) {
            (tree::ArgValue::Record(_), Atom::Record(_)) => {
                let mut found = Vec::new();
                self.body.lacking(atom, to, &[], &[], &mut found);
                if !found.is_empty() {
                    let message = format!("レコードの、必須の項目 {} が、ない", found.join("、"));
                    self.body.mistake(Rule::BindReq4, token(written), &message);
                }
            }
            (tree::ArgValue::List(written), Atom::List(list)) => {
                let target = match self.body.slot(&Put::Atom(atom), Some(to)) {
                    Some((_, arm)) => &arm.type_,
                    None => to,
                };
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (written, item) in written.items.iter().zip(&list.items) {
                    self.filled(written, &item.value, &inner.of);
                }
            }
            _ => {}
        }
    }

    /// 宣言の引数 `param` が受ける値 `written` の、型の誤り。
    pub(super) fn value(&self, written: &tree::ArgValue, param: &Param) {
        let several = matches!(written, tree::ArgValue::Terms(terms) if terms.len() > 1);
        let refuse = |message: &str| self.body.mistake(Rule::TypeReq4, token(written), message);
        match &param.type_ {
            ParamType::Any(any) => {
                let set = matches!(any.of, AnyOf::Exception | AnyOf::Effect);
                let refused = match written {
                    tree::ArgValue::List(_) | tree::ArgValue::Record(_) => true,
                    tree::ArgValue::Terms(terms) => match terms.as_slice() {
                        [term] => is_literal(term),
                        _ => !set,
                    },
                };
                if refused {
                    refuse("値が、`any` の引数に当てはまらない");
                }
            }
            ParamType::Type(taken) if several => {
                let names = |type_: &Type| match type_ {
                    Type::Ref(pointed) => matches!(
                        self.firsts.get(&pointed.target),
                        Some(Decl::Union(union)) if union.arms.is_empty()
                    ),
                    _ => false,
                };
                if !taken.types.iter().any(names) {
                    refuse("`|` でつないだ値は、名前だけの union の引数にだけ書ける");
                }
            }
            ParamType::Type(taken) => {
                let atom = self.atom(written);
                let receiving = |type_: &Type| match param.optional {
                    true => optional(type_.clone()),
                    false => type_.clone(),
                };
                match taken.types.as_slice() {
                    [only] if is_unknown(only) && matches!(written, tree::ArgValue::Record(_)) => {
                        self.repeated(written)
                    }
                    [only] => {
                        self.check(written, &atom, &receiving(only));
                        self.filled(written, &atom, &receiving(only));
                    }
                    types => {
                        let put = Put::Atom(&atom);
                        let fits = |type_: &Type| self.body.fits(&put, &receiving(type_), true);
                        if !types.iter().any(fits) {
                            refuse("値が、引数の、どの型にも当てはまらない");
                        }
                    }
                }
            }
        }
    }

    /// 適用に書いた引数 `written` の、宣言の引数 `params` に対する、型の誤り。
    pub(super) fn arguments(&self, written: &[tree::Arg], params: &[Param]) {
        for (arg, param) in received(written, params) {
            self.value(&arg.value, param);
        }
    }
}

/// 書いた引数 `written` と、その値を受ける、宣言の引数。受ける引数のないものは、除く。
pub(super) fn received<'a>(
    written: &'a [tree::Arg],
    params: &'a [Param],
) -> Vec<(&'a tree::Arg, &'a Param)> {
    let plain: Vec<&Param> = params.iter().filter(|param| !param.rest).collect();
    let rest = params.iter().find(|param| param.rest);
    let taken = written.iter().enumerate().filter_map(|(at, arg)| {
        let param = match (&arg.name, plain.get(at), rest) {
            (Some(name), ..) => plain.iter().find(|param| param.name == name.text).copied(),
            (None, Some(param), _) => Some(*param),
            (None, None, rest) => rest,
        };
        Some((arg, param?))
    });
    taken.collect()
}

/// 宣言の並びの番号ごとの、その宣言の引数。
pub(super) fn taking<'a>(decls: &'a [(usize, &str, Decl)]) -> HashMap<usize, &'a [OpParam]> {
    let mut found: HashMap<usize, &[OpParam]> = HashMap::new();
    for (order, _, decl) in decls {
        let params = match decl {
            Decl::Op(decl) => &decl.params,
            Decl::Exception(decl) => &decl.params,
            Decl::Effect(decl) => &decl.params,
            Decl::Read(decl) => &decl.params,
            _ => continue,
        };
        found.insert(*order, params);
    }
    found
}

/// 宣言の完全な名前ごとの、デコレータの宣言（書いた順）。
pub(super) fn decorators<'a>(
    decls: &'a [(usize, &str, Decl)],
) -> HashMap<&'a str, Vec<&'a Decorator>> {
    let mut found: HashMap<&str, Vec<&Decorator>> = HashMap::new();
    for (_, _, decl) in decls {
        if let Decl::Decorator(decl) = decl {
            found.entry(decl.name.as_str()).or_default().push(decl);
        }
    }
    found
}

/// 書いた引数 `written` の、初めから終わりまでを、字句一つにしたもの。
pub(super) fn span(written: &[tree::Arg]) -> Option<Token> {
    let (first, last) = (written.first()?, written.last()?);
    let start = match &first.name {
        Some(name) => name.range.start.clone(),
        None => token(&first.value).range.start,
    };
    let end = token(&last.value).range.end;
    Some(Token {
        text: "…".to_string(),
        range: Range { start, end },
    })
}

/// 適用 `applied` に書いた引数のうち、数か名前が、宣言の引数 `params` に合わないものの、位置と、文。
pub(super) fn miscounted(applied: &tree::Decorator, params: &[Param]) -> Vec<(Token, String)> {
    let plain: Vec<&Param> = params.iter().filter(|param| !param.rest).collect();
    let rest = params.iter().find(|param| param.rest);
    let mut given: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for (at, arg) in applied.args.iter().enumerate() {
        match (&arg.name, plain.get(at)) {
            (Some(name), _) => match plain.iter().find(|param| param.name == name.text) {
                Some(param) if given.contains(&param.name.as_str()) => {
                    found.push((
                        name.clone(),
                        format!("引数 {} に、二度渡している", shown(name)),
                    ));
                }
                Some(param) => given.push(&param.name),
                None => {
                    let message = format!("名前で渡せる引数に、{} はない", shown(name));
                    found.push((name.clone(), message));
                }
            },
            (None, Some(param)) => given.push(&param.name),
            (None, None) if rest.is_none() => {
                let message = format!("位置の引数が、宣言の引数（{} 個）より多い", plain.len());
                found.push((token(&arg.value), message));
            }
            (None, None) => {}
        }
    }
    let lacking = plain
        .iter()
        .filter(|param| !param.optional && !given.contains(&param.name.as_str()));
    let lacking: Vec<&str> = lacking.map(|param| param.name.as_str()).collect();
    if !lacking.is_empty() {
        let message = format!("省けない引数 {} を、渡していない", lacking.join("、"));
        found.push((applied.name.clone(), message));
    }
    found
}
