//! Hozo 仕様の構文解析・名前解決（IR 生成）。

use std::rc::Rc;

use hozo_common::generated::{Diagnostic, SourceFile};
use hozo_ir::generated::{Entry, NamespaceConfigs, Program};
use hozo_runtime::Error;

use ambient::hozo::analyzer::{Code, Headed, Names, Scoped, Tree, Wired};
use generated::{
    BuiltCalls, HeadedCalls, Mistakes, Output, ParseError, ProjectFiles, Reference, ResolvedCalls,
    Rule, ScopedCalls, Symbol, ValidAppliedNamesCalls, ValidAppliedValuesCalls,
    ValidCaseTypesCalls, ValidCommentTagsCalls, ValidNarrowedTypesCalls, ValidPlacedValuesCalls,
    ValidRelationsCalls, Viewed, WiredCalls,
};
use hozo_ir::generated::Type;

use leaves::*;

#[rustfmt::skip]
pub mod generated;

/// `ambient` の型の置き場（RUST_REQ4）。
pub mod ambient {
    pub mod hozo {
        pub mod analyzer;
    }
}

mod applied;
mod arguments;
mod binds;
mod bodies;
mod built;
mod called;
mod carried;
mod classifies;
mod comments;
mod cursor;
mod decorators;
mod docs;
mod effects;
mod entries;
mod exceptions;
mod finite;
mod grammar;
mod headed;
mod leaves;
mod lexeme;
mod literal;
mod message;
mod models;
mod names;
mod narrowings;
mod ops;
mod outline;
mod positions;
mod ranges;
mod reads;
mod resolve;
mod rivals;
mod rule_cases;
mod scoped;
mod signed;
mod subsets;
mod table;
mod tags;
mod unions;
mod uses;
mod valid;
mod viewed;
mod wired;
mod wiring;

pub struct Analyzer;

pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Analyzer))
}
