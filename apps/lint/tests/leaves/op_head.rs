use super::*;

impl OpHeadCases for Cases {
    fn ok(&self) -> OpHeadCase {
        const CONTENT: &str = concat!(
            "namespace a {\n",
            "  state s: single<string>;\n",
            "  state l: list<string>;\n",
            "  effect fn put(x: string): effects s.put;\n",
            "  read fn first(): string? reads l;\n",
            "  exception E;\n",
            "  decorator fn quiet(): catches E ignores;\n",
            "  decorator fn doing(...targets: any effect): effects targets;\n",
            "  fn leaf(): throws E;\n",
            "  @quiet\n",
            "  @doing(put)\n",
            "  fn f(x: string): string? reads first effects s.put {\n",
            "    leaf();\n",
            "    s.put(x);\n",
            "    return first();\n",
            "  }\n",
            "}\n",
        );
        let program = program(CONTENT);
        OpHeadCase {
            unit: op(&program, "a.f"),
            found: Lint.cycles(&program).expect("cycles"),
            program,
            then: then(|got: &Got<Head>| {
                let material = value(got);
                assert_eq!(material.unit.name, "a.f");
                assert_eq!(material.namespace, "a");
                assert!(!material.partial);
                assert!(material.inferring);
                let direct = DirectUse {
                    state: "a.s".to_string(),
                    shape: StateShape::Single,
                    operation: Operation::Put,
                };
                assert_eq!(material.direct, vec![direct]);
                assert_eq!(material.reads, vec!["a.l"]);
                assert_eq!(material.applied.len(), 2, "{:?}", material.applied);
                let quiet = &material.applied[0];
                assert_eq!(quiet.span.start, head(CONTENT, "@quiet"));
                assert_eq!(quiet.text, "@quiet");
                assert_eq!(quiet.decorator, "a.quiet");
                assert!(quiet.effects.is_empty() && quiet.halts.is_empty());
                assert!(quiet.reads.is_empty() && quiet.unreachable.is_empty());
                let caught = CaughtException {
                    mode: CatchMode::Ignores,
                    exception: "a.E".to_string(),
                };
                assert_eq!(quiet.catches, vec![caught]);
                assert!(quiet.ignoring);
                assert!(!quiet.trailing && !quiet.quiet);
                let doing = &material.applied[1];
                assert_eq!(doing.decorator, "a.doing");
                let owners: Vec<&str> = doing
                    .effects
                    .iter()
                    .map(|effect| effect.namespace.as_str())
                    .collect();
                assert_eq!(owners, ["a"]);
                assert!(doing.catches.is_empty() && !doing.ignoring);
            }),
        }
    }
}

/// いちばん外のブロックの、文の種類。
pub(super) fn statements(body: &Body) -> Vec<StatementKind> {
    assert_eq!(body.blocks.len(), 1, "{:?}", body.blocks);
    assert_eq!(body.blocks[0].kind, BlockKind::Outer);
    let statements = body.blocks[0].statements.iter();
    statements.map(|each| each.kind.clone()).collect()
}

impl OpBodyCases for Cases {
    fn ok(&self) -> OpBodyCase {
        const CONTENT: &str = concat!(
            "namespace a {\n",
            "  fn leaf(): string;\n",
            "  fn take(x: string);\n",
            "  fn f(p: string): string {\n",
            "    val x = leaf();\n",
            "    take(p);\n",
            "    return x;\n",
            "  }\n",
            "}\n",
        );
        let program = program(CONTENT);
        OpBodyCase {
            unit: op(&program, "a.f"),
            program,
            then: then(|got: &Got<Body>| {
                let body = value(got);
                assert_eq!(body.unit, UnitKind::Op);
                assert_eq!(body.name, "a.f");
                assert_eq!(body.span.start, head(CONTENT, "fn f"));
                assert!(body.valued && !body.extern_);
                let kinds = [
                    StatementKind::Val,
                    StatementKind::Call,
                    StatementKind::Return,
                ];
                assert_eq!(statements(body), kinds);
                assert_eq!(body.declared.len(), 1, "{:?}", body.declared);
                assert_eq!(body.declared[0].name, "x");
                assert_eq!(body.declared[0].kind, NameKind::Val);
                assert_eq!(body.declared[0].shadows, None);
                assert_eq!(body.vals.len(), 1, "{:?}", body.vals);
                assert_eq!(body.vals[0].name, "x");
                assert!(!body.vals[0].empty && body.vals[0].read);
                assert!(body.entries.is_empty() && body.early_reads.is_empty());
                assert_eq!(body.calls.len(), 2, "{:?}", body.calls);
                assert!(body.calls.iter().all(|call| !call.foreign));
                assert!(body.arm_throws.is_empty());
                assert_eq!(body.nesting, 0);
            }),
        }
    }
}

impl ExceptionBodyCases for Cases {
    fn ok(&self) -> ExceptionBodyCase {
        let program = program(concat!(
            "namespace a {\n",
            "  model Body { note: string; }\n",
            "  exception Early(note: string): Body {\n",
            "    return { note: note };\n",
            "  }\n",
            "}\n",
        ));
        ExceptionBodyCase {
            unit: exception(&program, "a.Early"),
            program,
            then: then(|got: &Got<Body>| {
                let body = value(got);
                assert_eq!(body.unit, UnitKind::Exception);
                assert_eq!(body.name, "a.Early");
                assert!(body.valued);
                assert_eq!(statements(body), [StatementKind::Return]);
            }),
        }
    }
}

