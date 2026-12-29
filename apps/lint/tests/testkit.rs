//! リンターの、葉の単体テスト（`spec/lint.hozo`）。
//!
//! 生成した口（`hozo_lint::generated::testkit`）の、葉ごとのケース（`LeafCases`）を実装する。期待する値は、葉と型の説明から、
//! 手で書く。
//!
//! - 判定の葉には、その規則に反する所を、一つだけ持つ仕様の、単位か材料を渡し、返す誤りが、その一つであることを確かめる。
//!   規則ごとの、細かい条件は、`tests/requirements.rs` と `tests/rules.rs` が確かめる。
//! - 判定の葉に渡す材料（`Head`、`Body`、`Cycle`、`CaughtMatch`、`Disjointed`）は、材料を求める葉で作る。
//! - 段の葉には、判定の葉が、自分の規則の誤り（メッセージは、葉の名前）を答える口を渡し、単位の順に、段の `calls` の順で、判定を
//!   呼ぶこと（`Requirement.LINT_REQ3`）を確かめる。
//! - 段 `targeted` の葉には、同じ答えを返す口と、二つの単位を渡し、単位の順に呼ぶことと、同じ位置の、同じ規則の誤りを、一度だけ
//!   返すこと（`Requirement.LINT_REQ5`）を確かめる。
//! - 分類 `Rule` の例（`RuleExamples`）は、ケースごとに、そのコードの誤り。
//! - 判定の葉が書く、メッセージの文面は、実装が決めるので、比べない。

use std::rc::Rc;

mod common;

use common::{assert_errors, diagnostic_of, emitting, error_of, head, program_with, target};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{
    CatchMode, Classify, Decl, Decorator, Effect, Exception, Op, Operation, Program, State,
    StateShape,
};
use hozo_lint::generated::testkit::*;
use hozo_lint::generated::{
    Attached, BlockKind, Body, CaughtException, CaughtMatch, Cycle, DirectUse, Disjointed, Head,
    Impl, Leaves, Level, Limits, LintError, NameKind, Setting, StatementKind, UnitKind,
};
use hozo_lint::Lint;
use hozo_runtime::Error;

mod leaves;
