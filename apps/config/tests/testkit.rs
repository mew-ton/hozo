//! 設定のツールの、葉と分類の、単体テスト（`spec/config.hozo`）。
//!
//! 生成した口（`hozo_config::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`NamedExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。
//!
//! - メッセージの文面は、実装が決めるので、空でないことと、葉の説明が「含む」と言うものを含むことだけを確かめる。

use hozo_common::generated::SourceFile;
use hozo_config::generated::testkit::*;
use hozo_config::generated::{
    classify_aim, classify_based, classify_filled, classify_languages, classify_paths,
    classify_placed, classify_shape, Aim, Based, Blocked, Declared, Filled, Home, Homeless,
    Imported, Languages, Launchable, Leaves, Loaded, Manifest, Opened, Other, Overlap, Paths,
    Placed, Reach, Resolved, Ring, Scoped, Shape, Target, Transpiler, Unit, Used, VocabularyFile,
};
use hozo_config::Config;
use hozo_ir::generated::{NamespaceConfig, NamespaceConfigs, Options, Seams, TranspilerOptions};
use hozo_lint::generated::{Level, Limits, Setting};
use hozo_runtime::testing::Suite;
use hozo_runtime::Error;
use serde_json::json;

mod leaves;
