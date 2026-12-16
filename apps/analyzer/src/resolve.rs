//! 名前の解決（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ21`〜`Requirement.ANALYZER_REQ23`）: 宣言の木に書いた、宣言を
//! 指す名前（[`uses`]）と、その名前が指すもの（[`Index::lookup`]）。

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

/// 宣言の木 `tree` に書いた、宣言を指す名前。書いた順。配線の本体の中の名前は、入れない。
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
            // その宣言の引数の名前: 引数、残りの引数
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

/// 修飾に書いた名前: 説明のコメントの中の、文章のあるデコレータのタグの名前、デコレータの適用の名前。
fn modifiers(modifiers: &Modifiers, found: &mut Vec<Token>) {
    if let Some(doc) = &modifiers.doc {
        found.extend(tags::decorator_names(doc));
    }
    let applied = modifiers.decorators.iter();
    found.extend(applied.map(|decorator| decorator.name.clone()));
}

/// 節に書いた名前: 例外の名前、`halts` の後ろの名前、`reads` と `effects` の要素。先頭の要素が、`own`（その宣言の引数の名前）のどれかである名前は、足さない。
/// `calls` と `implicit calls` の要素は、`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ21` が、解決する名前に挙げていないので、足さない。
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

/// 名前の、先頭の要素。
fn first(name: &str) -> &str {
    name.split_once('.').map_or(name, |(head, _)| head)
}

/// 型の式一つに書いた名前。形の語と、リテラルと、核の型の名前は、足さない。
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

/// 種類（`KindRef`）に書いた名前: `case of` の後ろの型。
fn kind(kind: &KindRef, found: &mut Vec<Token>) {
    if let KindRef::Case(case) = kind {
        returned(case.subject.as_ref(), found);
    }
}

/// 名前一つを探した結果。
pub(crate) enum Lookup<'a> {
    /// 指す宣言が見つかった
    Found(&'a Entry),
    /// 指す宣言が見つからない
    Missing,
    /// 名前空間の名前でもあり、宣言の名前でもある所を通る
    Ambiguous,
    /// 名前空間を指す
    Namespace,
    /// 宣言の先を辿る（最後の要素の前までが、宣言を指す）
    Member,
}

/// 宣言の表と、名前空間の名前の索引。
pub(crate) struct Index<'a> {
    /// 名前空間と名前ごとの、いちばん前の宣言
    declarations: HashMap<(&'a str, &'a str), &'a Entry>,
    /// 名前空間のブロックの名前
    namespaces: HashSet<&'a str>,
}

impl<'a> Index<'a> {
    /// 宣言の表 `entries`（前にあるものが、先）と、名前空間の名前 `namespaces` の索引。
    pub(crate) fn new(
        entries: impl Iterator<Item = &'a Entry>,
        namespaces: impl Iterator<Item = &'a str>,
    ) -> Index<'a> {
        let mut declarations = HashMap::new();
        for entry in entries {
            declarations
                .entry((entry.namespace.as_str(), entry.name.text.as_str()))
                .or_insert(entry);
        }
        Index {
            declarations,
            namespaces: namespaces.collect(),
        }
    }

    fn declared(&self, namespace: &str, name: &str) -> Option<&'a Entry> {
        self.declarations.get(&(namespace, name)).copied()
    }

    fn is_namespace(&self, name: &str) -> bool {
        self.namespaces.contains(name)
    }

    /// 名前が指す宣言: 修飾しない名前は、書いた所の名前空間 `namespace`、なければ、ファイルの直下。修飾した名前は、いちばん
    /// 外側から。
    fn target(&self, text: &str, namespace: &str) -> Option<&'a Entry> {
        match text.rsplit_once('.') {
            None => self
                .declared(namespace, text)
                .or_else(|| self.declared("", text)),
            Some((space, last)) => self.declared(space, last),
        }
    }

    /// 名前空間 `namespace` の宣言の木に書いた名前 `name` を探す。
    pub(crate) fn lookup(&self, name: &Token, namespace: &str) -> Lookup<'a> {
        let text = name.text.as_str();
        let Some((outer, _)) = text.rsplit_once('.') else {
            return match self.target(text, namespace) {
                Some(entry) => Lookup::Found(entry),
                None if self.is_namespace(text) => Lookup::Namespace,
                None => Lookup::Missing,
            };
        };
        // 二つ目の要素から先の、途中までか、全体が、名前空間の名前でもあり、宣言でもある。先頭の要素一つは、名前空間として読む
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
