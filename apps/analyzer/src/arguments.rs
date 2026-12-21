//! デコレータの適用の引数の、数と名前の誤り（ANALYZER_REQ87）と、値の型の誤り（ANALYZER_REQ83）。

use std::collections::HashMap;

use hozo_common::generated::Range;
use hozo_ir::generated::{
    AnyOf, ArgValue, Atom, Decl, Decorator, DurationLiteral, EffectTarget, ListAtom, ListItem,
    Literal, LiteralAtom, NameAtom, OpParam, Param, ParamType, Type,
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
use crate::unions::member_targets;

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
        for (arg, param) in received(written, params) {
            self.value(&arg.value, param);
        }
    }
}

/// 書いた引数 `written` と、その値を受ける、宣言の引数。受ける引数のないものは、除く。
fn received<'a>(written: &'a [tree::Arg], params: &'a [Param]) -> Vec<(&'a tree::Arg, &'a Param)> {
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
fn taking<'a>(decls: &'a [(usize, &str, Decl)]) -> HashMap<usize, &'a [OpParam]> {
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

/// 指す宣言のある適用を、書いた順に `visit` に渡す: 適用を付けた要素、書いた適用、指す宣言、名前付きデコレータの宣言の
/// `=` の後ろの適用か。
fn applications(
    names: &Names,
    decls: &[(usize, &str, Decl)],
    visit: &mut dyn FnMut(&Site<'_>, &tree::Decorator, &Decorator, bool),
) {
    let decorators = decorators(decls);
    let classified = classified(decls);
    let taking = taking(decls);
    for (order, (file, placed)) in names.trees().enumerate() {
        let params = taking.get(&order).copied().unwrap_or_default();
        let own: Vec<String> = params.iter().map(|param| param.name.clone()).collect();
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        let site = |kind| Site {
            names,
            file,
            namespace: placed.namespace.as_str(),
            kind,
            own: &own,
            of: of.filter(|_| kind == "case"),
        };
        for (kind, _, written) in sites(&placed.tree) {
            let site = site(kind);
            for applied in written {
                let hit = site.hit(&applied.name);
                let declared = hit.and_then(|(name, at)| decorators.get(name.as_str())?.get(at));
                if let Some(declared) = declared {
                    visit(&site, applied, declared, false);
                }
            }
        }
        if let Tree::Decorator(DecoratorDecl::Alias(alias)) = &placed.tree {
            let site = site("decorator");
            let origin = site.origin(&alias.target.name);
            let declared = origin.and_then(|name| decorators.get(name.as_str())?.first());
            if let Some(declared) = declared {
                visit(&site, &alias.target, declared, true);
            }
        }
    }
}

/// ANALYZER_REQ87
pub(crate) fn miscounted_applications(
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Vec<ParseError> {
    let mut mistakes = Vec::new();
    applications(names, decls, &mut |site, applied, declared, fixing| {
        let rule = if fixing {
            Rule::DecReq12
        } else {
            Rule::DecReq11
        };
        let name = &applied.name;
        let found = match (&declared.alias, fixing) {
            (None, _) => miscounted(applied, &declared.params),
            (Some(_), true) => {
                let message = format!("元の {} も、名前付きデコレータ", shown(name));
                vec![(name.clone(), message)]
            }
            (Some(_), false) => {
                let message = format!(
                    "名前付きデコレータ {} は、引数を固定しているので、引数を渡せない",
                    shown(name)
                );
                span(&applied.args)
                    .map(|at| (at, message))
                    .into_iter()
                    .collect()
            }
        };
        let found = found.into_iter();
        mistakes.extend(found.map(|(at, message)| error(rule, site.file, at, message)));
    });
    mistakes
}

/// 名前の指す宣言が、宣言の引数の型の受けるものかを、確かめるための表。
struct Pointed<'a> {
    /// 名前だけの union の `name` ごとの、メンバーの `target`。
    members: HashMap<String, Vec<String>>,
    /// 効果の `name` ごとの、宛先。
    effects: HashMap<&'a str, &'a Option<EffectTarget>>,
    /// ケースを持つ classify の `name` ごとの、classify。
    classifies: HashMap<&'a str, Classified<'a>>,
}

impl Pointed<'_> {
    /// 宣言の `target` の指す宣言: 名前だけの union は、そのメンバー。代わりを含むなら、なし。
    fn opened<'b>(&'b self, target: &'b str) -> Option<Vec<&'b str>> {
        let found = match self.members.get(target) {
            Some(members) => members.iter().map(String::as_str).collect(),
            None => vec![target],
        };
        let known = found.iter().all(|target| !target.starts_with('$'));
        known.then_some(found)
    }

    /// 宣言の引数 `param` が、値 `value` を受けないなら、その文。
    fn refused(&self, value: &ArgValue, param: &Param) -> Option<String> {
        match (&param.type_, value) {
            (ParamType::Any(any), ArgValue::Ref(pointed)) => {
                let on = any.on.as_ref().filter(|on| !on.state.starts_with('$'))?;
                let off = |target: &&str| match self.effects.get(target) {
                    Some(Some(EffectTarget::Builtin(to))) => {
                        to.state != on.state || to.operation != on.operation
                    }
                    Some(_) => true,
                    None => false,
                };
                let message = || "効果の宛先が、引数の `on` と違う".to_string();
                self.opened(&pointed.target)?.iter().any(off).then(message)
            }
            (ParamType::Any(any), ArgValue::Case(case)) => {
                let kind = any.case.as_ref()?;
                let subject = self.classifies.get(case.classify.as_str());
                let of = Classified {
                    name: &case.classify,
                    subject: subject.and_then(|classify| classify.subject),
                };
                (!of.taken_by(kind)).then(|| "ケースの絞りに、当たらない".to_string())
            }
            (ParamType::Type(taken), ArgValue::Ref(pointed)) => {
                let mut allowed: Vec<&str> = Vec::new();
                for type_ in &taken.types {
                    let Type::Ref(union) = type_ else { return None };
                    let members = self.members.get(&union.target)?;
                    allowed.extend(members.iter().map(String::as_str));
                }
                let given = self.opened(&pointed.target)?;
                if allowed.iter().any(|target| target.starts_with('$')) {
                    return None;
                }
                let outside = given.iter().any(|target| !allowed.contains(target));
                outside.then(|| "union のメンバーでない".to_string())
            }
            _ => None,
        }
    }
}

