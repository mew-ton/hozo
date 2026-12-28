//! Hozo 仕様の構文解析・名前解決（IR 生成）。

use std::rc::Rc;

use hozo_common::generated::{Diagnostic, SourceFile};
use hozo_ir::generated::{Entry, NamespaceConfigs, Program};
use hozo_runtime::Error;

use ambient::hozo::analyzer::{Code, Headed, Names, Scoped, Tree, Wired};
use generated::{
    BuiltCalls, HeadedCalls, Mistakes, Output, ParseError, ProjectFiles, Reference, ResolvedCalls,
    Rule, ScopedCalls, Symbol, ValidAppliedValuesCalls, ValidCaseTypesCalls, ValidCommentTagsCalls,
    ValidNarrowedTypesCalls, ValidPlacedValuesCalls, ValidRelationsCalls, Viewed, WiredCalls,
};
use hozo_ir::generated::Type;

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

    fn outlined(&self, wired: &Wired) -> Result<Vec<Symbol>, Error> {
        Ok(outline::outlined(wired))
    }

    fn indexed(&self, spec: &Wired, vocabulary: &Wired) -> Result<Names, Error> {
        Ok(names::indexed(spec, vocabulary))
    }

    fn foreign_files(&self, projects: &Vec<ProjectFiles>) -> Result<Vec<SourceFile>, Error> {
        Ok(names::foreign_files(projects))
    }

    fn joined(
        &self,
        names: &Names,
        foreign: &Wired,
        projects: &Vec<ProjectFiles>,
    ) -> Result<Names, Error> {
        Ok(names::joined(names, foreign, projects))
    }

    fn valid_visible(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_visible(names))
    }

    fn kept(&self, diagnostics: &Vec<Diagnostic>, names: &Names) -> Result<Vec<Diagnostic>, Error> {
        Ok(names::kept(diagnostics, names))
    }

    fn entries(
        &self,
        program: &Program,
        namespaces: &NamespaceConfigs,
        output: &Output,
    ) -> Result<Vec<Entry>, Error> {
        Ok(entries::entries(program, namespaces, output))
    }

    fn viewed(&self, program: &Program, viewer: &String) -> Result<Viewed, Error> {
        Ok(viewed::viewed(program, viewer))
    }

    fn unreadable(
        &self,
        diagnostics: &Vec<Diagnostic>,
        names: &Names,
    ) -> Result<Vec<String>, Error> {
        Ok(names::unreadable(diagnostics, names))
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

    fn valid_accepted(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_accepted(names))
    }

    fn valid_reached(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(names::valid_reached(names))
    }

    fn resolved(&self, calls: &dyn ResolvedCalls, names: &Names) -> Result<Vec<Reference>, Error> {
        built::resolved(calls, names)
    }

    fn valid_scalar_bases(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(built::valid_scalar_bases(names))
    }

    fn valid_model_bases(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(models::valid_model_bases(names))
    }

    fn valid_index_keys(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(models::valid_index_keys(names))
    }

    fn valid_added_fields(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(models::valid_added_fields(names))
    }

    fn valid_known_types(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(positions::valid_known_types(names))
    }

    fn valid_inspectable_types(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(positions::valid_inspectable_types(names))
    }

    fn valid_override_types(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(models::valid_override_types(names))
    }

    fn valid_override_shapes(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(models::valid_override_shapes(names))
    }

    fn valid_classify_subjects(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(classifies::valid_classify_subjects(names))
    }

    fn valid_op_subjects(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(classifies::valid_op_subjects(names))
    }

    fn valid_case_subjects(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(classifies::valid_case_subjects(names))
    }
    fn subset(&self, names: &Names, part: &Type, whole: &Type) -> Result<bool, Error> {
        Ok(subsets::subset(names, part, whole))
    }

    fn valid_case_types(
        &self,
        calls: &dyn ValidCaseTypesCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        classifies::valid_case_types(calls, names)
    }

    fn valid_narrowed_types(
        &self,
        calls: &dyn ValidNarrowedTypesCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        narrowings::valid_narrowed_types(calls, names)
    }

    fn valid_remainder_cases(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(classifies::valid_remainder_cases(names))
    }

    fn valid_exception_cases(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(classifies::valid_exception_cases(names))
    }

    fn valid_disjoint_cases(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(classifies::valid_disjoint_cases(names))
    }

    fn valid_decorator_decls(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(decorators::valid_decorator_decls(names))
    }

    fn valid_exception_shapes(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(exceptions::valid_exception_shapes(names))
    }

    fn valid_transitions(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(effects::valid_transitions(names))
    }

    fn valid_rows(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(effects::valid_rows(names))
    }

    fn valid_binds(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(built::valid_binds(names))
    }

    fn valid_op_clauses(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(ops::valid_op_clauses(names))
    }

    fn valid_never_ops(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(built::valid_never_ops(names))
    }

    fn valid_relations(
        &self,
        calls: &dyn ValidRelationsCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        built::valid_relations(calls, names)
    }

    fn valid_results(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(reads::valid_results(names))
    }

    fn valid_finite_decls(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(finite::valid_finite_decls(names))
    }

    fn valid_narrowed_cycles(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(finite::valid_narrowed_cycles(names))
    }

    fn valid_union_members(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(unions::valid_union_members(names))
    }

    fn distinct_literal_arms(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(unions::distinct_literal_arms(names))
    }

    fn valid_placed_values(
        &self,
        calls: &dyn ValidPlacedValuesCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        built::valid_placed_values(calls, names)
    }

    fn valid_application_targets(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(built::valid_application_targets(names))
    }

    fn valid_application_arguments(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(built::valid_application_arguments(names))
    }

    fn valid_applied_names(&self, names: &Names) -> Result<Vec<ParseError>, Error> {
        Ok(built::valid_applied_names(names))
    }

    fn valid_comment_tags(
        &self,
        calls: &dyn ValidCommentTagsCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        built::valid_comment_tags(calls, names)
    }

    fn valid_applied_values(
        &self,
        calls: &dyn ValidAppliedValuesCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        built::valid_applied_values(calls, names)
    }

    fn built(&self, calls: &dyn BuiltCalls, names: &Names) -> Result<Program, Error> {
        built::built(calls, names)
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
    fn res_req4(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq4)
    }
    fn type_req9(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq9)
    }
    fn type_req10(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq10)
    }
    fn type_req11(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq11)
    }
    fn type_req20(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq20)
    }
    fn type_req24(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq24)
    }
    fn res_req3(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq3)
    }
    fn res_req5(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq5)
    }
    fn res_req9(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq9)
    }
    fn res_req10(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ResReq10)
    }
    fn bind_req4(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::BindReq4)
    }
    fn wire_req16(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::WireReq16)
    }
    fn dec_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq1)
    }
    fn dec_req11(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq11)
    }
    fn dec_req12(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq12)
    }
    fn doc_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DocReq1)
    }

    fn doc_req2(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DocReq2)
    }

    fn dec_req25(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq25)
    }

    fn dec_req7(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq7)
    }
    fn type_req12(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq12)
    }
    fn type_req13(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq13)
    }
    fn type_req14(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq14)
    }
    fn type_req15(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq15)
    }
    fn type_req18(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq18)
    }
    fn type_req25(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq25)
    }
    fn type_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq1)
    }
    fn type_req3(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq3)
    }
    fn type_req4(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq4)
    }
    fn type_req5(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq5)
    }
    fn type_req6(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq6)
    }
    fn type_req19(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq19)
    }
    fn match_req4(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::MatchReq4)
    }
    fn match_req6(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::MatchReq6)
    }
    fn match_req7(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::MatchReq7)
    }
    fn match_req2(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::MatchReq2)
    }
    fn match_req8(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::MatchReq8)
    }
    fn type_req7(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq7)
    }
    fn type_req8(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq8)
    }
    fn type_req16(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq16)
    }
    fn type_req22(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq22)
    }
    fn type_req23(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq23)
    }
    fn cls_req3(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq3)
    }
    fn cls_req4(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq4)
    }
    fn cls_req5(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq5)
    }
    fn cls_req6(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq6)
    }
    fn cls_req7(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq7)
    }
    fn cls_req8(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq8)
    }
    fn dec_req15(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq15)
    }
    fn dec_req16(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq16)
    }
    fn dec_req19(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq19)
    }
    fn dec_req24(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq24)
    }
    fn dec_req26(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq26)
    }
    fn dec_req27(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::DecReq27)
    }
    fn state_req7(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::StateReq7)
    }
    fn bind_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::BindReq1)
    }
    fn bind_req2(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::BindReq2)
    }
    fn bind_req5(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::BindReq5)
    }

    fn wire_req19(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::WireReq19)
    }

    fn state_req5(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::StateReq5)
    }

    fn rel_req3(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::RelReq3)
    }

    fn throws_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ThrowsReq1)
    }
    fn wire_req2(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::WireReq2)
    }
    fn cls_req10(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq10)
    }
    fn cls_req11(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq11)
    }
    fn cls_req12(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq12)
    }
    fn type_req17(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq17)
    }
    fn state_req4(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::StateReq4)
    }
    fn type_req21(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::TypeReq21)
    }
    fn union_req1(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::UnionReq1)
    }
    fn union_req2(&self, v: &ParseError) -> Result<bool, Error> {
        coded(v, Rule::UnionReq2)
    }
}

pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Analyzer))
}
