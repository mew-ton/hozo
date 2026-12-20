//! model の宣言の IR（ANALYZER_REQ30）と、継承・インデックスのキー・足したフィールド・`override` の判定（ANALYZER_REQ31〜ANALYZER_REQ33、ANALYZER_REQ37、ANALYZER_REQ38）。

use std::collections::HashMap;

use hozo_ir::generated::{Decl, Field, Model, ModelExtends, ModelIndex, Type};

use crate::ambient::hozo::analyzer::{
    ArmType, Field as FieldTree, Index, Member, ModelDecl, Override, Tree, TypeExpr, TypeOrKeyword,
    TypePrefix,
};
use crate::applied::applied;
use crate::built::{
    core, first_token, firsts, fqn, lowered, missing, ordered, scalar_bases, span, target, written,
    Scalars, Written, MISSING_MODEL, MISSING_TYPE,
};
use crate::docs::described;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::Sort;
use crate::message::error;
use crate::names::Names;
use crate::resolve::{bare, Place};
use crate::unions::arm_types;

fn model_of(tree: &Tree) -> Option<&ModelDecl> {
    match tree {
        Tree::Model(decl) => Some(decl),
        _ => None,
    }
}

/// `extends` の先。
#[derive(Clone, Copy, PartialEq)]
enum Base {
    /// `extends` を書いていない。
    Unwritten,
    /// 代わりに写る。
    Missing,
    Model(usize),
}

fn fields(members: &[Member]) -> impl Iterator<Item = &FieldTree> {
    members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    })
}

fn overrides(members: &[Member]) -> impl Iterator<Item = &Override> {
    members.iter().filter_map(|member| match member {
        Member::Override(overridden) => Some(overridden),
        _ => None,
    })
}

fn index(members: &[Member]) -> Option<&Index> {
    members.iter().find_map(|member| match member {
        Member::Index(index) => Some(index),
        _ => None,
    })
}

/// model の本体一つ（宣言の本体か、union のアームに、その場で書いた本体）。
pub(crate) struct Body<'a> {
    pub(crate) names: &'a Names,
    pub(crate) file: &'a str,
    pub(crate) namespace: &'a str,
    pub(crate) members: &'a [Member],
}

impl Body<'_> {
    fn typed(&self, expr: &TypeExpr) -> Type {
        lowered(self.names, expr, self.namespace, Place::Type, MISSING_TYPE)
    }

    /// 本体に書いたフィールド（書いた順）。
    pub(crate) fn fields(&self) -> Vec<Field> {
        fields(self.members)
            .map(|field| {
                let start = match field.modifiers.decorators.first() {
                    Some(decorator) => &decorator.range.start,
                    None => &field.name.range.start,
                };
                Field {
                    name: field.name.text.clone(),
                    description: described(self.names, self.namespace, &field.modifiers),
                    type_: self.typed(&field.type_),
                    decorators: applied(
                        self.names,
                        (self.file, self.namespace),
                        "field",
                        &[],
                        &field.modifiers,
                    ),
                    span: span(self.file, start, &field.range.end),
                }
            })
            .collect()
    }

    fn index(&self) -> Option<ModelIndex> {
        index(self.members).map(|index| ModelIndex {
            name: index.name.text.clone(),
            key: self.typed(&index.key),
            value: self.typed(&index.value),
            span: span(self.file, &index.range.start, &index.range.end),
        })
    }
}

/// 元の model の `fields` にある名前への `override` 一つ。
struct Touched<'a> {
    tree: &'a Override,
    /// 元の model のフィールド。
    base: &'a Field,
    /// 元の model のフィールドの型を書いた型の式に、`on` が付くか。
    narrowed: bool,
    /// 同じ名前への、最初の `override` か。
    first: bool,
}

/// `on` の付いた型の式か。
fn narrowed(expr: &TypeExpr) -> bool {
    !expr.cases.is_empty()
        || match &expr.prefix {
            TypePrefix::Shaped(shaped) => narrowed(&shaped.inner),
            _ => false,
        }
}

/// 展開したフィールドの並びと、当てた `override` の名前。
#[derive(Clone, Default)]
struct Expanded {
    fields: Vec<Field>,
    /// `on` の付いた型の式で、型を書いたフィールドの名前。
    narrowed: Vec<String>,
    removed: Vec<String>,
    overridden: Vec<String>,
}

