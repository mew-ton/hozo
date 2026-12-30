//! IR 生成のツールの、葉の単体テスト（`spec/analyzer.hozo`）。
//!
//! 生成した口（`hozo_analyzer::generated::testkit`）の、葉ごとのケース（`LeafCases`）を実装する。`calls` の op（`scoped`、
//! `headed`、`wired`）のケースには、`calls` の相手の口（`ScopedCalls`、`HeadedCalls`、`WiredCalls`）のにせもの `Judges` を渡す
//! （決定 LANG_ADR505）。期待する値は、葉と型の説明から、手で書く。
//!
//! - 構文の規則ごとの入力と、診断の位置は、`tests/requirements.rs` と `tests/rules.rs` が確かめる。ここでは、段の葉が、単位ごとに
//!   口へ判定を求め、口の答えに従うこと（`Requirement.ANALYZER_REQ4`）を確かめる。
//! - 判定の葉（`validScope`、`validHead`、`validBody`）に渡す単位（`Code`）は、クレートの外では作れないので、段の葉に、答えを覚える
//!   にせものを渡して、受け取る。
//! - 名前の段の葉（`validUnique` など）に渡す材料（`Names`）も、クレートの外では作れないので、葉 `indexed` で作る。名前の段の
//!   判定の葉は、それぞれ、自分の規則の誤りだけを返すことを確かめる。
//! - メッセージの文面は、実装が決めるので、比べない。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_analyzer::generated::testkit::*;
use hozo_analyzer::generated::{
    BuiltCalls, Code, Headed, HeadedCalls, Leaves, Mistakes, Names, Output, ParseError,
    ProjectFiles, Reference, ResolvedCalls, Scoped, ScopedCalls, Symbol, Token, Tree,
    ValidAppliedNamesCalls, ValidAppliedValuesCalls, ValidCaseTypesCalls, ValidCommentTagsCalls,
    ValidNarrowedTypesCalls, ValidPlacedValuesCalls, ValidRelationsCalls, Viewed, Wired,
    WiredCalls,
};
use hozo_analyzer::{ops, Analyzer};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{
    Decl, Entry, NamespaceConfig, NamespaceConfigs, OptionalType, Program, RefType, Seams,
    TranspilerOptions, Type,
};
use hozo_runtime::Error;

mod leaves;