impl DecoratorBodyCases for Cases {
    fn ok(&self) -> DecoratorBodyCase {
        let program = program(concat!(
            "namespace a {\n",
            "  fn note();\n",
            "  decorator fn around(next: fn) {\n",
            "    note();\n",
            "    next();\n",
            "  }\n",
            "}\n",
        ));
        DecoratorBodyCase {
            unit: decorator(&program, "a.around"),
            program,
            then: then(|got: &Got<Body>| {
                let body = value(got);
                assert_eq!(body.unit, UnitKind::Decorator);
                assert_eq!(body.name, "a.around");
                assert!(!body.valued);
                assert_eq!(statements(body), [StatementKind::Call, StatementKind::Call]);
                assert_eq!(body.calls.len(), 1, "{:?}", body.calls);
            }),
        }
    }
}

impl CyclesCases for Cases {
    fn ok(&self) -> CyclesCase {
        CyclesCase {
            program: program(concat!(
                "namespace a {\n",
                "  fn leaf();\n",
                "  fn first() {\n",
                "    second();\n",
                "  }\n",
                "  fn second() {\n",
                "    first();\n",
                "    leaf();\n",
                "  }\n",
                "  fn alone() {\n",
                "    alone();\n",
                "  }\n",
                "}\n",
            )),
            then: then(|got: &Got<Vec<Cycle>>| {
                let mut found: Vec<Vec<String>> =
                    value(got).iter().map(|cycle| cycle.ops.clone()).collect();
                found.sort();
                assert_eq!(found, [vec!["a.alone"], vec!["a.first", "a.second"]]);
            }),
        }
    }
}

impl CaughtMatchesCases for Cases {
    fn ok(&self) -> CaughtMatchesCase {
        let program = program(CAUGHT);
        CaughtMatchesCase {
            unit: op(&program, "a.f"),
            program,
            then: then(|got: &Got<Vec<CaughtMatch>>| {
                let found = value(got);
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].classify, "a.Failure");
                assert_eq!(found[0].unclassified, ["a.Broken"]);
            }),
        }
    }
}

impl DisjointsCases for Cases {
    fn ok(&self) -> DisjointsCase {
        let program = program(DISJOINT);
        DisjointsCase {
            unit: op(&program, "a.f"),
            program,
            then: then(|got: &Got<Vec<Disjointed>>| {
                let found = value(got);
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].span.start, head(DISJOINT, "disjoint {"));
                assert_eq!(found[0].loop_, None);
                let arms = &found[0].arms;
                assert_eq!(arms.len(), 2, "{arms:?}");
                assert!(arms[0].throwing && !arms[0].effectful);
                assert!(arms[0].written.is_empty());
                assert!(!arms[1].throwing && arms[1].effectful);
                assert_eq!(arms[1].written.len(), 1, "{:?}", arms[1].written);
                assert_eq!(arms[1].written[0].state, "a.orders");
                assert!(arms[1].written[0].listed);
                assert_eq!(arms[1].written[0].writes.len(), 1);
                assert!(arms[1].written[0].writes[0].row.is_some());
            }),
        }
    }
}

// ---- 段の葉 ----

/// 段 `declared` の、宣言一つの判定。
pub(super) const DECLARED: &[&str] = &[
    "validNaming",
    "validExported",
    "validExportedArguments",
    "validRepeats",
    "validCarriedCalls",
];

/// 段 `classified` の、分類一つの判定。
pub(super) const CLASSIFIED: &[&str] = &["validCaseNames", "validCaseCount", "validBareCases"];

/// 段 `decorated` の、デコレータ一つの判定。
pub(super) const DECORATED: &[&str] = &[
    "validNetThrows",
    "validNoReturn",
    "validBodyClauses",
    "validHint",
    "validDecoratorThrowsOnce",
    "validDecoratorRelationKind",
];

/// 段 `stated` の、効果一つの判定。
pub(super) const STATED_EFFECT: &[&str] = &[
    "validTargetOperation",
    "validRowForm",
    "validEffectThrowsOnce",
];

impl CallHeadsCases for Cases {
    fn ok(&self) -> CallHeadsCase {
        const CONTENT: &str = concat!(
            "namespace a {\n",
            "  exception E;\n",
            "  exception F;\n",
            "  decorator fn quiet(): catches E ignores;\n",
            "  decorator noted for op, call;\n",
            "  @quiet\n",
            "  export fn leaf(): throws E, F;\n",
            "}\n",
            "namespace b {\n",
            "  decorator fn calm(): catches a.F recovers;\n",
            "  fn f() {\n",
            "    a.leaf();\n",
            "    @a.noted @calm a.leaf();\n",
            "  }\n",
            "}\n",
        );
        let program = program(CONTENT);
        CallHeadsCase {
            unit: op(&program, "b.f"),
            found: Lint.cycles(&program).expect("cycles"),
            program,
            then: then(|got: &Got<Vec<Head>>| {
                let heads = value(got);
                assert_eq!(heads.len(), 1, "{heads:?}");
                let called = &heads[0];
                assert_eq!(called.unit.name, "a.leaf");
                assert_eq!(called.unit.own.exceptions, ["a.F"]);
                assert_eq!(called.caller.as_deref(), Some("b.f"));
                assert_eq!(called.namespace, "b");
                assert!(!called.partial && !called.inferring);
                assert!(called.direct.is_empty() && called.reads.is_empty());
                assert_eq!(called.applied.len(), 1, "{:?}", called.applied);
                assert_eq!(called.applied[0].decorator, "b.calm");
                assert_eq!(called.applied[0].span.start, head(CONTENT, "@calm"));
            }),
        }
    }
}
