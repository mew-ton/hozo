//! 名前の解決（ANALYZER_REQ21〜ANALYZER_REQ23）。

use std::collections::{HashMap, HashSet};

use crate::ambient::hozo::analyzer::{
    AnyType, ArmType, CaseTyping, ClassifySubject, Clause, DecoratorDecl, DecoratorParam,
    EffectTarget, KindRef, Member, Modifiers, Param, ParamType, Tree, TypeExpr, TypeOrKeyword,
    TypePrefix,
};
use crate::generated::Token;
use crate::headed::Entry;
use crate::table::CORE_NAMES;
use crate::tags;

/// 宣言の木に現れる宣言参照名（書いた順。配線本体内は含まない）。
pub(crate) fn uses(tree: &Tree) -> Vec<Token> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(model) => {
            modifiers(&model.modifiers, &mut found);
            found.extend(model.base.clone());
            members(&model.members, &mut found);
        }
        Tree::Scalar(scalar) => {
            modifiers(&scalar.modifiers, &mut found);
            if let Some(base) = &scalar.base {
                typed(base, &mut found);
            }
        }
        Tree::Union(union) => {
            modifiers(&union.modifiers, &mut found);
            for member in &union.members {
                match &member.type_ {
                    None => found.push(member.name.clone()),
                    Some(ArmType::Typed(expr)) => typed(expr, &mut found),
                    Some(ArmType::Inline(inner)) => members(inner, &mut found),
                }
            }
        }
        Tree::State(state) => {
            modifiers(&state.modifiers, &mut found);
            typed(&state.type_, &mut found);
        }
        Tree::Ambient(ambient) => {
            modifiers(&ambient.modifiers, &mut found);
            typed(&ambient.type_, &mut found);
        }
        Tree::Op(op) => {
            modifiers(&op.modifiers, &mut found);
            params(&op.params, &mut found);
            if let Some(type_) = &op.type_ {
                returned(type_.returns.as_ref(), &mut found);
                clauses(&type_.clauses, &[], &mut found);
            }
        }
        Tree::Read(read) => {
            modifiers(&read.modifiers, &mut found);
            params(&read.params, &mut found);
            returned(read.type_.returns.as_ref(), &mut found);
            found.extend(read.type_.target.clone());
        }
        Tree::Effect(effect) => {
            modifiers(&effect.modifiers, &mut found);
            params(&effect.params, &mut found);
            returned(effect.type_.returns.as_ref(), &mut found);
            found.extend(effect.type_.throws.iter().cloned());
            found.extend(effect.type_.target.as_ref().map(|target| match target {
                EffectTarget::Builtin(builtin) => builtin.target.clone(),
                EffectTarget::Transition(transition) => transition.subject.clone(),
            }));
        }
        Tree::Exception(exception) => {
            modifiers(&exception.modifiers, &mut found);
            params(&exception.params, &mut found);
            if let Some(shape) = &exception.shape {
                typed(shape, &mut found);
            }
        }
        Tree::Classify(classify) => {
            modifiers(&classify.modifiers, &mut found);
            if let ClassifySubject::Types(types) = &classify.subject {
                for expr in types {
                    typed(expr, &mut found);
                }
            }
            for case in &classify.cases {
                modifiers(&case.modifiers, &mut found);
                for typing in &case.typings {
                    match typing {
                        CaseTyping::Value(value) => {
                            typed(&value.subject, &mut found);
                            returned(Some(&value.type_), &mut found);
                        }
                        CaseTyping::Exception(exception) => {
                            found.extend(exception.exceptions.iter().cloned());
                        }
                    }
                }
            }
        }
        Tree::Decorator(DecoratorDecl::Fn(decorator)) => {
            modifiers(&decorator.modifiers, &mut found);
            let all = || decorator.params.iter().chain(&decorator.rest);
            decorator_params(all(), &mut found);
            let own: Vec<&str> = all().map(|param| param.name.text.as_str()).collect();
            clauses(&decorator.clauses, &own, &mut found);
        }
        Tree::Decorator(DecoratorDecl::For(decorator)) => {
            modifiers(&decorator.modifiers, &mut found);
            decorator_params(decorator.params.iter().chain(&decorator.rest), &mut found);
            for target in &decorator.targets {
                kind(target, &mut found);
            }
        }
        Tree::Decorator(DecoratorDecl::Alias(alias)) => {
            modifiers(&alias.modifiers, &mut found);
            found.push(alias.target.name.clone());
        }
        Tree::Bind(bind) => found.push(bind.name.clone()),
    }
    found
}

/// 修飾内の名前（説明コメント内のデコレータタグ名とデコレータ適用名）。
fn modifiers(modifiers: &Modifiers, found: &mut Vec<Token>) {
    if let Some(doc) = &modifiers.doc {
        found.extend(tags::decorator_names(doc));
    }
    let applied = modifiers.decorators.iter();
    found.extend(applied.map(|decorator| decorator.name.clone()));
}

