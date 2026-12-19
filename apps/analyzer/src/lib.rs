//! Hozo 仕様の構文解析・名前解決（IR 生成）。

use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_runtime::Error;

use ambient::hozo::analyzer::{Code, Headed, Names, Scoped, Tree, Wired};
use generated::{HeadedCalls, Mistakes, ParseError, Reference, Rule, ScopedCalls, WiredCalls};

#[rustfmt::skip]
pub mod generated;

/// `ambient` の型の置き場（RUST_REQ4）。
pub mod ambient {
    pub mod hozo {
        pub mod analyzer;
    }
}

mod cursor;
mod grammar;
mod headed;
mod lexeme;
mod message;
mod names;
mod ranges;
mod resolve;
mod rivals;
mod scoped;
mod table;
mod tags;
mod valid;
mod wired;
mod wiring;

pub struct Analyzer;

impl generated::Leaves for Analyzer {
    fn valid_scope(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        Ok(valid::valid_scope(code))
    }

    fn valid_head(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        Ok(valid::valid_head(code))
    }

    fn valid_body(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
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

    fn indexed(&self, spec: &Wired, vocabulary: &Wired) -> Result<Names, Error> {
        Ok(names::indexed(spec, vocabulary))
    }

    fn valid_unique(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_unique(names))
    }

    fn valid_vocabulary_unique(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_vocabulary_unique(names))
    }

    fn valid_core_names(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_core_names(names))
    }

    fn valid_blocks(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_blocks(names))
    }

    fn valid_similar(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_similar(names))
    }

    fn valid_members(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_members(names))
    }

    fn valid_found(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_found(names))
    }

    fn valid_unambiguous(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_unambiguous(names))
    }

    fn resolved(&self, names: &Names) -> Result<Vec<Reference>, Error> {
        Ok(names::resolved(names))
    }
}

/// 誤りのコードが、ケース名と同じか。
fn coded(error: &ParseError, rule: Rule) -> Result<bool, Error> {
    Ok(error.code == rule.name())
}

impl generated::RuleCases for Analyzer {
    fn syn_req3(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::SynReq3)
    }
    fn lit_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::LitReq1)
    }
    fn res_req6(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq6)
    }
    fn ns_req3(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::NsReq3)
    }
    fn res_req7(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq7)
    }
    fn res_req8(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq8)
    }
    fn res_req11(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq11)
    }
    fn res_req12(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq12)
    }
    fn res_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq1)
    }
    fn res_req2(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq2)
    }
}

/// 重さが error の診断が、あるか。
fn faulty(diagnostics: &[Diagnostic]) -> bool {
    diagnostics
        .iter()
        .any(|found| found.severity == Severity::Error)
}

impl generated::StageCases for Analyzer {
    fn passed(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(!faulty(v))
    }
    fn rejected(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(faulty(v))
    }
}

pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Analyzer), Rc::new(Analyzer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use generated::StageCases;

    fn diagnostic(severity: Severity) -> Diagnostic {
        Diagnostic {
            severity,
            code: "X".to_string(),
            message: String::new(),
            file: None,
            range: None,
        }
    }

    #[test]
    fn stage_is_rejected_only_by_an_error() {
        let warnings = vec![diagnostic(Severity::Warning)];
        assert!(Analyzer.passed(&warnings).unwrap());
        assert!(!Analyzer.rejected(&warnings).unwrap());
        let mixed = vec![diagnostic(Severity::Warning), diagnostic(Severity::Error)];
        assert!(!Analyzer.passed(&mixed).unwrap());
        assert!(Analyzer.rejected(&mixed).unwrap());
        assert!(Analyzer.passed(&Vec::new()).unwrap());
        assert!(!Analyzer.rejected(&Vec::new()).unwrap());
    }
}
