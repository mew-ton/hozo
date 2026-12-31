use super::*;

/// 段 `signed` の、op 一つの判定。
pub(super) const SIGNED: &[&str] = &[
    "validCarriedEffects",
    "validCarriedReads",
    "validEffectOperations",
    "validDeclaredEffects",
    "validDeclaredReads",
    "validThrowsOnce",
    "validRelationHolder",
    "validRelationKind",
    "validIgnores",
    "validRecovery",
    "validCatches",
    "validSingleCatch",
    "validDecoratorReach",
    "validNeverWrap",
    "validValueWrap",
];

/// 段 `signed` の、呼び出しの頭一つの判定。
pub(super) const CALLED: &[&str] = &[
    "validCarriedEffects",
    "validCarriedReads",
    "validIgnores",
    "validRecovery",
    "validCatches",
    "validSingleCatch",
    "validDecoratorReach",
    "validNeverWrap",
    "validValueWrap",
];

/// 段 `wired` の、op 一つの判定。
pub(super) const WIRED_OP: &[&str] = &[
    "validReturns",
    "validValNames",
    "validValCount",
    "validAcyclic",
    "validValsRead",
    "validNeverPlace",
    "validAssignedReads",
    "validAssignTargets",
    "validEmptyVals",
    "validReturnBlocks",
    "validCollectTargets",
    "validNesting",
    "validExternCalls",
    "validExportedCalls",
    "validOwnCalls",
    "validOperations",
    "validListWrites",
];

/// 段 `wired` の、例外一つの判定。
pub(super) const WIRED_EXCEPTION: &[&str] = &[
    "validReturns",
    "validValNames",
    "validValsRead",
    "validAssignedReads",
    "validAssignTargets",
    "validEmptyVals",
    "validReturnBlocks",
    "validExceptionBody",
    "validExceptionMatches",
];

/// 段 `wired` の、本体を持つ `decorator fn` 一つの判定。
pub(super) const WIRED_DECORATOR: &[&str] = &[
    "validReturns",
    "validValNames",
    "validValsRead",
    "validNeverPlace",
    "validAssignedReads",
    "validAssignTargets",
    "validEmptyVals",
    "validReturnBlocks",
    "validCollectTargets",
    "validNesting",
    "validExportedCalls",
    "validOwnCalls",
    "validOperations",
    "validListWrites",
];

/// 段 `branched` の、op 一つの判定。
pub(super) const BRANCHED: &[&str] = &[
    "validCaughtCases",
    "validDisjointThrows",
    "validDisjointReads",
    "validDisjointRows",
];

impl DeclaredCases for Cases {
    fn ok(&self) -> DeclaredCase {
        let (told, ops) = answering();
        DeclaredCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  fn f();\n",
                "}\n",
                "namespace b {\n",
                "  fn g();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(
                    answered(value(got)),
                    [DECLARED, DECLARED, DECLARED].concat()
                );
                let asked = told.valid_naming.calls();
                let units: Vec<&str> = asked.iter().map(|(_, unit)| name_of(unit)).collect();
                assert_eq!(units, ["a.M", "a.f", "b.g"]);
            }),
        }
    }
}

impl ClassifiedCases for Cases {
    fn ok(&self) -> ClassifiedCase {
        let (told, ops) = answering();
        ClassifiedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  classify K of M { One; }\n",
                "  classify L of M { Two; }\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [CLASSIFIED, CLASSIFIED].concat());
                let asked = told.valid_case_names.calls();
                let units: Vec<&str> = asked.iter().map(|(unit,)| unit.name.as_str()).collect();
                assert_eq!(units, ["a.K", "a.L"]);
            }),
        }
    }
}

impl DecoratedCases for Cases {
    fn ok(&self) -> DecoratedCase {
        let (told, ops) = answering();
        DecoratedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  fn f();\n",
                "  decorator fn d();\n",
                "  decorator fn e();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [DECORATED, DECORATED].concat());
                let asked = told.valid_net_throws.calls();
                let units: Vec<&str> = asked.iter().map(|(unit,)| unit.name.as_str()).collect();
                assert_eq!(units, ["a.d", "a.e"]);
            }),
        }
    }
}

