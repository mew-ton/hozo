use super::*;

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

    fn valid_applied_names(
        &self,
        calls: &dyn ValidAppliedNamesCalls,
        names: &Names,
    ) -> Result<Vec<ParseError>, Error> {
        built::valid_applied_names(calls, names)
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
pub(super) fn coded(error: &ParseError, rule: Rule) -> Result<bool, Error> {
    Ok(error.code == rule.name())
}
