use super::*;

impl LeafCases for Cases {
    fn valid_scope(&self) -> &dyn ValidScopeCases {
        self
    }
    fn valid_head(&self) -> &dyn ValidHeadCases {
        self
    }
    fn valid_body(&self) -> &dyn ValidBodyCases {
        self
    }
    fn scoped(&self) -> &dyn ScopedCases {
        self
    }
    fn headed(&self) -> &dyn HeadedCases {
        self
    }
    fn wired(&self) -> &dyn WiredCases {
        self
    }
    fn mistakes(&self) -> &dyn MistakesCases {
        self
    }
    fn trees_of(&self) -> &dyn TreesOfCases {
        self
    }
    fn outlined(&self) -> &dyn OutlinedCases {
        self
    }
    fn indexed(&self) -> &dyn IndexedCases {
        self
    }
    fn foreign_files(&self) -> &dyn ForeignFilesCases {
        self
    }
    fn joined(&self) -> &dyn JoinedCases {
        self
    }
    fn valid_visible(&self) -> &dyn ValidVisibleCases {
        self
    }
    fn kept(&self) -> &dyn KeptCases {
        self
    }
    fn unreadable(&self) -> &dyn UnreadableCases {
        self
    }
    fn valid_unique(&self) -> &dyn ValidUniqueCases {
        self
    }
    fn valid_vocabulary_unique(&self) -> &dyn ValidVocabularyUniqueCases {
        self
    }
    fn valid_core_names(&self) -> &dyn ValidCoreNamesCases {
        self
    }
    fn valid_blocks(&self) -> &dyn ValidBlocksCases {
        self
    }
    fn valid_similar(&self) -> &dyn ValidSimilarCases {
        self
    }
    fn valid_members(&self) -> &dyn ValidMembersCases {
        self
    }
    fn valid_found(&self) -> &dyn ValidFoundCases {
        self
    }
    fn valid_unambiguous(&self) -> &dyn ValidUnambiguousCases {
        self
    }
    fn valid_accepted(&self) -> &dyn ValidAcceptedCases {
        self
    }
    fn valid_reached(&self) -> &dyn ValidReachedCases {
        self
    }
    fn resolved(&self) -> &dyn ResolvedCases {
        self
    }
    fn valid_scalar_bases(&self) -> &dyn ValidScalarBasesCases {
        self
    }
    fn valid_model_bases(&self) -> &dyn ValidModelBasesCases {
        self
    }
    fn valid_index_keys(&self) -> &dyn ValidIndexKeysCases {
        self
    }
    fn valid_added_fields(&self) -> &dyn ValidAddedFieldsCases {
        self
    }
    fn valid_known_types(&self) -> &dyn ValidKnownTypesCases {
        self
    }
    fn valid_inspectable_types(&self) -> &dyn ValidInspectableTypesCases {
        self
    }
    fn valid_override_types(&self) -> &dyn ValidOverrideTypesCases {
        self
    }
    fn valid_exception_shapes(&self) -> &dyn ValidExceptionShapesCases {
        self
    }
    fn valid_transitions(&self) -> &dyn ValidTransitionsCases {
        self
    }
    fn valid_rows(&self) -> &dyn ValidRowsCases {
        self
    }
    fn valid_binds(&self) -> &dyn ValidBindsCases {
        self
    }
    fn valid_op_clauses(&self) -> &dyn ValidOpClausesCases {
        self
    }
    fn valid_never_ops(&self) -> &dyn ValidNeverOpsCases {
        self
    }
    fn valid_relations(&self) -> &dyn ValidRelationsCases {
        self
    }
    fn valid_results(&self) -> &dyn ValidResultsCases {
        self
    }
    fn valid_classify_subjects(&self) -> &dyn ValidClassifySubjectsCases {
        self
    }
    fn valid_op_subjects(&self) -> &dyn ValidOpSubjectsCases {
        self
    }
    fn valid_case_subjects(&self) -> &dyn ValidCaseSubjectsCases {
        self
    }
    fn viewed(&self) -> &dyn ViewedCases {
        self
    }
    fn entries(&self) -> &dyn EntriesCases {
        self
    }
    fn subset(&self) -> &dyn SubsetCases {
        self
    }
    fn valid_case_types(&self) -> &dyn ValidCaseTypesCases {
        self
    }
    fn valid_narrowed_types(&self) -> &dyn ValidNarrowedTypesCases {
        self
    }
    fn valid_placed_values(&self) -> &dyn ValidPlacedValuesCases {
        self
    }
    fn valid_application_targets(&self) -> &dyn ValidApplicationTargetsCases {
        self
    }
    fn valid_application_arguments(&self) -> &dyn ValidApplicationArgumentsCases {
        self
    }
    fn valid_applied_names(&self) -> &dyn ValidAppliedNamesCases {
        self
    }
    fn valid_comment_tags(&self) -> &dyn ValidCommentTagsCases {
        self
    }
    fn valid_exception_cases(&self) -> &dyn ValidExceptionCasesCases {
        self
    }
    fn valid_decorator_decls(&self) -> &dyn ValidDecoratorDeclsCases {
        self
    }
    fn valid_applied_values(&self) -> &dyn ValidAppliedValuesCases {
        self
    }
    fn valid_remainder_cases(&self) -> &dyn ValidRemainderCasesCases {
        self
    }
    fn valid_finite_decls(&self) -> &dyn ValidFiniteDeclsCases {
        self
    }
    fn valid_narrowed_cycles(&self) -> &dyn ValidNarrowedCyclesCases {
        self
    }
    fn valid_disjoint_cases(&self) -> &dyn ValidDisjointCasesCases {
        self
    }
    fn valid_override_shapes(&self) -> &dyn ValidOverrideShapesCases {
        self
    }
    fn valid_union_members(&self) -> &dyn ValidUnionMembersCases {
        self
    }
    fn distinct_literal_arms(&self) -> &dyn DistinctLiteralArmsCases {
        self
    }
    fn built(&self) -> &dyn BuiltCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Analyzer, &Cases);
}