struct Models<'a> {
    names: &'a Names,
    decls: Vec<Written<'a, ModelDecl>>,
    /// model の `name` から、宣言の番号へ。
    first: HashMap<String, usize>,
    bases: Vec<Base>,
    /// 継承が循環する model か。
    cyclic: Vec<bool>,
    expanded: Vec<Expanded>,
}

impl<'a> Models<'a> {
    fn new(names: &'a Names) -> Models<'a> {
        let decls = written(names, model_of);
        let first = firsts(&decls, |decl| &decl.name);
        let bases: Vec<Base> = decls
            .iter()
            .map(|written| {
                let Some(name) = &written.decl.base else {
                    return Base::Unwritten;
                };
                target(names, name, written.namespace, Place::ModelBase)
                    .and_then(|entry| first.get(&fqn(&entry.namespace, &entry.name.text)))
                    .map_or(Base::Missing, |at| Base::Model(*at))
            })
            .collect();
        let cyclic = (0..decls.len())
            .map(|start| {
                let mut at = start;
                // 輪の長さは宣言の数を超えない
                for _ in 0..decls.len() {
                    match bases[at] {
                        Base::Model(next) if next == start => return true,
                        Base::Model(next) => at = next,
                        _ => return false,
                    }
                }
                false
            })
            .collect();
        let mut models = Models {
            names,
            decls,
            first,
            bases,
            cyclic,
            expanded: Vec::new(),
        };
        let mut done: Vec<Option<Expanded>> = vec![None; models.decls.len()];
        for at in 0..models.decls.len() {
            models.expand(at, &mut done);
        }
        models.expanded = done.into_iter().map(Option::unwrap_or_default).collect();
        models
    }

    /// フィールドを受け継ぐ元の model。
    fn inherited(&self, at: usize) -> Option<usize> {
        match self.bases[at] {
            Base::Model(base)
                if !self.cyclic[at] && index(&self.decls[base].decl.members).is_none() =>
            {
                Some(base)
            }
            _ => None,
        }
    }

    /// 元の model の `fields` にある名前への `override`（書いた順）。
    fn touched(&self, at: usize) -> Vec<Touched<'_>> {
        let Some(at_base) = self.inherited(at) else {
            return Vec::new();
        };
        let mut seen: Vec<&str> = Vec::new();
        let mut found = Vec::new();
        for tree in overrides(&self.decls[at].decl.members) {
            let name = tree.name.text.as_str();
            let known = self.expanded[at_base]
                .fields
                .iter()
                .find(|field| field.name == name);
            if let Some(base) = known {
                found.push(Touched {
                    tree,
                    base,
                    narrowed: self.expanded[at_base].narrowed.contains(&base.name),
                    first: !seen.contains(&name),
                });
                seen.push(name);
            }
        }
        found
    }

    /// model `new` から、フィールドを受け継ぐ元を、一つ以上辿ると、model `old` に着くか。
    fn descends(&self, new: &str, old: &str) -> Change {
        let (Some(&start), Some(&goal)) = (self.first.get(new), self.first.get(old)) else {
            return Change::Refused;
        };
        let mut at = start;
        while let Some(base) = self.inherited(at) {
            if base == goal {
                return Change::Allowed;
            }
            at = base;
        }
        match self.bases[at] {
            Base::Missing => Change::Undecided,
            _ => Change::Refused,
        }
    }

