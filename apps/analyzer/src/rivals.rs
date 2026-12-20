//! 宣言内で宣言する名前の衝突検出（ANALYZER_REQ20）。

use std::collections::{HashMap, HashSet};

use crate::ambient::hozo::analyzer::{
    Arm, ArmBody, ArmType, Block, DecoratorDecl, Expr, Handler, MatchArms, Member, Stmt, StmtForm,
    Tree,
};
use crate::generated::Token;
use crate::table::folded;

#[derive(Default)]
struct Names<'a>(HashMap<String, HashSet<&'a str>>);

impl<'a> Names<'a> {
    fn add(&mut self, name: &'a Token) {
        self.0
            .entry(folded(&name.text))
            .or_default()
            .insert(&name.text);
    }

    fn other(&self, folded: &str, text: &str) -> bool {
        self.0
            .get(folded)
            .is_some_and(|texts| texts.iter().any(|other| *other != text))
    }
}

pub(crate) fn clashing(tree: &Tree) -> Vec<&Token> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(model) => fields(&model.members, &mut found),
        Tree::Union(union) => {
            let mut arms = Names::default();
            for member in &union.members {
                let Some(typed) = &member.type_ else {
                    continue;
                };
                distinct(&member.name, &mut arms, &mut found);
                if let ArmType::Inline(inline) = typed {
                    fields(&inline.members, &mut found);
                }
            }
        }
        Tree::Classify(classify) => {
            let mut cases = Names::default();
            for case in &classify.cases {
                distinct(&case.name, &mut cases, &mut found);
            }
        }
        Tree::Op(op) => {
            let params = || op.params.iter().map(|p| &p.name);
            each_after(params(), &Names::default(), &mut found);
            wired(params(), op.body.as_ref(), &mut found);
        }
        Tree::Read(read) => {
            each_after(
                read.params.iter().map(|p| &p.name),
                &Names::default(),
                &mut found,
            );
        }
        Tree::Effect(effect) => {
            each_after(
                effect.params.iter().map(|p| &p.name),
                &Names::default(),
                &mut found,
            );
        }
        Tree::Exception(exception) => {
            let params = || exception.params.iter().map(|p| &p.name);
            each_after(params(), &Names::default(), &mut found);
            wired(params(), exception.body.as_ref(), &mut found);
        }
        Tree::Decorator(DecoratorDecl::Fn(decorator)) => {
            let mut wrapped = Names::default();
            if let Some(name) = &decorator.wrapped {
                wrapped.add(name);
            }
            let params = || {
                decorator
                    .params
                    .iter()
                    .chain(&decorator.rest)
                    .map(|p| &p.name)
            };
            each_after(params(), &wrapped, &mut found);
            let visible = decorator.wrapped.iter().chain(params());
            wired(visible, decorator.body.as_ref(), &mut found);
        }
        Tree::Decorator(DecoratorDecl::For(decorator)) => {
            let params = decorator.params.iter().chain(&decorator.rest);
            each_after(params.map(|p| &p.name), &Names::default(), &mut found);
        }
        Tree::Decorator(DecoratorDecl::Alias(_))
        | Tree::Scalar(_)
        | Tree::State(_)
        | Tree::Ambient(_)
        | Tree::Bind(_) => {}
    }
    found
}

/// 畳んだ名前が一致し表記が異なる場合のみ重なりとする（完全一致は別要求で弾く）。
fn distinct<'a>(name: &'a Token, before: &mut Names<'a>, found: &mut Vec<&'a Token>) {
    if before.other(&folded(&name.text), &name.text) {
        found.push(name);
    }
    before.add(name);
}

fn fields<'a>(members: &'a [Member], found: &mut Vec<&'a Token>) {
    let names = members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(&field.name),
        Member::Override(_) | Member::Index(_) => None,
    });
    each_after(names, &Names::default(), found);
}

/// 前の名前とは畳んだ名前の一致で、`guarded` とは表記違いの畳み一致で重なりとする。
fn each_after<'a>(
    names: impl Iterator<Item = &'a Token>,
    guarded: &Names<'_>,
    found: &mut Vec<&'a Token>,
) {
    let mut peers: HashSet<String> = HashSet::new();
    for name in names {
        let key = folded(&name.text);
        if peers.contains(&key) || guarded.other(&key, &name.text) {
            found.push(name);
        }
        peers.insert(key);
    }
}

/// 配線の本体で、その所で見えている名前。
struct Scope<'a, 'f> {
    visible: Vec<&'a str>,
    found: &'f mut Vec<&'a Token>,
}

impl<'a> Scope<'a, '_> {
    /// 同じ名前が見えていれば、見えている名前に足さない。
    fn declare(&mut self, name: &'a Token) {
        if self.visible.contains(&name.text.as_str()) {
            return;
        }
        let key = folded(&name.text);
        if self.visible.iter().any(|seen| folded(seen) == key) {
            self.found.push(name);
        }
        self.visible.push(&name.text);
    }

    fn block(&mut self, written: &'a [Stmt]) {
        let outer = self.visible.len();
        for statement in written {
            self.statement(statement);
        }
        self.visible.truncate(outer);
    }

    fn arms(&mut self, arms: &'a MatchArms) {
        let bodies = arms.arms.iter().map(|arm| &arm.body);
        for body in bodies.chain(arms.rest.iter().map(|arm| &arm.body)) {
            if let ArmBody::Block(block) = body {
                self.block(&block.statements);
            }
        }
    }

    fn value(&mut self, expr: &'a Expr) {
        if let Expr::Match(matched) = expr {
            self.arms(&matched.body);
        }
    }

    fn statement(&mut self, statement: &'a Stmt) {
        match &statement.form {
            StmtForm::Val(decl) => {
                if let Some(expr) = &decl.value {
                    self.value(expr);
                }
                let outer = self.visible.len();
                for name in &decl.names {
                    self.declare(&name.name);
                    self.visible.truncate(outer);
                }
                self.visible
                    .extend(decl.names.iter().map(|name| name.name.text.as_str()));
            }
            StmtForm::Assign(assign) => self.value(&assign.value),
            StmtForm::Collect(collect) => self.value(&collect.value),
            StmtForm::Return(expr) => self.value(expr),
            StmtForm::Call(_) => {}
            StmtForm::Match(matched) => self.arms(&matched.body),
            StmtForm::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    match arm {
                        Arm::Block(block) => self.block(&block.statements),
                        Arm::Single(single) => self.block(std::slice::from_ref(single)),
                    }
                }
            }
            StmtForm::For(looped) => {
                let outer = self.visible.len();
                self.declare(&looped.variable);
                self.block(&looped.body.statements);
                self.visible.truncate(outer);
            }
            StmtForm::Try(tried) => {
                self.block(&tried.body.statements);
                let outer = self.visible.len();
                self.declare(&tried.caught);
                match &tried.handler {
                    Handler::Block(block) => self.block(&block.statements),
                    Handler::Arms(handled) => self.arms(&handled.body),
                }
                self.visible.truncate(outer);
            }
        }
    }
}

/// 本体 `body` で宣言する名前のうち、見えている名前と、表記違いの畳み一致で重なるもの。`params` は、比べる相手になる、本体の外の名前。
fn wired<'a>(
    params: impl Iterator<Item = &'a Token>,
    body: Option<&'a Block>,
    found: &mut Vec<&'a Token>,
) {
    let Some(body) = body else {
        return;
    };
    let visible = params.map(|name| name.text.as_str()).collect();
    Scope { visible, found }.block(&body.statements);
}
