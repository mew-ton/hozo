//! union の宣言の IR（ANALYZER_REQ34・ANALYZER_REQ55）と、メンバー・リテラルの型のアームの判定（ANALYZER_REQ35・ANALYZER_REQ36）。

use std::collections::HashMap;

use hozo_ir::generated::{Decl, Model, RefType, Type, Union, UnionArm, UnionMember, UnionVariant};

use crate::ambient::hozo::analyzer::{ArmType, Tree, TypePrefix, UnionDecl};
use crate::applied::applied;
use crate::built::{
    firsts, fqn, literal, lowered, ordered, span, target, written, Written, MISSING_TYPE,
};
use crate::docs::described;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::Sort;
use crate::message::error;
use crate::models::Body;
use crate::names::Names;
use crate::resolve::Place;

pub(crate) fn union_of(tree: &Tree) -> Option<&UnionDecl> {
    match tree {
        Tree::Union(decl) => Some(decl),
        _ => None,
    }
}

/// アームを持つ union か。
fn armed(decl: &UnionDecl) -> bool {
    decl.members.iter().any(|member| member.type_.is_some())
}

/// アームを持つ union の宣言の、並びの番号、ファイル、名前。
pub(crate) fn heads(names: &Names) -> Vec<(usize, &str, &Token)> {
    written(names, union_of)
        .into_iter()
        .filter(|written| armed(written.decl))
        .map(|written| (written.order, written.file, &written.decl.name))
        .collect()
}

pub(crate) const MISSING_MEMBER: &str = "$missing:member";
pub(crate) const MISSING_EXCEPTION: &str = "$missing:exception";

pub(crate) const MISSING_EFFECT: &str = "$missing:effect";

/// 名前を、例外の並び（ANALYZER_REQ43）か、効果の並び（ANALYZER_REQ58）に開く。
pub(crate) struct Opened<'a> {
    names: &'a Names,
    /// 名前だけの union の `name` から、メンバーの `target` と、例外を指すか。
    members: HashMap<String, Vec<(String, bool)>>,
}

impl<'a> Opened<'a> {
    pub(crate) fn new(names: &'a Names) -> Opened<'a> {
        Opened {
            names,
            members: member_targets(names),
        }
    }

    /// 名前だけの union `union` の、メンバーの効果。効果でないメンバーは、代わり。
    pub(crate) fn effects(&self, union: &str) -> Vec<String> {
        let members = self.members.get(union).into_iter().flatten();
        let opened = members.map(|(target, exception)| {
            if *exception || target == MISSING_MEMBER {
                MISSING_EFFECT.to_string()
            } else {
                target.clone()
            }
        });
        opened.collect()
    }

    pub(crate) fn exceptions(&self, name: &Token, namespace: &str) -> Vec<String> {
        let stand_in = || vec![MISSING_EXCEPTION.to_string()];
        let Some(entry) = target(self.names, name, namespace, Place::Unjudged) else {
            return stand_in();
        };
        let pointed = fqn(&entry.namespace, &entry.name.text);
        match entry.sort {
            Some(Sort::Exception) => vec![pointed],
            Some(Sort::Names) => {
                let Some(members) = self.members.get(&pointed) else {
                    return stand_in();
                };
                let opened = members.iter().map(|(target, exception)| {
                    if *exception {
                        target.clone()
                    } else {
                        MISSING_EXCEPTION.to_string()
                    }
                });
                opened.collect()
            }
            _ => stand_in(),
        }
    }
}

/// 名前だけの union の、メンバーの並び（ANALYZER_REQ55）。
struct Sets<'a> {
    names: &'a Names,
    decls: Vec<Written<'a, UnionDecl>>,
    /// 同じ名前の宣言は、先頭だけが、名前の指す先。
    first: HashMap<String, usize>,
}

