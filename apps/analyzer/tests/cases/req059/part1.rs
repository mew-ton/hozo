use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "`decorator fn`: `name`、`span`（説明のコメントは、入らない）、`fn`、`targets`、`params`、核の印、節の並び。`decorators` は、空で、`project`、`alias` は、持たない",
            || {
                let decorator = "@repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts stop reads counter effects step implicit calls hook {\n  next();\n}";
                let content = format!(
                    "namespace a {{\n  exception Offline;\n  exception Gone;\n  state counter: single<int>;\n  effect fn step(): effects counter.put;\n  effect fn stop(): effects counter.put;\n  implicit fn hook(): void;\n  /** 説明 */\n  {decorator}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    decorators(&got, "a"),
                    [&Decorator {
                        name: "a.audited".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, decorator),
                        project: None,
                        exported: true,
                        params: vec![
                            Param {
                                name: "label".to_string(),
                                type_: typed(vec![core_type(CoreName::String)]),
                                optional: true,
                                rest: false,
                            },
                            Param {
                                name: "more".to_string(),
                                type_: typed(vec![core_type(CoreName::String), core_type(CoreName::Int)]),
                                optional: false,
                                rest: true,
                            },
                        ],
                        fn_: true,
                        targets: vec![DecoratorTarget::Op],
                        case_targets: vec![],
                        entry: false,
                        hint: false,
                        repeatable: true,
                        fakeable: false,
                        deprecated: None,
                        throws: vec![],
                        outer_throws: vec![ThrowsClause { exceptions: vec!["a.Offline".to_string()], relations: vec![] }],
                        catches: vec![CatchesClause {
                            exceptions: vec!["a.Gone".to_string()],
                            mode: CatchMode::Halts,
                            halts: Some("a.stop".to_string()),
                        }],
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.counter".to_string() })],
                        effects: vec![named_effect("a.step")],
                        implicit_calls: vec![Callee::Op(OpCallee { op: "a.hook".to_string() })],
                        body: decorators(&got, "a")[0].body.clone(),
                        alias: None,
                    }]
                );
            },
        );
    t.case(
            "`span` は、最初のデコレータ、核の印、`export`、`implicit`、`decorator` のうち、最初の字句から、`;` まで。核の印と `exported` は、書いたとおり",
            || {
                let decorated = "@tag()\n@entry\ndecorator fn a();";
                let marked = "@hint\n@fakeable\ndecorator b for model;";
                let exported = "export decorator c for model;";
                let plain = "decorator d = tag();";
                let implicit = "implicit decorator fn e();";
                let content = format!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n{decorated}\n/** 説明 */\n{marked}\n/** 説明 */\n{exported}\n/** 説明 */\n{plain}\n/** 説明 */\n{implicit}\n"
                );
                let got = ir(&content);
                let found: Vec<(Span, bool, [bool; 4])> = decorators(&got, "")
                    .iter()
                    .skip(1)
                    .map(|each| {
                        (
                            each.span.clone(),
                            each.exported,
                            [each.entry, each.hint, each.repeatable, each.fakeable],
                        )
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (span_of(PATH, &content, decorated), false, [true, false, false, false]),
                        (span_of(PATH, &content, marked), false, [false, true, false, true]),
                        (span_of(PATH, &content, exported), true, [false; 4]),
                        (span_of(PATH, &content, plain), false, [false; 4]),
                        (span_of(PATH, &content, implicit), false, [false; 4]),
                    ]
                );
            },
        );
    t.case(
            "`targets` と `caseTargets`: `for` の後ろを、書いた順に。`read fn` は `read`、`effect fn` は `effect`、`case` は `case` で、絞りを `caseTargets` に",
            || {
                let got = ir("namespace a {\n  model M { }\n  classify K of M { A; B; }\n  state rows: list<M>;\n  classify S of rows { Empty; Full; }\n  decorator one for op, field, state, exception, scalar, model, union, effect, read, param, classify, decorator, ambient, call;\n  decorator two for read fn, case of K, effect fn, case, case of any, case of never, case of M, case of M[], case of Nope, case of a.K, case of K[], case of S;\n}\n");
                let found = decorators(&got, "a");
                assert!(!found[0].fn_);
                assert_eq!(
                    found[0].targets,
                    [
                        DecoratorTarget::Op,
                        DecoratorTarget::Field,
                        DecoratorTarget::State,
                        DecoratorTarget::Exception,
                        DecoratorTarget::Scalar,
                        DecoratorTarget::Model,
                        DecoratorTarget::Union,
                        DecoratorTarget::Effect,
                        DecoratorTarget::Read,
                        DecoratorTarget::Param,
                        DecoratorTarget::Classify,
                        DecoratorTarget::Decorator,
                        DecoratorTarget::Ambient,
                        DecoratorTarget::Call,
                    ]
                );
                assert!(found[0].case_targets.is_empty());
                let case = DecoratorTarget::Case;
                assert_eq!(
                    found[1].targets,
                    [
                        DecoratorTarget::Read,
                        case.clone(),
                        DecoratorTarget::Effect,
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case,
                    ]
                );
                assert_eq!(
                    found[1].case_targets,
                    [
                        by_classify("a.K"),
                        CaseKind { classify: None, subject: None },
                        CaseKind { classify: None, subject: None },
                        by_subject(Type::Never(NeverType {})),
                        by_subject(ref_type("a.M")),
                        by_subject(array_type(ref_type("a.M"))),
                        by_subject(ref_type(MISSING_TYPE)),
                        by_classify("a.K"),
                        by_subject(array_type(ref_type(MISSING_TYPE))),
                        by_classify("a.S"),
                    ]
                );
            },
        );
    t.case(
            "引数の `any` の型: `of` は、`any` の後ろの語。`on` は、`状態.操作`。`case` は、ケースの絞り。`optional` は、末尾の `?`",
            || {
                let got = ir("namespace a {\n  model M { }\n  classify K of M { A; B; }\n  state rows: list<M>;\n  exception Gone;\n  classify Failure of any exception { Soft: any exception as Gone; }\n  decorator fn d(a: any exception, b: any effect?, c: any state, d: any op, e: any model, f: any variant, g: any effect on rows.put, h: any effect on nope.post?, n: any effect on M.delete, o: any state on rows.put, i: any case, j: any case of K?, k: any case of never, l: any case of M, p: any case of Failure, ...m: any op);\n}\n");
                let found = decorators(&got, "a");
                let any = |of: AnyOf| ParamType::Any(AnyParam { of, on: None, case: None, ambient: None });
                let on = |state: &str, operation: Operation| {
                    ParamType::Any(AnyParam {
                        of: AnyOf::Effect,
                        on: Some(EffectOn { state: state.to_string(), operation }),
                        case: None,
                        ambient: None,
                    })
                };
                let case = |case: CaseKind| ParamType::Any(AnyParam { of: AnyOf::Case, on: None, case: Some(case), ambient: None });
                let params: Vec<(&str, ParamType, bool, bool)> = found[0]
                    .params
                    .iter()
                    .map(|param| (param.name.as_str(), param.type_.clone(), param.optional, param.rest))
                    .collect();
                assert_eq!(
                    params,
                    [
                        ("a", any(AnyOf::Exception), false, false),
                        ("b", any(AnyOf::Effect), true, false),
                        ("c", any(AnyOf::State), false, false),
                        ("d", any(AnyOf::Op), false, false),
                        ("e", any(AnyOf::Model), false, false),
                        ("f", any(AnyOf::Variant), false, false),
                        ("g", on("a.rows", Operation::Put), false, false),
                        ("h", on(MISSING_STATE, Operation::Post), true, false),
                        ("n", on(MISSING_STATE, Operation::Delete), false, false),
                        ("o", any(AnyOf::State), false, false),
                        ("i", case(CaseKind { classify: None, subject: None }), false, false),
                        ("j", case(by_classify("a.K")), true, false),
                        ("k", case(by_subject(Type::Never(NeverType {}))), false, false),
                        ("l", case(by_subject(ref_type("a.M"))), false, false),
                        ("p", case(by_classify("a.Failure")), false, false),
                        ("m", any(AnyOf::Op), false, true),
                    ]
                );
            },
        );
    t.case(
            "引数の、ほかの型: `types` は、`|` で並べた型。`OptionalType` になる型は、中の型で、`optional` が真。名前だけの union は、その union。指す先のない名前は、代わり",
            || {
                let got = ir("namespace a {\n  model M { }\n  exception E;\n  union Names { E; }\n  state rows: list<M>;\n  decorator fn d(a: int | float, b: M[]?, c: nullable<M> | string, d: Names, e: Nope, f: rows, g: \"x\" | \"y\");\n  decorator fn e(...rest: nullable<M>);\n}\n");
                let found = decorators(&got, "a");
                let params: Vec<(ParamType, bool)> =
                    found[0].params.iter().map(|param| (param.type_.clone(), param.optional)).collect();
                assert_eq!(
                    params,
                    [
                        (typed(vec![core_type(CoreName::Int), core_type(CoreName::Float)]), false),
                        (typed(vec![array_type(ref_type("a.M"))]), true),
                        (typed(vec![ref_type("a.M"), core_type(CoreName::String)]), true),
                        (typed(vec![ref_type("a.Names")]), false),
                        (typed(vec![ref_type(MISSING_TYPE)]), false),
                        (typed(vec![ref_type(MISSING_TYPE)]), false),
                        (typed(vec![string_literal("x"), string_literal("y")]), false),
                    ]
                );
                let rest = &found[1].params[0];
                assert_eq!((rest.type_.clone(), rest.optional, rest.rest), (typed(vec![ref_type("a.M")]), false, true));
            },
        );
    t.case(
            "節: `throws` と `outer throws` は、節ごとに。`catches` の `mode` と `halts`。`reads` と `implicit calls` は、最初の一つだけ。指す先のない名前は、代わり",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  union Both { F; E; }\n  state rows: list<string>;\n  read fn all(): string[] reads rows;\n  effect fn add(): effects rows.post;\n  implicit fn hook(): void;\n  decorator fn d():\n    throws E prevents effects\n    outer throws Both keeps effects\n    throws Nope\n    outer throws F\n    catches E recovers\n    catches F, Nope ignores\n    catches Both halts add\n    catches E halts Nope\n    catches E halts rows\n    reads all, rows, all, Nope\n    reads rows\n    effects add, rows.put, Nope, add\n    implicit calls hook, Nope, hook, all;\n  decorator tagged for model: implicit calls hook, all;\n}\n");
                let found = decorators(&got, "a");
                let d = found[0];
                let clause = |exceptions: &[&str], relations: &[RelationKind]| ThrowsClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    relations: relations.iter().map(|kind| Relation { kind: kind.clone() }).collect(),
                };
                let catches = |exceptions: &[&str], mode: CatchMode, halts: Option<&str>| CatchesClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    mode,
                    halts: halts.map(str::to_string),
                };
                assert_eq!(d.throws, [clause(&["a.E"], &[RelationKind::Prevents]), clause(&[MISSING_EXCEPTION], &[])]);
                assert_eq!(d.outer_throws, [clause(&["a.F", "a.E"], &[RelationKind::Keeps]), clause(&["a.F"], &[])]);
                assert_eq!(
                    d.catches,
                    [
                        catches(&["a.E"], CatchMode::Recovers, None),
                        catches(&["a.F", MISSING_EXCEPTION], CatchMode::Ignores, None),
                        catches(&["a.F", "a.E"], CatchMode::Halts, Some("a.add")),
                        catches(&["a.E"], CatchMode::Halts, Some(MISSING_EFFECT)),
                        catches(&["a.E"], CatchMode::Halts, Some(MISSING_EFFECT)),
                    ]
                );
                let rows = ReadRef::Direct(DirectRead { state: "a.rows".to_string() });
                assert_eq!(d.reads, [named_read("a.all"), rows, named_read(MISSING_READ)]);
                assert_eq!(
                    d.effects,
                    [
                        named_effect("a.add"),
                        direct_effect("a.rows", Operation::Put),
                        named_effect(MISSING_EFFECT),
                        named_effect("a.add"),
                    ]
                );
                assert_eq!(
                    d.implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Read(ReadCallee { read: "a.all".to_string() }),
                    ]
                );
                assert_eq!(
                    found[1].implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                        Callee::Read(ReadCallee { read: "a.all".to_string() }),
                    ]
                );
            },
        );
}
