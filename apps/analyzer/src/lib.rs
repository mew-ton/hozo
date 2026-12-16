//! IR 生成。設計は `spec/analyzer.hozo`。
//!
//! [`Analyzer`] は、生成した口（`generated` の trait `Leaves`）を、葉ごとのモジュールにつなぐ。
//!
//! | 葉 | モジュール | 使うモジュール |
//! |---|---|---|
//! | `validScope`、`validHead`、`validBody`（判定） | `valid` | 段ごとのモジュールの読み方、説明のコメントの中のタグ（`tags`） |
//! | `scoped`（段 1） | `scoped` | 字句（`lexeme`） |
//! | `headed`（段 2） | `headed` | 範囲（`ranges`）、字句の順序（`grammar`） |
//! | `wired`（段 3） | `wired` | 配線の本体（`wiring`） |
//! | `mistakes`、`treesOf` | この中 | |
//! | `linked`（名前の段） | `linked` | 宣言の表（`table`）、宣言の中の名前（`rivals`）、名前の解決（`resolve`） |
//!
//! 段の葉は、判定を、生成した口（`ScopedCalls`、`HeadedCalls`、`WiredCalls`）を通して呼ぶ。字句の並びと、その中を読む位置は
//! `cursor`、誤りのメッセージの文は `message`。

use std::rc::Rc;

use hozo_common::generated::SourceFile;
use hozo_runtime::Error;

use ambient::hozo::analyzer::{Code, Headed, Scoped, Tree, Wired};
use generated::{CodeError, HeadedCalls, Linked, Mistakes, ScopeError, ScopedCalls, WiredCalls};

#[rustfmt::skip]
pub mod generated;

/// `ambient` の型の置き場（`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ4` の「ambient の型」）。
pub mod ambient {
    /// 名前空間 `hozo`。
    pub mod hozo {
        pub mod analyzer;
    }
}

mod cursor;
mod grammar;
mod headed;
mod lexeme;
mod linked;
mod message;
mod ranges;
mod resolve;
mod rivals;
mod scoped;
mod table;
mod tags;
mod valid;
mod wired;
mod wiring;

/// 葉の実装。
pub struct Analyzer;

impl generated::Leaves for Analyzer {
    fn valid_scope(&self, code: &Code) -> Result<ScopeError, Error> {
        Ok(valid::valid_scope(code))
    }

    fn valid_head(&self, code: &Code) -> Result<CodeError, Error> {
        Ok(valid::valid_head(code))
    }

    fn valid_body(&self, code: &Code) -> Result<CodeError, Error> {
        Ok(valid::valid_body(code))
    }

    fn scoped(&self, calls: &dyn ScopedCalls, files: &Vec<SourceFile>) -> Result<Scoped, Error> {
        scoped::scoped(calls, files)
    }

    fn headed(&self, calls: &dyn HeadedCalls, scoped: &Scoped) -> Result<Headed, Error> {
        headed::headed(calls, scoped)
    }

    fn wired(&self, calls: &dyn WiredCalls, headed: &Headed) -> Result<Wired, Error> {
        wired::wired(calls, headed)
    }

    fn mistakes(&self, wired: &Wired) -> Result<Mistakes, Error> {
        let headed = &wired.headed;
        Ok(Mistakes {
            scopes: headed
                .scoped
                .files
                .iter()
                .flat_map(|file| file.misplaced.iter().cloned())
                .collect(),
            heads: headed
                .files
                .iter()
                .flat_map(|file| file.mistakes.iter().cloned())
                .collect(),
            bodies: wired
                .files
                .iter()
                .flat_map(|file| file.mistakes.iter().cloned())
                .collect(),
        })
    }

    fn trees_of(&self, wired: &Wired) -> Result<Vec<Tree>, Error> {
        Ok(wired
            .files
            .iter()
            .flat_map(|file| file.trees.iter().map(|placed| placed.tree.clone()))
            .collect())
    }

    fn linked(&self, spec: &Wired, vocabulary: &Wired) -> Result<Linked, Error> {
        Ok(linked::linked(spec, vocabulary))
    }
}

/// 名前空間 `hozo.analyzer` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Analyzer))
}