impl<'a> Sets<'a> {
    fn new(names: &'a Names) -> Sets<'a> {
        let decls = written(names, union_of);
        let first = firsts(&decls, |decl| &decl.name);
        Sets {
            names,
            decls,
            first,
        }
    }

    /// union `at` のメンバーが並べる `target` と、例外を指すか。辿った union は、`seen` に入る。
    fn targets(&self, at: usize, seen: &mut Vec<usize>) -> Vec<Vec<(String, bool)>> {
        seen.push(at);
        let union = &self.decls[at];
        let mut found = Vec::new();
        for member in &union.decl.members {
            let stand_in = vec![(MISSING_MEMBER.to_string(), false)];
            let entry = target(self.names, &member.name, union.namespace, Place::Member);
            let Some((entry, sort)) = entry.and_then(|entry| Some((entry, entry.sort?))) else {
                found.push(stand_in);
                continue;
            };
            let pointed = fqn(&entry.namespace, &entry.name.text);
            found.push(match sort {
                Sort::Exception => vec![(pointed, true)],
                Sort::Effect => vec![(pointed, false)],
                _ => match self.first.get(&pointed) {
                    Some(to) if !seen.contains(to) => {
                        self.targets(*to, seen).into_iter().flatten().collect()
                    }
                    _ => Vec::new(),
                },
            });
        }
        found
    }

    fn members(&self, at: usize) -> Vec<UnionMember> {
        let union = &self.decls[at];
        let targets = self.targets(at, &mut Vec::new());
        let mut found = Vec::new();
        for (member, targets) in union.decl.members.iter().zip(targets) {
            for (target, _) in targets {
                found.push(UnionMember {
                    target,
                    description: described(self.names, union.namespace, &member.modifiers),
                    span: span(union.file, &member.name.range.start, &member.range.end),
                });
            }
        }
        found
    }
}

/// 名前だけの union の `name` から、メンバーの `target` と、例外を指すか。同じ名前の union は、先頭だけ。
pub(crate) fn member_targets(names: &Names) -> HashMap<String, Vec<(String, bool)>> {
    let sets = Sets::new(names);
    let mut found = HashMap::new();
    for (at, written) in sets.decls.iter().enumerate() {
        if armed(written.decl) {
            continue;
        }
        let name = fqn(written.namespace, &written.decl.name.text);
        if sets.first.get(&name) == Some(&at) {
            let targets = sets.targets(at, &mut Vec::new());
            found.insert(name, targets.into_iter().flatten().collect());
        }
    }
    found
}

/// union の宣言と、アームにその場で書いた model の IR、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let mut found = Vec::new();
    let sets = Sets::new(names);
    for (at, written) in sets.decls.iter().enumerate() {
        let decl = written.decl;
        let place = (written.file, written.namespace);
        let name = fqn(written.namespace, &decl.name.text);
        if !armed(decl) {
            let union = Union {
                uses: Vec::new(),
                name,
                description: described(names, written.namespace, &decl.modifiers),
                decorators: applied(names, place, "union", &[], &decl.modifiers),
                span: span(written.file, written.start, &decl.range.end),
                project: None,
                exported: decl.modifiers.exported.is_some(),
                variant: UnionVariant::Set,
                arms: Vec::new(),
                members: sets.members(at),
            };
            found.push((written.order, written.namespace, Decl::Union(union)));
            continue;
        }
        let mut arms = Vec::new();
        let mut inline = Vec::new();
        for member in &decl.members {
            let type_ = match &member.type_ {
                None => continue,
                Some(ArmType::Typed(expr)) => {
                    lowered(names, expr, written.namespace, Place::Type, MISSING_TYPE)
                }
                Some(ArmType::Inline(model)) => {
                    let body = Body {
                        names,
                        file: written.file,
                        namespace: written.namespace,
                        members: &model.members,
                    };
                    let target = format!("{name}.{}", member.name.text);
                    inline.push(Model {
                        uses: Vec::new(),
                        name: target.clone(),
                        description: None,
                        decorators: Vec::new(),
                        span: span(written.file, &model.range.start, &model.range.end),
                        project: None,
                        exported: false,
                        fields: body.fields(),
                        index: None,
                        extends: None,
                        synthesized_from: Some(name.clone()),
                    });
                    Type::Ref(RefType { target })
                }
            };
            arms.push(UnionArm {
                name: member.name.text.clone(),
                type_,
                description: described(names, written.namespace, &member.modifiers),
                span: span(written.file, &member.name.range.start, &member.range.end),
            });
        }
        let union = Union {
            uses: Vec::new(),
            name,
            description: described(names, written.namespace, &decl.modifiers),
            decorators: applied(names, place, "union", &[], &decl.modifiers),
            span: span(written.file, written.start, &decl.range.end),
            project: None,
            exported: decl.modifiers.exported.is_some(),
            variant: UnionVariant::Arms,
            arms,
            members: Vec::new(),
        };
        found.push((written.order, written.namespace, Decl::Union(union)));
        let models = inline.into_iter().map(Decl::Model);
        found.extend(models.map(|model| (written.order, written.namespace, model)));
    }
    found
}

/// union の `name` から、アームの型へ。名前だけの union は、空。同じ名前の union は、先頭だけ。
pub(crate) fn arm_types(names: &Names) -> HashMap<String, Vec<Type>> {
    let mut found = HashMap::new();
    for (_, _, decl) in built(names) {
        if let Decl::Union(union) = decl {
            let arms = union.arms.into_iter().map(|arm| arm.type_).collect();
            found.entry(union.name).or_insert(arms);
        }
    }
    found
}