    fn body(&self, at: usize) -> Body<'a> {
        Body {
            names: self.names,
            file: self.decls[at].file,
            namespace: self.decls[at].namespace,
            members: &self.decls[at].decl.members,
        }
    }

    fn expand(&self, at: usize, done: &mut Vec<Option<Expanded>>) {
        if done[at].is_some() {
            return;
        }
        let decl = self.decls[at].decl;
        let body = self.body(at);
        let own = body.fields().into_iter();
        let own_narrowed = fields(&decl.members)
            .filter(|field| narrowed(&field.type_))
            .map(|field| field.name.text.clone());
        let Some(base) = self.inherited(at) else {
            done[at] = Some(Expanded {
                fields: own.collect(),
                narrowed: own_narrowed.collect(),
                ..Expanded::default()
            });
            return;
        };
        self.expand(base, done);
        let Expanded {
            fields: inherited,
            narrowed: inherited_narrowed,
            ..
        } = done[base].clone().unwrap_or_default();
        let mut found = Expanded {
            fields: inherited.clone(),
            narrowed: inherited_narrowed,
            ..Expanded::default()
        };
        for overridden in overrides(&decl.members) {
            let name = &overridden.name.text;
            // なくした名前は、並びにないので、下で飛ばす
            if found.overridden.contains(name) {
                continue;
            }
            let Some(target) = found.fields.iter().position(|field| &field.name == name) else {
                continue;
            };
            let start = match overridden.modifiers.decorators.first() {
                Some(decorator) => &decorator.range.start,
                None => &overridden.keyword.range.start,
            };
            match &overridden.type_ {
                Some(TypeOrKeyword::Keyword(_)) => {
                    found.fields.remove(target);
                    found.removed.push(name.clone());
                }
                written => {
                    let field = &mut found.fields[target];
                    field.span = span(self.decls[at].file, start, &overridden.range.end);
                    field.decorators.extend(applied(
                        self.names,
                        (body.file, body.namespace),
                        "field",
                        &[],
                        &overridden.modifiers,
                    ));
                    if let Some(doc) = described(self.names, body.namespace, &overridden.modifiers)
                    {
                        field.description = Some(doc);
                    }
                    if let Some(TypeOrKeyword::Typed(expr)) = written {
                        field.type_ = body.typed(expr);
                        found.narrowed.retain(|narrowed| narrowed != name);
                        if narrowed(expr) {
                            found.narrowed.push(name.clone());
                        }
                    }
                    found.overridden.push(name.clone());
                }
            }
        }
        let added = own.filter(|field| !inherited.iter().any(|base| base.name == field.name));
        found.fields.extend(added);
        let fresh = own_narrowed.filter(|name| !inherited.iter().any(|base| &base.name == name));
        found.narrowed.extend(fresh);
        done[at] = Some(found);
    }

    fn model(&self, at: usize) -> Model {
        let Written {
            file,
            namespace,
            start,
            decl,
            ..
        } = &self.decls[at];
        let expanded = &self.expanded[at];
        let index = self.body(at).index();
        let extends = decl.base.as_ref().map(|_| ModelExtends {
            base: match self.bases[at] {
                Base::Model(base) => {
                    let base = &self.decls[base];
                    fqn(base.namespace, &base.decl.name.text)
                }
                _ => MISSING_MODEL.to_string(),
            },
            removed: expanded.removed.clone(),
            overridden: expanded.overridden.clone(),
        });
        Model {
            name: fqn(namespace, &decl.name.text),
            description: described(self.names, namespace, &decl.modifiers),
            decorators: applied(self.names, (file, namespace), "model", &[], &decl.modifiers),
            span: span(file, start, &decl.range.end),
            project: None,
            exported: decl.modifiers.exported.is_some(),
            fields: expanded.fields.clone(),
            index,
            extends,
            synthesized_from: None,
        }
    }
}

/// model の宣言の、並びの番号、ファイル、名前。
pub(crate) fn heads(names: &Names) -> Vec<(usize, &str, &Token)> {
    written(names, model_of)
        .into_iter()
        .map(|written| (written.order, written.file, &written.decl.name))
        .collect()
}

/// model の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let models = Models::new(names);
    (0..models.decls.len())
        .map(|at| {
            let written = &models.decls[at];
            (
                written.order,
                written.namespace,
                Decl::Model(models.model(at)),
            )
        })
        .collect()
}

fn type_req10(file: &str, at: &Token, message: String) -> ParseError {
    error(Rule::TypeReq10, file, at.clone(), message)
}