/// 節内の名前（宣言自身の引数名で始まるものと、`ANALYZER_REQ21` 対象外の `calls`・`implicit calls` は除く）。
fn clauses(clauses: &[Clause], own: &[&str], found: &mut Vec<Token>) {
    let mut names: Vec<&Token> = Vec::new();
    for clause in clauses {
        match clause {
            Clause::Throws(throws) => names.extend(&throws.exceptions),
            Clause::Catches(catches) => {
                names.extend(&catches.exceptions);
                names.extend(&catches.target);
            }
            Clause::Reads(elements) | Clause::Effects(elements) => names.extend(elements),
            Clause::Calls(_) | Clause::ImplicitCalls(_) => {}
        }
    }
    found.extend(
        names
            .into_iter()
            .filter(|name| !own.contains(&first(&name.text)))
            .cloned(),
    );
}

fn first(name: &str) -> &str {
    name.split_once('.').map_or(name, |(head, _)| head)
}

/// 型の式内の宣言参照名（形の語・リテラル・核の型は除く）。
fn typed(expr: &TypeExpr, found: &mut Vec<Token>) {
    match &expr.prefix {
        TypePrefix::Named(name) => {
            if !CORE_NAMES.contains(&name.text.as_str()) {
                found.push(name.clone());
            }
        }
        TypePrefix::Literal(_) => {}
        TypePrefix::Shaped(shaped) => typed(&shaped.inner, found),
    }
}

fn returned(returns: Option<&TypeOrKeyword>, found: &mut Vec<Token>) {
    if let Some(TypeOrKeyword::Typed(expr)) = returns {
        typed(expr, found);
    }
}

fn members(members: &[Member], found: &mut Vec<Token>) {
    for member in members {
        match member {
            Member::Field(field) => {
                modifiers(&field.modifiers, found);
                typed(&field.type_, found);
            }
            Member::Override(overridden) => {
                modifiers(&overridden.modifiers, found);
                returned(overridden.type_.as_ref(), found);
            }
            Member::Index(index) => {
                typed(&index.key, found);
                typed(&index.value, found);
            }
        }
    }
}

fn params(params: &[Param], found: &mut Vec<Token>) {
    for param in params {
        found.extend(
            param
                .decorators
                .iter()
                .map(|decorator| decorator.name.clone()),
        );
        typed(&param.type_, found);
    }
}

fn decorator_params<'a>(params: impl Iterator<Item = &'a DecoratorParam>, found: &mut Vec<Token>) {
    for param in params {
        match &param.type_ {
            ParamType::Types(types) => {
                for expr in types {
                    typed(expr, found);
                }
            }
            ParamType::Any(AnyType { kind: of, on, .. }) => {
                kind(of, found);
                found.extend(on.clone());
            }
        }
    }
}

fn kind(kind: &KindRef, found: &mut Vec<Token>) {
    if let KindRef::Case(case) = kind {
        returned(case.subject.as_ref(), found);
    }
}

pub(crate) enum Lookup<'a> {
    Found(&'a Entry),
    Missing,
    /// 名前空間名かつ宣言名の箇所を通る。
    Ambiguous,
    Namespace,
    /// 宣言の先を辿っている。
    Member,
}

pub(crate) struct Index {
    /// 名前空間と名前ごとの先頭の宣言。
    declarations: HashMap<(String, String), Entry>,
    namespaces: HashSet<String>,
}

impl Index {
    pub(crate) fn new<'a>(
        entries: impl Iterator<Item = &'a Entry>,
        namespaces: impl Iterator<Item = &'a str>,
    ) -> Index {
        let mut declarations = HashMap::new();
        for entry in entries {
            declarations
                .entry((entry.namespace.clone(), entry.name.text.clone()))
                .or_insert_with(|| entry.clone());
        }
        Index {
            declarations,
            namespaces: namespaces.map(str::to_string).collect(),
        }
    }

    fn declared(&self, namespace: &str, name: &str) -> Option<&Entry> {
        self.declarations
            .get(&(namespace.to_string(), name.to_string()))
    }

    fn is_namespace(&self, name: &str) -> bool {
        self.namespaces.contains(name)
    }

    /// 非修飾名は現名前空間→ファイル直下の順、修飾名は最外側から解決する。
    fn target(&self, text: &str, namespace: &str) -> Option<&Entry> {
        match text.rsplit_once('.') {
            None => self
                .declared(namespace, text)
                .or_else(|| self.declared("", text)),
            Some((space, last)) => self.declared(space, last),
        }
    }

    pub(crate) fn lookup(&self, name: &Token, namespace: &str) -> Lookup<'_> {
        let text = name.text.as_str();
        let Some((outer, _)) = text.rsplit_once('.') else {
            return match self.target(text, namespace) {
                Some(entry) => Lookup::Found(entry),
                None if self.is_namespace(text) => Lookup::Namespace,
                None => Lookup::Missing,
            };
        };
        // 先頭要素は名前空間として読み、2 要素目以降で名前空間かつ宣言となる箇所を曖昧とする。
        let ends = text
            .match_indices('.')
            .map(|(at, _)| at)
            .skip(1)
            .chain([text.len()]);
        for end in ends {
            let path = &text[..end];
            if self.is_namespace(path) && self.target(path, namespace).is_some() {
                return Lookup::Ambiguous;
            }
        }
        match self.target(text, namespace) {
            Some(entry) => Lookup::Found(entry),
            None if self.is_namespace(text) => Lookup::Namespace,
            None if !self.is_namespace(outer) && self.target(outer, namespace).is_some() => {
                Lookup::Member
            }
            None => Lookup::Missing,
        }
    }
}
