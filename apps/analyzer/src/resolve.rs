//! 名前の解決（ANALYZER_REQ21〜ANALYZER_REQ23）。

use std::collections::{HashMap, HashSet};

use crate::ambient::hozo::analyzer::{
    AnyType, Arm, ArmBody, ArmType, Block, CaseTyping, ClassifyDecl, ClassifySubject, Clause,
    DecoratorDecl, DecoratorParam, EffectTarget, Expr, Handler, KindRef, MatchArms, Member,
    Modifiers, Param, ParamType, Stmt, StmtForm, Tree, TypeExpr, TypeOrKeyword, TypePrefix,
};
use crate::generated::Token;
use crate::headed::{Entry, Sort};
use crate::table::CORE_NAMES;
use crate::tags;

/// 名前を書いた位置（RES_REQ4 の受け付ける種類を分ける単位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Type,
    ScalarBase,
    ModelBase,
    Thrown,
    Halted,
    Effect,
    Read,
    Decorator,
    Member,
    State,
    /// classify の対象に、名前だけを、一つ書いた位置。
    Subject,
    /// デコレータの引数の型。
    ParamType,
    /// `effects X as A -> B` の `X`。
    Transition,
    /// op の `calls` の節。
    Called,
    /// `implicit calls` の節。
    ImplicitCalled,
    /// 効果の宛先 `effects S.op`。
    Target,
    /// 型の式の `on` の後ろのケース。
    Case,
    /// 行の遷移の `as` の後ろの名前。
    Row,
    /// 受け付ける種類を判定しない位置。
    Unjudged,
}

impl Place {
    /// この位置が、種類 `sort` の宣言を、受け付けるか。`implicit` は、その宣言に、`implicit` が付くか。
    pub(crate) fn accepts(self, sort: Sort, implicit: bool) -> bool {
        match self {
            Place::Type => matches!(sort, Sort::Model | Sort::Scalar | Sort::Arms),
            Place::ScalarBase => sort == Sort::Scalar,
            Place::ModelBase => sort == Sort::Model,
            Place::Thrown => matches!(sort, Sort::Exception | Sort::Names),
            Place::Halted => sort == Sort::Effect,
            Place::Effect => matches!(sort, Sort::Effect | Sort::Names),
            Place::Read => matches!(sort, Sort::Read | Sort::State),
            Place::Decorator => sort == Sort::Decorator,
            Place::Member => matches!(sort, Sort::Exception | Sort::Effect | Sort::Names),
            Place::State => sort == Sort::State,
            Place::Subject => matches!(
                sort,
                Sort::Model | Sort::Scalar | Sort::Arms | Sort::Op | Sort::State | Sort::States
            ),
            Place::ParamType => {
                matches!(sort, Sort::Model | Sort::Scalar | Sort::Arms | Sort::Names)
            }
            Place::Transition => matches!(sort, Sort::State | Sort::States),
            Place::Called => matches!(sort, Sort::Op | Sort::Read | Sort::Effect) && !implicit,
            Place::ImplicitCalled => matches!(sort, Sort::Op | Sort::Read | Sort::Effect),
            Place::Target | Place::Case | Place::Row => false,
            Place::Unjudged => true,
        }
    }
}

pub(crate) struct Use {
    pub(crate) name: Token,
    pub(crate) place: Place,
}

struct Found(Vec<Use>);

impl Found {
    fn push(&mut self, name: &Token, place: Place) {
        self.0.push(Use {
            name: name.clone(),
            place,
        });
    }

    fn extend<'a>(&mut self, names: impl IntoIterator<Item = &'a Token>, place: Place) {
        for name in names {
            self.push(name, place);
        }
    }
}

/// 名前だけを書いた型の式か。
pub(crate) fn bare(expr: &TypeExpr) -> bool {
    matches!(expr.prefix, TypePrefix::Named(_)) && expr.suffixes.is_empty() && expr.cases.is_empty()
}

