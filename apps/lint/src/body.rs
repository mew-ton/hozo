//! 単位一つの本体を、一度辿って、段 `wired` の材料を求める。

mod binding;
mod nesting;
mod walk;
mod walk_2;

use std::collections::HashSet;

use hozo_ir::generated::{
    ArmBody, Atom, Call, Callee, DecidedBy, Decl, Decorator, EffectRef, Exception, Expr, Match,
    MatchSubject, Op, Program, Span, Statement, ThrowBody, TryStmt, Type,
};

use crate::find;
use crate::generated::{
    Block, BlockKind, Body, CallSite, Declared, EarlyRead, Entry, NameKind, PlacedStatement,
    Refusal, StatementKind, UnitKind, ValUse,
};

use binding::*;
use nesting::*;
use walk_2::*;

/// op 一つの材料。`calls` の節の要素は、位置が単位の、呼び出し。
pub(crate) fn of_op(program: &Program, unit: &Op) -> Body {
    let valued = unit.returns.is_some();
    let mut walk = Walk::new(program, UnitKind::Op, &unit.name, &unit.span, valued);
    walk.body.extern_ = unit.extern_.is_some();
    walk.params(unit.params.iter().map(|param| &param.name));
    for callee in &unit.calls {
        walk.site(callee, &unit.span);
    }
    if let Some(body) = &unit.body {
        walk.outer(&body.statements);
    }
    walk.body
}

/// 例外一つの材料。
pub(crate) fn of_exception(program: &Program, unit: &Exception) -> Body {
    let mut walk = Walk::new(program, UnitKind::Exception, &unit.name, &unit.span, true);
    walk.shallow = true;
    walk.params(unit.params.iter().map(|param| &param.name));
    if let Some(body) = &unit.body {
        walk.outer(&body.statements);
    }
    walk.body
}

/// `decorator fn` 一つの材料。
pub(crate) fn of_decorator(program: &Program, unit: &Decorator) -> Body {
    let mut walk = Walk::new(program, UnitKind::Decorator, &unit.name, &unit.span, false);
    walk.params(unit.params.iter().map(|param| &param.name));
    if let Some(body) = &unit.body {
        walk.outer(&body.statements);
    }
    walk.body
}
