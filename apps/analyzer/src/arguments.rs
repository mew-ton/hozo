//! デコレータの適用の引数の、数と名前の誤り（ANALYZER_REQ87）と、値の型の誤り（ANALYZER_REQ83）。

use std::collections::HashMap;

use hozo_common::generated::Range;
use hozo_ir::generated::{
    AnyOf, Atom, Decl, Decorator, DurationLiteral, ListAtom, ListItem, Literal, LiteralAtom,
    NameAtom, OpParam, Param, ParamType, Type,
};
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree};
use crate::applied::{classified, sites, Classified, Site};
use crate::bodies::{bare, firsts, missing_type, optional, seen, Body, Position, Put, Subset};
use crate::built::literal;
use crate::generated::{ParseError, Rule, Token};
use crate::lexeme::{duration_nanos, lexeme, Lexeme};
use crate::message::{error, shown};
use crate::names::Names;

/// 型を持たない値として読む名前の、`NameAtom.path`: 字句にならない綴りなので、見えている名前に、当たらない。
const UNTYPED: &str = "$untyped";

/// 書いた値の、初めから終わりまでを、字句一つにしたもの。
fn token(written: &tree::ArgValue) -> Token {
    match written {
        tree::ArgValue::List(list) => Token {
            text: "[…]".to_string(),
            range: list.range.clone(),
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

fn is_literal(term: &Token) -> bool {
    matches!(
        lexeme(&term.text),
        Lexeme::Str | Lexeme::Int | Lexeme::Float | Lexeme::Duration
    ) || term.text == "true"
        || term.text == "false"
}

struct Checked<'a> {
    body: Body<'a>,
    /// 値に、名前を書ける、宣言の引数の名前。
    own: &'a [String],
    firsts: &'a HashMap<String, Decl>,
}

impl Checked<'_> {
    fn atom(&self, written: &tree::ArgValue) -> Atom {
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
                [term] if self.own.contains(&term.text) => name(&term.text, &term.range),
                _ => name(UNTYPED, &token(written).range),
            },
        }
    }

    /// 受ける側の型 `to` に書いた値 `written`（読んだ値は `atom`）と、並びの中の、型の誤り。
    fn check(&self, written: &tree::ArgValue, atom: &Atom, to: &Type) {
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
        if let (tree::ArgValue::List(written), Atom::List(list), Type::Array(inner)) =
            (written, atom, bare(target))
        {
            for (written, item) in written.items.iter().zip(&list.items) {
                self.check(written, &item.value, &inner.of);
            }
        }
    }

    /// 宣言の引数 `param` が受ける値 `written` の、型の誤り。
    fn value(&self, written: &tree::ArgValue, param: &Param) {
        let several = matches!(written, tree::ArgValue::Terms(terms) if terms.len() > 1);
        let refuse = |message: &str| self.body.mistake(Rule::TypeReq4, token(written), message);
        match &param.type_ {
            ParamType::Any(any) => {
                let set = matches!(any.of, AnyOf::Exception | AnyOf::Effect);
                let refused = match written {
                    tree::ArgValue::List(_) => true,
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
                    [only] => self.check(written, &atom, &receiving(only)),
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
    fn arguments(&self, written: &[tree::Arg], params: &[Param]) {
        let plain: Vec<&Param> = params.iter().filter(|param| !param.rest).collect();
        let rest = params.iter().find(|param| param.rest);
        for (at, arg) in written.iter().enumerate() {
            let param = match (&arg.name, plain.get(at), rest) {
                (Some(name), ..) => plain.iter().find(|param| param.name == name.text).copied(),
                (None, Some(param), _) => Some(*param),
                (None, None, rest) => rest,
            };
            if let Some(param) = param {
                self.value(&arg.value, param);
            }
        }
    }
}

/// 宣言の完全な名前ごとの、デコレータの宣言（書いた順）。
fn decorators<'a>(decls: &'a [(usize, &str, Decl)]) -> HashMap<&'a str, Vec<&'a Decorator>> {
    let mut found: HashMap<&str, Vec<&Decorator>> = HashMap::new();
    for (_, _, decl) in decls {
        if let Decl::Decorator(decl) = decl {
            found.entry(decl.name.as_str()).or_default().push(decl);
        }
    }
    found
}

/// 書いた引数 `written` の、初めから終わりまでを、字句一つにしたもの。
fn span(written: &[tree::Arg]) -> Option<Token> {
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
fn miscounted(applied: &tree::Decorator, params: &[Param]) -> Vec<(Token, String)> {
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
                None if rest.is_some_and(|rest| rest.name == name.text) => {
                    let message = format!("残りの引数 {} には、名前では渡せない", shown(name));
                    found.push((name.clone(), message));
                }
                None => found.push((name.clone(), format!("引数 {} は、宣言にない", shown(name)))),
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

/// ANALYZER_REQ87
pub(crate) fn miscounted_applications(
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Vec<ParseError> {
    let decorators = decorators(decls);
    let classified = classified(decls);
    let mut mistakes = Vec::new();
    for (order, (file, placed)) in names.trees().enumerate() {
        let namespace = placed.namespace.as_str();
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        let site = |kind| Site {
            names,
            file,
            namespace,
            kind,
            own: &[],
            of: of.filter(|_| kind == "case"),
        };
        for (kind, _, written) in sites(&placed.tree) {
            for applied in written {
                let declared = site(kind)
                    .hit(&applied.name)
                    .and_then(|(name, at)| decorators.get(name.as_str())?.get(at).copied());
                let Some(declared) = declared else { continue };
                if declared.alias.is_none() {
                    let found = miscounted(applied, &declared.params).into_iter();
                    mistakes.extend(
                        found.map(|(at, message)| error(Rule::DecReq11, file, at, message)),
                    );
                } else if let Some(at) = span(&applied.args) {
                    let message = format!(
                        "名前付きデコレータ {} は、引数を固定しているので、引数を渡せない",
                        shown(&applied.name)
                    );
                    mistakes.push(error(Rule::DecReq11, file, at, message));
                }
            }
        }
        if let Tree::Decorator(DecoratorDecl::Alias(alias)) = &placed.tree {
            let target = &alias.target;
            let origin = site("decorator").origin(&target.name);
            let declared = origin.and_then(|name| decorators.get(name.as_str())?.first().copied());
            let Some(declared) = declared else { continue };
            if declared.alias.is_some() {
                let message = format!("元の {} も、名前付きデコレータ", shown(&target.name));
                mistakes.push(error(Rule::DecReq12, file, target.name.clone(), message));
            } else {
                let found = miscounted(target, &declared.params).into_iter();
                mistakes
                    .extend(found.map(|(at, message)| error(Rule::DecReq12, file, at, message)));
            }
        }
    }
    mistakes
}

/// ANALYZER_REQ83
pub(crate) fn wrongly_applied(
    subset: Subset<'_>,
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Result<Vec<ParseError>, Error> {
    let seen = seen(decls);
    let firsts = firsts(decls);
    let decorators = decorators(decls);
    let mut taking: HashMap<usize, &[OpParam]> = HashMap::new();
    for (order, _, decl) in decls {
        let params = match decl {
            Decl::Op(decl) => &decl.params,
            Decl::Exception(decl) => &decl.params,
            Decl::Effect(decl) => &decl.params,
            Decl::Read(decl) => &decl.params,
            _ => continue,
        };
        taking.insert(*order, params);
    }
    let classified = classified(decls);
    let mut mistakes = Vec::new();
    for (order, (file, placed)) in names.trees().enumerate() {
        let namespace = placed.namespace.as_str();
        let params = taking.get(&order).copied().unwrap_or_default();
        let own: Vec<String> = params.iter().map(|param| param.name.clone()).collect();
        let typed = params
            .iter()
            .map(|param| (param.name.clone(), Some(param.type_.clone())));
        let place = (file, namespace);
        let checked = Checked {
            body: Body::new(names, &seen, place, &firsts, subset, typed.collect()),
            own: &own,
            firsts: &firsts,
        };
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        let site = |kind| Site {
            names,
            file,
            namespace,
            kind,
            own: &own,
            of: of.filter(|_| kind == "case"),
        };
        for (kind, _, written) in sites(&placed.tree) {
            for decorator in written {
                let declared = site(kind)
                    .hit(&decorator.name)
                    .and_then(|(name, at)| decorators.get(name.as_str())?.get(at).copied());
                if let Some(declared) = declared {
                    checked.arguments(&decorator.args, &declared.params);
                }
            }
        }
        if let Tree::Decorator(DecoratorDecl::Alias(alias)) = &placed.tree {
            let origin = site("decorator").origin(&alias.target.name);
            let declared = origin.and_then(|name| decorators.get(name.as_str())?.first().copied());
            if let Some(declared) = declared {
                checked.arguments(&alias.target.args, &declared.params);
            }
        }
        mistakes.append(&mut checked.body.finished()?);
    }
    Ok(mistakes)
}