/// 宣言の木に現れる宣言参照名と位置（書いた順。配線本体内は `val` の型の式だけ）。
#[allow(clippy::too_many_lines)]
pub(crate) fn uses(tree: &Tree) -> Vec<Use> {
    let mut found = Found(Vec::new());
    match tree {
        Tree::Model(model) => {
            modifiers(&model.modifiers, &mut found);
            found.extend(&model.base, Place::ModelBase);
            members(&model.members, &mut found);
        }
        Tree::Scalar(scalar) => {
            modifiers(&scalar.modifiers, &mut found);
            if let Some(base) = &scalar.base {
                // 名前だけでない元は TYPE_REQ9 の対象
                let place = if bare(base) {
                    Place::ScalarBase
                } else {
                    Place::Unjudged
                };
                typed(base, place, &mut found);
            }
        }
        Tree::Union(union) => {
            modifiers(&union.modifiers, &mut found);
            // アームと混ざった union はそれ自体が UNION_REQ1 の誤り
            let mixed = union.members.iter().any(|member| member.type_.is_some());
            let bare = if mixed {
                Place::Unjudged
            } else {
                Place::Member
            };
            for member in &union.members {
                match &member.type_ {
                    None => found.push(&member.name, bare),
                    Some(ArmType::Typed(expr)) => typed(expr, Place::Type, &mut found),
                    Some(ArmType::Inline(inline)) => members(&inline.members, &mut found),
                }
            }
        }
        Tree::State(state) => {
            modifiers(&state.modifiers, &mut found);
            typed(&state.type_, Place::Type, &mut found);
        }
        Tree::Ambient(ambient) => {
            modifiers(&ambient.modifiers, &mut found);
            typed(&ambient.type_, Place::Type, &mut found);
        }
        Tree::Op(op) => {
            modifiers(&op.modifiers, &mut found);
            params(&op.params, &mut found);
            if let Some(type_) = &op.type_ {
                returned(type_.returns.as_ref(), Place::Type, &mut found);
                clauses(&type_.clauses, &[], &mut found);
            }
            body(op.body.as_ref(), &mut found);
        }
        Tree::Read(read) => {
            modifiers(&read.modifiers, &mut found);
            params(&read.params, &mut found);
            returned(read.type_.returns.as_ref(), Place::Type, &mut found);
            found.extend(&read.type_.target, Place::State);
        }
        Tree::Effect(effect) => {
            modifiers(&effect.modifiers, &mut found);
            params(&effect.params, &mut found);
            returned(effect.type_.returns.as_ref(), Place::Unjudged, &mut found);
            found.extend(&effect.type_.throws, Place::Thrown);
            match &effect.type_.target {
                Some(EffectTarget::Builtin(builtin)) => {
                    found.push(&builtin.target, Place::Target);
                    let row = builtin.row.iter().filter(|row| row.text != "else");
                    found.extend(row, Place::Row);
                }
                Some(EffectTarget::Transition(transition)) => {
                    found.push(&transition.subject, Place::Transition);
                }
                None => {}
            }
        }
        Tree::Exception(exception) => {
            modifiers(&exception.modifiers, &mut found);
            params(&exception.params, &mut found);
            if let Some(shape) = &exception.shape {
                typed(shape, Place::Type, &mut found);
            }
            body(exception.body.as_ref(), &mut found);
        }
        Tree::Classify(classify) => {
            modifiers(&classify.modifiers, &mut found);
            if let ClassifySubject::Types(types) = &classify.subject {
                let place = match types.as_slice() {
                    [only] if bare(only) => Place::Subject,
                    [_] => Place::Type,
                    _ => Place::Unjudged,
                };
                for expr in types {
                    typed(expr, place, &mut found);
                }
            }
            for case in &classify.cases {
                modifiers(&case.modifiers, &mut found);
                for typing in &case.typings {
                    match typing {
                        CaseTyping::Value(value) => {
                            typed(&value.subject, Place::Unjudged, &mut found);
                            returned(Some(&value.type_), Place::Type, &mut found);
                        }
                        CaseTyping::Exception(exception) => {
                            found.extend(&exception.exceptions, Place::Thrown);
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
            body(decorator.body.as_ref(), &mut found);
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
            found.push(&alias.target.name, Place::Decorator);
        }
        Tree::Bind(bind) => found.push(&bind.name, Place::State),
    }
    found.0
}

/// 配線の本体の `val` に書いた型の式（書いた順）。
pub(crate) fn val_types(block: &Block) -> Vec<&TypeExpr> {
    let mut found = Vec::new();
    statements(&block.statements, &mut found);
    found
}

fn arms<'a>(arms: &'a MatchArms, found: &mut Vec<&'a TypeExpr>) {
    let bodies = arms.arms.iter().map(|arm| &arm.body);
    for body in bodies.chain(arms.rest.iter().map(|arm| &arm.body)) {
        if let ArmBody::Block(block) = body {
            statements(&block.statements, found);
        }
    }
}

fn value<'a>(expr: &'a Expr, found: &mut Vec<&'a TypeExpr>) {
    if let Expr::Match(matched) = expr {
        arms(&matched.body, found);
    }
}

fn statements<'a>(written: &'a [Stmt], found: &mut Vec<&'a TypeExpr>) {
    for statement in written {
        match &statement.form {
            StmtForm::Val(decl) => {
                found.extend(decl.names.iter().filter_map(|name| name.type_.as_ref()));
                if let Some(expr) = &decl.value {
                    value(expr, found);
                }
            }
            StmtForm::Assign(assign) => value(&assign.value, found),
            StmtForm::Collect(collect) => value(&collect.value, found),
            StmtForm::Return(expr) => value(expr, found),
            StmtForm::Call(_) => {}
            StmtForm::Match(matched) => arms(&matched.body, found),
            StmtForm::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    match arm {
                        Arm::Block(block) => statements(&block.statements, found),
                        Arm::Single(single) => statements(std::slice::from_ref(single), found),
                    }
                }
            }
            StmtForm::For(looped) => statements(&looped.body.statements, found),
            StmtForm::Try(tried) => {
                statements(&tried.body.statements, found);
                match &tried.handler {
                    Handler::Block(block) => statements(&block.statements, found),
                    Handler::Arms(handled) => arms(&handled.body, found),
                }
            }
        }
    }
}