/// ANALYZER_REQ31
pub(crate) fn valid_model_bases(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let mut found: Vec<(usize, ParseError)> = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        let decl = written.decl;
        let name = &decl.name.text;
        let broken = match (&decl.base, models.bases[at]) {
            (Some(base), Base::Model(_)) if models.cyclic[at] => {
                Some((base, format!("model {name} の extends が、循環している")))
            }
            (Some(base), Base::Model(target))
                if index(&models.decls[target].decl.members).is_some() =>
            {
                Some((
                    base,
                    format!(
                        "model {name} の extends の先は、インデックスの model で、継承できない"
                    ),
                ))
            }
            _ => None,
        };
        if let Some((base, message)) = broken {
            found.push((written.order, type_req10(written.file, base, message)));
            continue;
        }
        let known: Option<Vec<&str>> = match models.bases[at] {
            Base::Unwritten => Some(Vec::new()),
            Base::Missing => None,
            Base::Model(base) => Some(
                models.expanded[base]
                    .fields
                    .iter()
                    .map(|field| field.name.as_str())
                    .collect(),
            ),
        };
        let Some(known) = known else {
            continue;
        };
        for overridden in overrides(&decl.members) {
            let field = &overridden.name;
            if !known.contains(&field.text.as_str()) {
                let message = if decl.base.is_some() {
                    format!(
                        "model {name} の元の model に、フィールド {} がないので、override できない",
                        field.text
                    )
                } else {
                    format!("model {name} には、元の model がないので、override できない")
                };
                found.push((written.order, type_req10(written.file, field, message)));
            }
        }
    }
    // union のアームに、その場で書いた model は、元を持たない
    for (order, (file, placed)) in names.trees().enumerate() {
        let Tree::Union(union) = &placed.tree else {
            continue;
        };
        for member in &union.members {
            let Some(ArmType::Inline(inline)) = &member.type_ else {
                continue;
            };
            for overridden in overrides(&inline.members) {
                let message = format!(
                    "その場で書いた model {}.{} には、元の model がないので、override できない",
                    union.name.text, member.name.text
                );
                found.push((order, type_req10(file, &overridden.name, message)));
            }
        }
    }
    ordered(found)
}

/// `override` で、元の型から変えられるか。
#[derive(Clone, Copy, PartialEq)]
enum Change {
    Allowed,
    Refused,
    /// 代わりに触れたので、決めない。
    Undecided,
}

/// 型どうしの関係を引く表。
struct Kinship<'a> {
    models: &'a Models<'a>,
    scalars: HashMap<String, Option<Type>>,
    unions: HashMap<String, Vec<Type>>,
}

impl<'a> Kinship<'a> {
    fn new(models: &'a Models<'a>) -> Kinship<'a> {
        Kinship {
            models,
            scalars: scalar_bases(models.names),
            unions: arm_types(models.names),
        }
    }

    fn change(&self, old: &Type, new: &Type) -> Change {
        if missing(old) || missing(new) {
            Change::Undecided
        } else if old == new {
            Change::Allowed
        } else {
            self.replaced(old, new)
        }
    }

    /// 等しくない型への、広げる・差し替える・中を変える。
    fn replaced(&self, old: &Type, new: &Type) -> Change {
        let mut undecided = false;
        let sort = |name: &str| self.models.names.index().sort(name);
        if let Type::Ref(named) = new {
            let sort = sort(&named.target);
            let arms = self
                .unions
                .get(&named.target)
                .filter(|_| sort == Some(Sort::Arms));
            for arm in arms.into_iter().flatten() {
                if missing(arm) {
                    undecided = true;
                } else if arm == old {
                    return Change::Allowed;
                }
            }
            if let (Type::Ref(base), Some(Sort::Model)) = (old, sort) {
                match self.models.descends(&named.target, &base.target) {
                    Change::Allowed => return Change::Allowed,
                    Change::Undecided => undecided = true,
                    Change::Refused => {}
                }
            }
            let mut at = &named.target;
            // 輪の長さは宣言の数を超えない
            let steps = if sort == Some(Sort::Scalar) {
                self.scalars.len()
            } else {
                0
            };
            for _ in 0..steps {
                let Some(Some(base)) = self.scalars.get(at) else {
                    break;
                };
                if missing(base) {
                    undecided = true;
                } else if base == old {
                    return Change::Allowed;
                }
                let Type::Ref(next) = base else {
                    break;
                };
                at = &next.target;
            }
        }
        let inner = match (old, new) {
            (Type::Optional(old), Type::Optional(new)) => self.replaced(&old.of, &new.of),
            (Type::Array(old), Type::Array(new)) => self.replaced(&old.of, &new.of),
            _ => Change::Refused,
        };
        match inner {
            Change::Refused if undecided => Change::Undecided,
            decided => decided,
        }
    }
}

/// ANALYZER_REQ37
pub(crate) fn valid_override_types(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let kinship = Kinship::new(&models);
    let mut found = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        for touched in models.touched(at) {
            let (true, Some(TypeOrKeyword::Typed(expr))) = (touched.first, &touched.tree.type_)
            else {
                continue;
            };
            let new = models.body(at).typed(expr);
            if kinship.change(&touched.base.type_, &new) == Change::Refused {
                let message = format!(
                    "フィールド {} の型を、元の型から変えられない型にしている。変えられるのは、元の型をアームに持つ union か、元の型を継いだ型。`?` と `[]` は、中の型を、そのように変えられる",
                    touched.tree.name.text
                );
                let error = error(
                    Rule::TypeReq14,
                    written.file,
                    first_token(expr).clone(),
                    message,
                );
                found.push((written.order, error));
            }
        }
    }
    ordered(found)
}

