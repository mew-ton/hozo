//! IR 生成のツールの、要求ごとのテスト（`spec/analyzer.hozo` の `hozo.analyzer.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。期待する診断は、次から、手で書く:
//!
//! - 何が、生成規則の順序でないかは、`plugins/language/spec/grammar.hozo`。
//! - 診断の重さ、コード、位置は、要求の文。位置は、行と列が 1 始まりで、列は、Unicode のコードポイントで数え、終わりは、
//!   その位置を含まない（`plugins/language/spec/diagnostics.hozo`「位置」）。
//! - 型の範囲は、`Requirement.ANALYZER_REQ3`: 整数は、64 ビット符号付き。`duration` は、ナノ秒で、同じ範囲。
//!
//! メッセージの文面は、仕様が決めていないので、比べない。
//!
//! 宣言の木の形（`plugins/language/spec/grammar.hozo` の生成規則の写し）は、要求のケースでなく、`cases/trees.rs` の、op `trees` のテスト
//! （`#[test]` の関数）が確かめる。木の形の持ち主は、`ambient` の型 `Tree` を実装する、クレートの型（決定 ANALYZER_ADR16）。

mod cases;
mod common;
