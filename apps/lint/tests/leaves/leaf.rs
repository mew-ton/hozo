use super::*;

impl LeafCases for Cases {
    fn attachments(&self) -> &dyn AttachmentsCases {
        self
    }
    fn valid_supported(&self) -> &dyn ValidSupportedCases {
        self
    }
    fn valid_interpreted(&self) -> &dyn ValidInterpretedCases {
        self
    }
    fn targeted(&self) -> &dyn TargetedCases {
        self
    }
    fn valid_naming(&self) -> &dyn ValidNamingCases {
        self
    }
    fn valid_exported(&self) -> &dyn ValidExportedCases {
        self
    }
    fn valid_exported_arguments(&self) -> &dyn ValidExportedArgumentsCases {
        self
    }
    fn valid_repeats(&self) -> &dyn ValidRepeatsCases {
        self
    }
    fn valid_carried_calls(&self) -> &dyn ValidCarriedCallsCases {
        self
    }
    fn valid_deprecated(&self) -> &dyn ValidDeprecatedCases {
        self
    }
    fn declared(&self) -> &dyn DeclaredCases {
        self
    }
    fn valid_case_names(&self) -> &dyn ValidCaseNamesCases {
        self
    }
    fn valid_case_count(&self) -> &dyn ValidCaseCountCases {
        self
    }
    fn valid_bare_cases(&self) -> &dyn ValidBareCasesCases {
        self
    }
    fn classified(&self) -> &dyn ClassifiedCases {
        self
    }
    fn valid_net_throws(&self) -> &dyn ValidNetThrowsCases {
        self
    }
    fn valid_no_return(&self) -> &dyn ValidNoReturnCases {
        self
    }
    fn valid_body_clauses(&self) -> &dyn ValidBodyClausesCases {
        self
    }
    fn valid_hint(&self) -> &dyn ValidHintCases {
        self
    }
    fn valid_decorator_throws_once(&self) -> &dyn ValidDecoratorThrowsOnceCases {
        self
    }
    fn valid_decorator_relation_kind(&self) -> &dyn ValidDecoratorRelationKindCases {
        self
    }
    fn decorated(&self) -> &dyn DecoratedCases {
        self
    }
    fn valid_element(&self) -> &dyn ValidElementCases {
        self
    }
    fn valid_target_operation(&self) -> &dyn ValidTargetOperationCases {
        self
    }
    fn valid_row_form(&self) -> &dyn ValidRowFormCases {
        self
    }
    fn valid_effect_throws_once(&self) -> &dyn ValidEffectThrowsOnceCases {
        self
    }
    fn valid_bind_shape(&self) -> &dyn ValidBindShapeCases {
        self
    }
    fn stated(&self) -> &dyn StatedCases {
        self
    }
    fn op_head(&self) -> &dyn OpHeadCases {
        self
    }
    fn call_heads(&self) -> &dyn CallHeadsCases {
        self
    }
    fn valid_carried_effects(&self) -> &dyn ValidCarriedEffectsCases {
        self
    }
    fn valid_carried_reads(&self) -> &dyn ValidCarriedReadsCases {
        self
    }
    fn valid_effect_operations(&self) -> &dyn ValidEffectOperationsCases {
        self
    }
    fn valid_declared_effects(&self) -> &dyn ValidDeclaredEffectsCases {
        self
    }
    fn valid_declared_reads(&self) -> &dyn ValidDeclaredReadsCases {
        self
    }
    fn valid_throws_once(&self) -> &dyn ValidThrowsOnceCases {
        self
    }
    fn valid_relation_holder(&self) -> &dyn ValidRelationHolderCases {
        self
    }
    fn valid_relation_kind(&self) -> &dyn ValidRelationKindCases {
        self
    }
    fn valid_ignores(&self) -> &dyn ValidIgnoresCases {
        self
    }
    fn valid_recovery(&self) -> &dyn ValidRecoveryCases {
        self
    }
    fn valid_catches(&self) -> &dyn ValidCatchesCases {
        self
    }
    fn valid_single_catch(&self) -> &dyn ValidSingleCatchCases {
        self
    }
    fn valid_decorator_reach(&self) -> &dyn ValidDecoratorReachCases {
        self
    }
    fn valid_never_wrap(&self) -> &dyn ValidNeverWrapCases {
        self
    }
    fn valid_value_wrap(&self) -> &dyn ValidValueWrapCases {
        self
    }
    fn signed(&self) -> &dyn SignedCases {
        self
    }
    fn op_body(&self) -> &dyn OpBodyCases {
        self
    }
    fn exception_body(&self) -> &dyn ExceptionBodyCases {
        self
    }
    fn decorator_body(&self) -> &dyn DecoratorBodyCases {
        self
    }
    fn cycles(&self) -> &dyn CyclesCases {
        self
    }
    fn valid_returns(&self) -> &dyn ValidReturnsCases {
        self
    }
    fn valid_val_names(&self) -> &dyn ValidValNamesCases {
        self
    }
    fn valid_val_count(&self) -> &dyn ValidValCountCases {
        self
    }
    fn valid_acyclic(&self) -> &dyn ValidAcyclicCases {
        self
    }
    fn valid_vals_read(&self) -> &dyn ValidValsReadCases {
        self
    }
    fn valid_never_place(&self) -> &dyn ValidNeverPlaceCases {
        self
    }
    fn valid_assigned_reads(&self) -> &dyn ValidAssignedReadsCases {
        self
    }
    fn valid_assign_targets(&self) -> &dyn ValidAssignTargetsCases {
        self
    }
    fn valid_empty_vals(&self) -> &dyn ValidEmptyValsCases {
        self
    }
    fn valid_return_blocks(&self) -> &dyn ValidReturnBlocksCases {
        self
    }
    fn valid_collect_targets(&self) -> &dyn ValidCollectTargetsCases {
        self
    }
    fn valid_exception_body(&self) -> &dyn ValidExceptionBodyCases {
        self
    }
    fn valid_exception_matches(&self) -> &dyn ValidExceptionMatchesCases {
        self
    }
    fn valid_nesting(&self) -> &dyn ValidNestingCases {
        self
    }
    fn valid_extern_calls(&self) -> &dyn ValidExternCallsCases {
        self
    }
    fn valid_exported_calls(&self) -> &dyn ValidExportedCallsCases {
        self
    }
    fn valid_own_calls(&self) -> &dyn ValidOwnCallsCases {
        self
    }
    fn valid_operations(&self) -> &dyn ValidOperationsCases {
        self
    }
    fn valid_list_writes(&self) -> &dyn ValidListWritesCases {
        self
    }
    fn wired(&self) -> &dyn WiredCases {
        self
    }
    fn caught_matches(&self) -> &dyn CaughtMatchesCases {
        self
    }
    fn disjoints(&self) -> &dyn DisjointsCases {
        self
    }
    fn valid_caught_cases(&self) -> &dyn ValidCaughtCasesCases {
        self
    }
    fn valid_disjoint_throws(&self) -> &dyn ValidDisjointThrowsCases {
        self
    }
    fn valid_disjoint_reads(&self) -> &dyn ValidDisjointReadsCases {
        self
    }
    fn valid_disjoint_rows(&self) -> &dyn ValidDisjointRowsCases {
        self
    }
    fn branched(&self) -> &dyn BranchedCases {
        self
    }
    fn reported(&self) -> &dyn ReportedCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Lint, &Cases);
}
