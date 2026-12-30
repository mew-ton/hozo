//! リンター: IR を読み、規則に反する所を、診断にして返す。

use std::rc::Rc;

use hozo_common::generated::Diagnostic;
use hozo_ir::generated::{Bind, Classify, Decl, Decorator, Effect, Exception, Op, Program, State};
use hozo_runtime::Error;

use generated::{
    Attached, Body, BranchedCalls, CaughtMatch, ClassifiedCalls, Cycle, DeclaredCalls,
    DecoratedCalls, Disjointed, Emitting, Head, Limits, LintError, Rule, Setting, SignedCalls,
    StatedCalls, Target, TargetedCalls, WiredCalls,
};

use rule_cases::*;

#[rustfmt::skip]
pub mod generated;

mod body;
mod branched;
mod carried;
mod classified;
mod cycles;
mod declared;
mod decorated;
mod deprecated;
mod exported;
mod find;
mod leaves;
mod naming;
mod repeats;
mod reported;
mod rule_cases;
mod signed;
mod stated;
mod targeted;
mod walk;
mod wired;

/// 葉の実装。
pub struct Lint;

/// 葉の実装を持たせた、この名前空間の op。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Lint))
}