/// 配線の本体の `val` の型の式内の名前。
fn body(block: Option<&Block>, found: &mut Found) {
    for expr in block.map(val_types).unwrap_or_default() {
        typed(expr, Place::Type, found);
    }
}

/// 修飾内の名前（説明コメント内のデコレータタグ名とデコレータ適用名）。
fn modifiers(modifiers: &Modifiers, found: &mut Found) {
    if let Some(doc) = &modifiers.doc {
        found.extend(&tags::decorator_names(doc), Place::Decorator);
    }
    let applied = modifiers.decorators.iter();
    found.extend(applied.map(|decorator| &decorator.name), Place::Decorator);
}

/// 節内の名前（宣言自身の引数名で始まるものは除く）。
fn clauses(clauses: &[Clause], own: &[&str], found: &mut Found) {
    let mut names: Vec<(&Token, Place)> = Vec::new();
    for clause in clauses {
        let (tokens, place): (&[Token], Place) = match clause {
            Clause::Throws(throws) => (&throws.exceptions, Place::Thrown),
            Clause::Catches(catches) => {
                let halted = catches.target.iter().map(|name| (name, Place::Halted));
                names.extend(catches.exceptions.iter().map(|name| (name, Place::Thrown)));
                names.extend(halted);
                continue;
            }
            Clause::Reads(elements) => (elements, Place::Read),
            Clause::Effects(elements) => (elements, Place::Effect),
            Clause::Calls(called) => (called, Place::Called),
            Clause::ImplicitCalls(_, called) => (called, Place::ImplicitCalled),
        };
        names.extend(tokens.iter().map(|name| (name, place)));
    }
    for (name, place) in names {
        if !own.contains(&first(&name.text)) {
            found.push(name, place);
        }
    }
}

fn first(name: &str) -> &str {
    name.split_once('.').map_or(name, |(head, _)| head)
}

/// 型の式内の宣言参照名（形の語・リテラル・核の型は除く）。
fn typed(expr: &TypeExpr, place: Place, found: &mut Found) {
    match &expr.prefix {
        TypePrefix::Named(name) => {
            if !CORE_NAMES.contains(&name.text.as_str()) {
                found.push(name, place);
            }
        }
        TypePrefix::Literal(_) => {}
        TypePrefix::Shaped(shaped) => typed(&shaped.inner, place, found),
    }
    found.extend(&expr.cases, Place::Case);
}

fn returned(returns: Option<&TypeOrKeyword>, place: Place, found: &mut Found) {
    if let Some(TypeOrKeyword::Typed(expr)) = returns {
        typed(expr, place, found);
    }
}

