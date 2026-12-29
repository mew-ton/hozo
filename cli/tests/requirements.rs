//! コマンドライン `hozoc` の、要求ごとのテスト（`spec/cli.hozo` の `hozo.cli.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。コマンドを一つ走らせる関数 `hozoc::run` を、
//! 一時のディレクトリを作業ディレクトリにして、プロセスの中で呼び、名前空間 `hozo.analyzer` と `hozo.lint` の op を、基底が出した
//! にせもの（`HozoAnalyzerOpsFake`、`HozoLintOpsFake`）に替える。設定を読むのと、語彙のファイルを選ぶのは、本物（`hozo.config.load`、
//! `hozo.config.vocabulary`）。
//!
//! 期待する値は、仕様と、仕様が名指しする文書（`plugins/language/spec/diagnostics.hozo`「順序」「表示」の「text」「終了コード」、
//! `plugins/language/spec/config.hozo`「形」）から、手で書く。設定の診断のメッセージの文面は、仕様が決めていないので、その行は、
//! メッセージの前までを比べる。

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use hozo_analyzer::generated::{Analysis, ProjectFiles};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{Namespace, Program};
use hozo_ir::generated::{NamespaceConfigs, OutputView, Spec};
use hozo_ir::plugin::{
    CoverageResponse, CoveredFile, EmitResponse, File, LineRange, OutputResult, TranspilerResult,
};
use hozo_lint::generated::{Emitting, Level, Limits, Setting, Target};
use hozo_plugin_host::generated::{
    Answer, Covered, Crashed, MalformedOutput, Order, Plugin, Query, Reply,
};
use hozo_runtime::testing::Suite;
use hozoc::generated::rust_design::{run_requirements, Requirements};
use hozoc::generated::testkit::{HozoAnalyzerOpsFake, HozoLintOpsFake, HozoPluginHostOpsFake};
use hozoc::generated::{HozoAnalyzerOps, HozoPluginHostOps};

mod cases;
mod links;
use links::{file_uri, slashed, symlink};
mod live;
use live::{unframed, Gate, Live};
mod messages;
use messages::*;

mod support;
use support::*;