/// 名前だけの union のメンバーが指すもの。
#[derive(Clone, Copy, PartialEq)]
enum Pointed {
    Exception,
    Effect,
    /// 名前だけの union の、宣言の番号。
    Union(usize),
}

/// `start` から辿れる、名前だけの union（`start` を含む）。
fn reached(members: &[Vec<Option<Pointed>>], start: usize) -> Vec<usize> {
    let mut seen = vec![start];
    let mut next = 0;
    while let Some(&at) = seen.get(next) {
        next += 1;
        for pointed in members[at].iter().flatten() {
            if let Pointed::Union(to) = pointed {
                if !seen.contains(to) {
                    seen.push(*to);
                }
            }
        }
    }
    seen
}

fn union_req1(file: &str, at: &Token, message: String) -> ParseError {
    error(Rule::UnionReq1, file, at.clone(), message)
}

/// ANALYZER_REQ35
pub(crate) fn valid_union_members(names: &Names) -> Vec<ParseError> {
    let decls = written(names, union_of);
    let first = firsts(&decls, |decl| &decl.name);
    let members: Vec<Vec<Option<Pointed>>> = decls
        .iter()
        .map(|written| {
            let pointed = written.decl.members.iter().map(|member| {
                // アームの名前は、宣言を指さない
                if member.type_.is_some() {
                    return None;
                }
                let entry = target(names, &member.name, written.namespace, Place::Member)?;
                match entry.sort? {
                    Sort::Exception => Some(Pointed::Exception),
                    Sort::Effect => Some(Pointed::Effect),
                    _ => first
                        .get(&fqn(&entry.namespace, &entry.name.text))
                        .map(|to| Pointed::Union(*to)),
                }
            });
            pointed.collect()
        })
        .collect();

    let mut found = Vec::new();
    for (at, written) in decls.iter().enumerate() {
        let decl = written.decl;
        let name = &decl.name.text;
        let mut push = |token: &Token, message: String| {
            found.push((written.order, union_req1(written.file, token, message)));
        };
        let mut seen: Vec<&str> = Vec::new();
        for member in decl.members.iter().filter(|member| member.type_.is_some()) {
            if seen.contains(&member.name.text.as_str()) {
                let message = format!("union {name} に、アーム {} が、二度ある", member.name.text);
                push(&member.name, message);
            }
            seen.push(&member.name.text);
        }
        if armed(decl) {
            if decl.members.iter().any(|member| member.type_.is_none()) {
                let message = format!(
                    "union {name} に、アーム（A: T）と、名前だけのメンバー（X;）が、混ざっている"
                );
                push(&decl.name, message);
            }
            continue;
        }
        let kinds: Vec<Pointed> = reached(&members, at)
            .into_iter()
            .flat_map(|union| members[union].iter().flatten().copied())
            .collect();
        if kinds.contains(&Pointed::Exception) && kinds.contains(&Pointed::Effect) {
            push(
                &decl.name,
                format!("union {name} に、例外と効果が、混ざっている"),
            );
        }
        for (member, pointed) in decl.members.iter().zip(&members[at]) {
            if let Some(Pointed::Union(to)) = pointed {
                if reached(&members, *to).contains(&at) {
                    let message = format!(
                        "union {name} のメンバー {} を辿ると、union {name} に戻る",
                        member.name.text
                    );
                    push(&member.name, message);
                }
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ36
pub(crate) fn distinct_literal_arms(names: &Names) -> Vec<ParseError> {
    let mut found = Vec::new();
    for written in written(names, union_of) {
        let mut seen = Vec::new();
        for member in &written.decl.members {
            let Some(ArmType::Typed(expr)) = &member.type_ else {
                continue;
            };
            let TypePrefix::Literal(token) = &expr.prefix else {
                continue;
            };
            if !expr.suffixes.is_empty() || !expr.cases.is_empty() {
                continue;
            }
            let value = literal(token);
            let earlier = seen.iter().find(|(_, known)| known == &value);
            if let Some((earlier, _)) = earlier {
                let message = format!(
                    "union {} のアーム {earlier} と {} が、等しいリテラルの型 {} を持つ",
                    written.decl.name.text, member.name.text, token.text
                );
                let error = error(Rule::UnionReq2, written.file, token.clone(), message);
                found.push((written.order, error));
            }
            seen.push((member.name.text.as_str(), value));
        }
    }
    ordered(found)
}
