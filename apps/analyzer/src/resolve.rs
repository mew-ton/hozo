//! 名前の解決（ANALYZER_REQ21〜ANALYZER_REQ23）。

mod index;
mod place;

use std::collections::{HashMap, HashSet};

use crate::ambient::hozo::analyzer::{
    AnyType, Arm, ArmBody, ArmType, Block, CaseTyping, ClassifyDecl, ClassifySubject, Clause,
    DecoratorDecl, DecoratorParam, EffectTarget, Expr, Handler, KindRef, MatchArms, Member,
    Modifiers, Param, ParamType, Stmt, StmtForm, Tree, TypeExpr, TypeOrKeyword, TypePrefix,
};
use crate::called;
use crate::generated::Token;
use crate::headed::{Entry, Sort};
use crate::table::CORE_NAMES;
use crate::tags;

use place::*;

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

pub(crate) struct Use {
    pub(crate) name: Token,
    pub(crate) place: Place,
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