impl StatedCases for Cases {
    fn ok(&self) -> StatedCase {
        let (told, ops) = answering();
        StatedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  state s: single<string>;\n",
                "  bind s to a.*;\n",
                "  effect fn put(x: string): effects s.put;\n",
                "  state l: list<string>;\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                let want = [
                    &["validElement"],
                    STATED_EFFECT,
                    &["validElement"],
                    &["validBindShape"],
                ];
                assert_eq!(answered(value(got)), want.concat());
                let asked = told.valid_element.calls();
                let states: Vec<&str> = asked.iter().map(|(unit,)| unit.name.as_str()).collect();
                assert_eq!(states, ["a.s", "a.l"]);
                let asked = told.valid_row_form.calls();
                let effects: Vec<&str> = asked.iter().map(|(_, unit)| unit.name.as_str()).collect();
                assert_eq!(effects, ["a.put"]);
                let asked = told.valid_bind_shape.calls();
                let binds: Vec<&str> = asked.iter().map(|(_, unit)| unit.state.as_str()).collect();
                assert_eq!(binds, ["a.s"]);
            }),
        }
    }
}

impl SignedCases for Cases {
    fn ok(&self) -> SignedCase {
        let (told, ops) = answering();
        SignedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  decorator fn wrap();\n",
                "  fn f();\n",
                "  fn g() {\n",
                "    f();\n",
                "    @wrap f();\n",
                "  }\n",
                "  fn h();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                let want = [SIGNED, SIGNED, CALLED, SIGNED].concat();
                assert_eq!(answered(value(got)), want);
                let asked = told.valid_ignores.calls();
                let units: Vec<String> = asked
                    .iter()
                    .map(|(head,)| format!("{}<{:?}", head.unit.name, head.caller))
                    .collect();
                assert_eq!(
                    units,
                    ["a.f<None", "a.g<None", "a.f<Some(\"a.g\")", "a.h<None"]
                );
            }),
        }
    }
}

impl WiredCases for Cases {
    fn ok(&self) -> WiredCase {
        let (told, ops) = answering();
        WiredCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model Body { note: string; }\n",
                "  fn f();\n",
                "  exception Plain(note: string): Body {\n",
                "    return { note: note };\n",
                "  }\n",
                "  decorator fn bare();\n",
                "  decorator fn around(next: fn) {\n",
                "    next();\n",
                "  }\n",
                "  exception Bodiless;\n",
                "}\n",
            )),
            limits: Limits {
                max_bindings: 5,
                max_nesting: 3,
            },
            then: then(move |got: &Got<Vec<LintError>>| {
                let want = [WIRED_OP, WIRED_EXCEPTION, WIRED_DECORATOR, WIRED_EXCEPTION];
                assert_eq!(answered(value(got)), want.concat());
                let asked = told.valid_returns.calls();
                let units: Vec<&str> = asked.iter().map(|(body,)| body.name.as_str()).collect();
                assert_eq!(units, ["a.f", "a.Plain", "a.around", "a.Bodiless"]);
                let limits = Limits {
                    max_bindings: 5,
                    max_nesting: 3,
                };
                let counted = told.valid_val_count.calls();
                assert!(counted.iter().all(|(_, given)| *given == limits));
                let nested = told.valid_nesting.calls();
                assert!(nested.iter().all(|(_, given)| *given == limits));
            }),
        }
    }
}

impl BranchedCases for Cases {
    fn ok(&self) -> BranchedCase {
        let (told, ops) = answering();
        BranchedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  fn f();\n",
                "  fn g();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [BRANCHED, BRANCHED].concat());
                let asked = told.caught_matches.calls();
                let units: Vec<&str> = asked.iter().map(|(_, unit)| unit.name.as_str()).collect();
                assert_eq!(units, ["a.f", "a.g"]);
            }),
        }
    }
}

// ---- 段 `targeted` ----