fn members(members: &[Member], found: &mut Found) {
    for member in members {
        match member {
            Member::Field(field) => {
                modifiers(&field.modifiers, found);
                typed(&field.type_, Place::Type, found);
            }
            Member::Override(overridden) => {
                modifiers(&overridden.modifiers, found);
                returned(overridden.type_.as_ref(), Place::Type, found);
            }
            Member::Index(index) => {
                typed(&index.key, Place::Type, found);
                typed(&index.value, Place::Type, found);
            }
        }
    }
}

fn params(params: &[Param], found: &mut Found) {
    for param in params {
        let applied = param.decorators.iter();
        found.extend(applied.map(|decorator| &decorator.name), Place::Decorator);
        typed(&param.type_, Place::Type, found);
    }
}

fn decorator_params<'a>(params: impl Iterator<Item = &'a DecoratorParam>, found: &mut Found) {
    for param in params {
        match &param.type_ {
            ParamType::Types(types) => {
                for expr in types {
                    typed(expr, Place::Unjudged, found);
                }
            }
            ParamType::Any(AnyType { kind: of, on, .. }) => {
                kind(of, found);
                found.extend(on, Place::Unjudged);
            }
        }
    }
}

fn kind(kind: &KindRef, found: &mut Found) {
    if let KindRef::Case(case) = kind {
        returned(case.subject.as_ref(), Place::Unjudged, found);
    }
}

pub(crate) enum Lookup<'a> {
    Found(&'a Entry),
    Missing,
    /// 名前空間名かつ宣言名の箇所を通る。
    Ambiguous,
    Namespace,
    /// 宣言の先を辿る名前: 宣言の部分が指す宣言と、その要素の数。
    Reached(&'a Entry, usize),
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

    /// classify の宣言が、その名前の先頭の宣言で、状態の分類か。対象が二つ以上なら、対象の中身によらず、状態の分類。
    pub(crate) fn over_states(&self, file: &str, namespace: &str, decl: &ClassifyDecl) -> bool {
        let first = self
            .declared(namespace, &decl.name.text)
            .is_some_and(|entry| {
                entry.file == file && entry.name == decl.name && entry.sort == Some(Sort::Classify)
            });
        let ClassifySubject::Types(exprs) = &decl.subject else {
            return false;
        };
        first
            && match exprs.as_slice() {
                [] => false,
                [only] => match &only.prefix {
                    TypePrefix::Named(name) if bare(only) => matches!(
                        self.lookup(name, namespace),
                        Lookup::Found(entry) if entry.sort == Some(Sort::State)
                    ),
                    _ => false,
                },
                _ => true,
            }
    }

    /// 先頭の宣言の種類を、状態の分類にする。
    pub(crate) fn restate(&mut self, namespace: &str, name: &str) {
        if let Some(entry) = self
            .declarations
            .get_mut(&(namespace.to_string(), name.to_string()))
        {
            entry.sort = Some(Sort::States);
        }
    }

    fn declared(&self, namespace: &str, name: &str) -> Option<&Entry> {
        self.declarations
            .get(&(namespace.to_string(), name.to_string()))
    }

    pub(crate) fn is_namespace(&self, name: &str) -> bool {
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

    /// 完全な名前の指す宣言の種類。
    pub(crate) fn sort(&self, name: &str) -> Option<Sort> {
        let (namespace, last) = name.rsplit_once('.').unwrap_or(("", name));
        self.declared(namespace, last)?.sort
    }

    /// 宣言を指す先頭のうち、いちばん短いもの。名前空間の名前でもある先頭は、宣言を指すものに、数えない。
    fn rooted(&self, text: &str, namespace: &str) -> Option<(&Entry, usize)> {
        let ends = text.match_indices('.').map(|(at, _)| at);
        ends.enumerate().find_map(|(at, end)| {
            let head = &text[..end];
            let entry = self.target(head, namespace)?;
            (!self.is_namespace(head)).then_some((entry, at + 1))
        })
    }

    pub(crate) fn lookup(&self, name: &Token, namespace: &str) -> Lookup<'_> {
        let text = name.text.as_str();
        if !text.contains('.') {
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
            None => match self.rooted(text, namespace) {
                Some((entry, taken)) => Lookup::Reached(entry, taken),
                None => Lookup::Missing,
            },
        }
    }
}