/// ANALYZER_REQ38
pub(crate) fn valid_override_shapes(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let mut found = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        for touched in models.touched(at) {
            let tree = touched.tree;
            let name = &tree.name.text;
            let adorned = !tree.modifiers.decorators.is_empty();
            let message = if !touched.first {
                Some(format!("フィールド {name} への override が、二度ある"))
            } else {
                match &tree.type_ {
                    Some(TypeOrKeyword::Keyword(_)) => (adorned || tree.modifiers.doc.is_some())
                        .then(|| format!("なくすフィールド {name} には、デコレータも説明も付けられない")),
                    _ if adorned => None,
                    Some(TypeOrKeyword::Typed(expr)) => {
                        let new = models.body(at).typed(expr);
                        let old = &touched.base.type_;
                        let narrowed = touched.narrowed || narrowed(expr);
                        (!narrowed && !missing(old) && !missing(&new) && old == &new).then(|| {
                            format!("フィールド {name} への override は、何も変えない。元と等しい型の override には、デコレータが要る")
                        })
                    }
                    None => Some(format!(
                        "フィールド {name} への override は、何も変えない。型を書かない override には、デコレータが要る"
                    )),
                }
            };
            if let Some(message) = message {
                let error = error(Rule::TypeReq15, written.file, tree.name.clone(), message);
                found.push((written.order, error));
            }
        }
    }
    ordered(found)
}

/// キーの型が、`string` か、元を辿ると `string` に着く scalar か。代わりに写る名前に着けば `None`。
fn keyed_by_string(
    names: &Names,
    scalars: &Scalars<'_>,
    key: &TypeExpr,
    namespace: &str,
) -> Option<bool> {
    if !bare(key) {
        return Some(false);
    }
    let name = first_token(key);
    if let Some(core) = core(&name.text) {
        return Some(core == hozo_ir::generated::CoreName::String);
    }
    let entry = target(names, name, namespace, Place::Type)?;
    if entry.sort != Some(Sort::Scalar) {
        return Some(false);
    }
    let mut at = scalars.at(entry)?;
    // 輪の長さは宣言の数を超えない
    for _ in 0..scalars.decls.len() {
        let written = &scalars.decls[at];
        let decl = written.decl;
        let base = match &decl.base {
            Some(base) if decl.ambient.is_none() && bare(base) => base,
            _ => return Some(false),
        };
        let name = first_token(base);
        if let Some(core) = core(&name.text) {
            return Some(core == hozo_ir::generated::CoreName::String);
        }
        // 元が scalar を指さなければ、代わりに写る
        at = scalars.parents[at]?;
    }
    Some(false)
}

/// ANALYZER_REQ32
pub(crate) fn valid_index_keys(names: &Names) -> Vec<ParseError> {
    let scalars = Scalars::new(names);
    let found = written(names, model_of)
        .iter()
        .filter_map(|written| {
            let key = &index(&written.decl.members)?.key;
            if keyed_by_string(names, &scalars, key, written.namespace)? {
                return None;
            }
            let message = format!(
                "model {} のインデックスのキーの型は、string か、元が string の scalar だけ",
                written.decl.name.text
            );
            let found = error(
                Rule::TypeReq11,
                written.file,
                first_token(key).clone(),
                message,
            );
            Some((written.order, found))
        })
        .collect();
    ordered(found)
}

/// ANALYZER_REQ33
pub(crate) fn valid_added_fields(names: &Names) -> Vec<ParseError> {
    let models = Models::new(names);
    let mut found = Vec::new();
    for (at, written) in models.decls.iter().enumerate() {
        let Some(base) = models.inherited(at) else {
            continue;
        };
        let inherited = &models.expanded[base].fields;
        for field in fields(&written.decl.members) {
            if inherited.iter().any(|known| known.name == field.name.text) {
                let message = format!(
                    "フィールド {} は、元の model にある。元のフィールドを変えるには、override を書く",
                    field.name.text
                );
                let found_error = error(Rule::TypeReq13, written.file, field.name.clone(), message);
                found.push((written.order, found_error));
            }
        }
    }
    ordered(found)
}