/// ANALYZER_REQ88
pub(crate) fn misdirected_applications(
    names: &Names,
    decls: &[(usize, &str, Decl)],
) -> Vec<ParseError> {
    let mut pointed = Pointed {
        members: HashMap::new(),
        effects: HashMap::new(),
        classifies: HashMap::new(),
    };
    for (name, members) in member_targets(names) {
        let targets = members.into_iter().map(|(target, _)| target).collect();
        pointed.members.insert(name, targets);
    }
    for (_, _, decl) in decls {
        match decl {
            Decl::Effect(effect) => {
                pointed
                    .effects
                    .entry(&effect.name)
                    .or_insert(&effect.target);
            }
            Decl::Classify(classify) => {
                let of = Classified::new(classify);
                pointed.classifies.entry(&classify.name).or_insert(of);
            }
            _ => {}
        }
    }
    let mut mistakes = Vec::new();
    applications(names, decls, &mut |site, applied, declared, _| {
        for (arg, param) in received(&applied.args, &declared.params) {
            let tree::ArgValue::Terms(terms) = &arg.value else {
                continue;
            };
            for term in terms {
                if let Some(reason) = pointed.refused(&site.reference(term), param) {
                    let message = format!(
                        "{} は、引数 `{}` に渡せない: {reason}",
                        shown(term),
                        param.name
                    );
                    mistakes.push(error(Rule::DecReq7, site.file, term.clone(), message));
                }
            }
        }
    });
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
    let taking = taking(decls);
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
