//! コマンドライン `hozoc` の、葉と分類の、単体テスト。
//!
//! 生成した口（`hozoc::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`VerdictExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_analyzer::generated::{Output, ProjectFiles};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_config::generated::{
    Abroad, Declared, Home, Imported, Loaded, Opened, Outputs, Reach, Scoped, Target, Unit, Units,
    Used, VocabularyFile,
};
use hozo_ir::generated::{
    Namespace, NamespaceConfig, NamespaceConfigs, Options, Program, Project, Seams, Spec,
    TranspilerOptions, VocabularyOwner,
};
use hozo_ir::plugin::{CoverageRequest, EmitRequest, File};
use hozo_plugin_host::generated::{Order, Plugin, Query};
use hozo_runtime::Error;
use hozo_transpile::generated::{Request, Written};
use hozoc::generated::testkit::*;
use hozoc::generated::{
    classify_analysis, classify_verdict, Analysis, Changes, Ended, Leaves, Located, Opening,
    OwnerConfigsCalls, OwnersCalls, ProjectConfigsCalls, ProjectHomesCalls, ReachedCalls, Record,
    Verdict,
};
use hozoc::Cli;

mod leaves;
