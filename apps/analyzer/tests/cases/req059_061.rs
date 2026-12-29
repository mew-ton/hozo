//! `Requirement.ANALYZER_REQ59` から `Requirement.ANALYZER_REQ61` までのケース。

use super::*;

pub(super) fn analyzer_req59(t: &mut Suite) {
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
                let got = ir("namespace a {\n  model M { }\n  classify K of M { A; B; }\n  state rows: list<M>;\n  classify S of rows { Empty; Full; }\n  decorator one for op, field, state, exception, scalar, model, union, effect, read, param, classify, decorator, ambient;\n  decorator two for read fn, case of K, effect fn, case, case of any, case of never, case of M, case of M[], case of Nope, case of a.K, case of K[], case of S;\n}\n");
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
                let any = |of: AnyOf| ParamType::Any(AnyParam { of, on: None, case: None });
                let on = |state: &str, operation: Operation| {
                    ParamType::Any(AnyParam {
                        of: AnyOf::Effect,
                        on: Some(EffectOn { state: state.to_string(), operation }),
                        case: None,
                    })
                };
                let case = |case: CaseKind| ParamType::Any(AnyParam { of: AnyOf::Case, on: None, case: Some(case) });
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
    t.case(
            "節の名前の、最初の要素が、引数の名前なら、`$param:` の綴り（二つ目から先の要素は、残らない）。残りの引数も、同じ。包む相手を受ける引数と、宣言の名前は、引数に数えない。`implicit calls` は、引数の名前でも、表を引く",
            || {
                let got = ir("namespace a {\n  exception next;\n  state table: list<string>;\n  implicit fn hook(): void;\n  implicit fn write(): void;\n  decorator fn d(next: fn, error: any exception, table: any state, write: any effect, ...more: any exception):\n    throws error, next, more\n    outer throws error\n    catches error halts write\n    catches more recovers\n    reads table, table.rows\n    effects write, table.put\n    implicit calls write, hook {\n    next();\n  }\n  decorator fn e(): throws error reads table;\n}\n");
                let found = decorators(&got, "a");
                let d = found[0];
                assert_eq!(d.throws[0].exceptions, ["$param:error", "a.next", "$param:more"]);
                assert_eq!(d.outer_throws[0].exceptions, ["$param:error"]);
                assert_eq!(d.catches[0].exceptions, ["$param:error"]);
                assert_eq!(d.catches[0].halts.as_deref(), Some("$param:write"));
                assert_eq!(d.catches[1].exceptions, ["$param:more"]);
                let table = ReadRef::Direct(DirectRead { state: "$param:table".to_string() });
                assert_eq!(d.reads, [table]);
                assert_eq!(
                    d.implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.write".to_string() }),
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                    ]
                );
                assert_eq!(d.effects, [named_effect("$param:write"), named_effect("$param:table")]);
                assert_eq!(found[1].throws[0].exceptions, [MISSING_EXCEPTION]);
                assert_eq!(found[1].reads, [ReadRef::Direct(DirectRead { state: "a.table".to_string() })]);
            },
        );
    t.case(
            "名前付きデコレータ: `alias` の `target` は、元のデコレータ。指さなければ、代わり。`args` は、`=` の後ろの適用の、引数の表。ほかの並びは、空で、`fn` は、偽",
            || {
                let got = ir("namespace b { decorator far(name: string) for model; }\nnamespace a {\n  model M { }\n  decorator plain(name: string) for model;\n  decorator one = plain(\"x\");\n  decorator two = b.far(\"y\");\n  decorator three = Nope();\n  decorator four = M();\n}\n");
                let found = decorators(&got, "a");
                let targets: Vec<Option<&str>> = found
                    .iter()
                    .map(|each| each.alias.as_ref().map(|alias| alias.target.as_str()))
                    .collect();
                assert_eq!(
                    targets,
                    [None, Some("a.plain"), Some("b.far"), Some(MISSING_DECORATOR), Some(MISSING_DECORATOR)]
                );
                let one = found[1];
                assert_eq!(
                    one.alias.as_ref().map(|alias| alias.args.clone()),
                    Some(vec![Arg {
                        param: "name".to_string(),
                        value: ArgValue::Literal(LiteralValue {
                            literal: Literal::String(StringLiteral { value: "x".to_string() }),
                        }),
                    }])
                );
                assert!(!one.fn_ && one.params.is_empty() && one.targets.is_empty());
                assert!(one.case_targets.is_empty() && one.throws.is_empty());
            },
        );
    t.case(
            "同じ名前の宣言は、宣言ごとに、一つ。名前の指す宣言は、種類を問わず、先頭に書いたもの。頭に誤りのある宣言は、指さず、入らない",
            || {
                let got = ir("decorator twin for model;\ndecorator twin for state;\nmodel late { }\ndecorator late for model;\ndecorator broken model;\ndecorator a = twin();\ndecorator b = late();\ndecorator c = broken();\n");
                let found = decorators(&got, "");
                let names: Vec<&str> = found.iter().map(|each| each.name.as_str()).collect();
                assert_eq!(names, ["twin", "twin", "late", "a", "b", "c"]);
                assert_eq!(found[0].targets, [DecoratorTarget::Model]);
                assert_eq!(found[1].targets, [DecoratorTarget::State]);
                let targets: Vec<Option<&str>> = found[3..]
                    .iter()
                    .map(|each| each.alias.as_ref().map(|alias| alias.target.as_str()))
                    .collect();
                assert_eq!(targets, [Some("twin"), Some(MISSING_DECORATOR), Some(MISSING_DECORATOR)]);
            },
        );
    t.case(
        "IR の並びは、ほかの種類の宣言と合わせて、書いた順。語彙のファイルの宣言も入る",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    "decorator a for model;\nmodel M { }\ndecorator fn b();\n",
                )],
                &[(HTTP, "decorator c for state;\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["a", "M", "b", "c"]);
        },
    );
    t.case(
            "`implicit calls` に書いた、state の操作も、`DirectEffect` の `EffectCallee`",
            || {
                let got = ir("namespace a {\n  state rows: list<string>;\n  decorator fn d(): implicit calls rows.post;\n}\n");
                assert_eq!(
                    decorators(&got, "a")[0].implicit_calls,
                    [Callee::Effect(EffectCallee {
                        effect: direct_effect("a.rows", Operation::Post),
                    })]
                );
            },
        );
}

pub(super) fn analyzer_req60(t: &mut Suite) {
    t.case(
            "`namespace`、`state`、`target`、`span`。`deep` は、`.**` を書いたか。`to` の後ろの名前は、書いたまま",
            || {
                let shallow = "bind orders to store.*;";
                let deep = "bind far to a.store.inner.**;";
                let content = format!(
                    "namespace a {{\n  state orders: list<string>;\n  state far: list<string>;\n  {shallow}\n  {deep}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    got.binds,
                    [
                        Bind {
                            namespace: "a".to_string(),
                            state: "a.orders".to_string(),
                            target: BindTarget { namespace: "store".to_string(), deep: false },
                            span: span_of(PATH, &content, shallow),
                        },
                        Bind {
                            namespace: "a".to_string(),
                            state: "a.far".to_string(),
                            target: BindTarget { namespace: "a.store.inner".to_string(), deep: true },
                            span: span_of(PATH, &content, deep),
                        },
                    ]
                );
            },
        );
    t.case(
            "`state` が、state を指さなければ、代わり: 宣言のない名前、state でない宣言、頭に誤りのある state。ファイルの直下の `namespace` は、空",
            || {
                let got = ir("model M { }\nstate broken list<M>;\nbind nope to store.*;\nbind M to store.*;\nbind broken to store.*;\n");
                let found: Vec<(&str, &str)> =
                    got.binds.iter().map(|bind| (bind.namespace.as_str(), bind.state.as_str())).collect();
                assert_eq!(found, [("", MISSING_STATE); 3]);
            },
        );
    t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、書いた順（名前空間の順では、ない）。頭に誤りのある `bind` は、入らない。`decls` には、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "namespace a { state s: list<string>; }\nnamespace b { state t: list<string>; bind t to one.*; }\nnamespace a { bind s to two.*; bind s two.*; }\n")],
                    &[(HTTP, "namespace a { bind s to three.*; }\n")],
                )
                .program;
                let found: Vec<&str> = got.binds.iter().map(|bind| bind.target.namespace.as_str()).collect();
                assert_eq!(found, ["one", "two", "three"]);
                assert_eq!(decl_names(&got, "a"), ["a.s"]);
            },
        );
}

pub(super) fn analyzer_req61(t: &mut Suite) {
    t.case(
            "行ごとに、頭の空白、`*` 一つ、空白一つ、終わりの空白を除く。`body` は、頭と終わりの空の行を除き、`summary` は、最初の空の行より前。コメントを付けない宣言は、持たない",
            || {
                let got = clean_ir(concat!(
                    "/**\n",
                    " * 最初の  段落\n",
                    " *   字下げ   \n",
                    " *\n",
                    " * 次の段落\n",
                    " *\n",
                    " */\n",
                    "model M { }\n",
                    "/** 一行 */\n",
                    "model N { }\n",
                    "/** */\n",
                    "model O { }\n",
                    "/**\n",
                    "   星のない行\n",
                    " *星の後ろに空白のない行\n",
                    " */\n",
                    "model P { }\n",
                    "model Q { }\n",
                ));
                assert_eq!(
                    descriptions(&got, ""),
                    [
                        ("M", Some(&prose("最初の  段落\n  字下げ", "最初の  段落\n  字下げ\n\n次の段落"))),
                        ("N", Some(&prose("一行", "一行"))),
                        ("O", Some(&prose("", ""))),
                        ("P", Some(&prose("星のない行\n星の後ろに空白のない行", "星のない行\n星の後ろに空白のない行"))),
                        ("Q", None),
                    ]
                );
            },
        );
    t.case(
            "`params`、`throws`、`see` は、タグごとに、書いた順。タグの後ろの、タグでない行は、そのタグの続きで、`body` に入らない。例外を指さない `@throws` と、宣言を指さない `@see` は、代わり",
            || {
                let content = concat!(
                    "namespace a {\n",
                    "  exception E;\n",
                    "  model M { }\n",
                    "  /**\n",
                    "   * 要約\n",
                    "   *\n",
                    "   * @param m 入力\n",
                    "   *   続き\n",
                    "   *\n",
                    "   * @param n\n",
                    "   * @throws E   失敗\n",
                    "   * @throws M\n",
                    "   * @throws g\n",
                    "   * @throws Nope 文章\n",
                    "   * @see g\n",
                    "   * 本文ではない\n",
                    "   * @see M\n",
                    "   * @see Nope\n",
                    "   */\n",
                    "  fn f(m: M, n: M): M throws E;\n",
                    "  fn g();\n",
                    "}\n",
                );
                let got = ir(content);
                assert_eq!(
                    described(&got, "a", "a.f"),
                    Some(&Doc {
                        summary: "要約".to_string(),
                        body: "要約".to_string(),
                        params: vec![doc_param("m", "入力\n  続き"), doc_param("n", "")],
                        throws: vec![
                            doc_throws("a.E", "失敗"),
                            doc_throws(MISSING_EXCEPTION, ""),
                            doc_throws(MISSING_EXCEPTION, ""),
                            doc_throws(MISSING_EXCEPTION, "文章"),
                        ],
                        see: vec!["a.g".to_string(), "a.M".to_string(), MISSING_DECL.to_string()],
                    })
                );
            },
        );
    t.case(
            "`@see` は、どの種類の宣言も指す。名前空間を指す名前、宣言の先を辿る名前、頭に誤りのある宣言の名前は、代わり",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "namespace a { model M { id: string; } decorator fn d(); }\n",
                            "namespace b {\n",
                            "  /**\n",
                            "   * @see a.M\n",
                            "   * @see a.d\n",
                            "   * @see a\n",
                            "   * @see a.M.id\n",
                            "   * @see broken\n",
                            "   */\n",
                            "  model N { }\n",
                            "  state broken list<N>;\n",
                            "}\n",
                        ),
                    )],
                    &[],
                )
                .program;
                let doc = described(&got, "b", "b.N").expect("want the description of b.N");
                assert_eq!(doc.see, ["a.M", "a.d", MISSING_DECL, MISSING_DECL, MISSING_DECL]);
            },
        );
    t.case(
        "誤りのあるタグと、デコレータのタグは、続きの行ごと、入らない",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    concat!(
                        "namespace x { decorator fn note(text: string); }\n",
                        "/**\n",
                        " * 本文\n",
                        " *\n",
                        " * @param\n",
                        " *   誤りのあるタグの続き\n",
                        " * @x.note 文章\n",
                        " *   デコレータのタグの続き\n",
                        " * @see f 余り\n",
                        " * @throws\n",
                        " * @param m 後ろのタグ\n",
                        " */\n",
                        "fn f(m: string);\n",
                    ),
                )],
                &[],
            )
            .program;
            assert_eq!(
                described(&got, "", "f"),
                Some(&Doc {
                    params: vec![doc_param("m", "後ろのタグ")],
                    ..prose("本文", "本文")
                })
            );
        },
    );
    t.case(
            "除いた後も、頭に空白の残る行と、`*` を二つ書いた行は、タグの行でない。`@param` の名前は、引数になくても、書いたまま",
            || {
                let got = ir(concat!(
                    "/**\n",
                    " * 本文\n",
                    " ** 星二つ\n",
                    " *   @param m 字下げは、本文\n",
                    " * @param nope 入力\n",
                    " *   @see f 字下げは、続き\n",
                    " */\n",
                    "fn f(m: string);\n",
                    "/** @param x 引数のない宣言 */\n",
                    "model M { }\n",
                ));
                assert_eq!(
                    described(&got, "", "f"),
                    Some(&Doc {
                        params: vec![doc_param("nope", "入力\n  @see f 字下げは、続き")],
                        ..prose("本文\n* 星二つ\n  @param m 字下げは、本文", "本文\n* 星二つ\n  @param m 字下げは、本文")
                    })
                );
                assert_eq!(
                    described(&got, "", "M"),
                    Some(&Doc { params: vec![doc_param("x", "引数のない宣言")], ..prose("", "") })
                );
            },
        );
    t.case(
            "同じ名前の宣言は、先頭に書いたものを指す。頭に誤りのある宣言の名前と、名前空間でも宣言でもある所を通る名前は、代わり",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "model X { }\n",
                            "exception X;\n",
                            "exception Bad Bad;\n",
                            "namespace a { model b { } }\n",
                            "namespace a { namespace b { model c { } } }\n",
                            "/**\n",
                            " * @throws X\n",
                            " * @throws Bad\n",
                            " * @see X\n",
                            " * @see a.b.c\n",
                            " */\n",
                            "fn f();\n",
                        ),
                    )],
                    &[],
                )
                .program;
                let doc = described(&got, "", "f").expect("want the description of f");
                assert_eq!(doc.throws, [doc_throws(MISSING_EXCEPTION, ""), doc_throws(MISSING_EXCEPTION, "")]);
                assert_eq!(doc.see, ["X", MISSING_DECL]);
            },
        );
    t.case(
            "名前空間のコメントのタグの名前は、ブロックを書いた所から探す。ファイルは、渡した順",
            || {
                let outer = "namespace b {\n  model X { }\n  /**\n   * @see X\n   * @see Y\n   */\n  namespace c { model Y { } }\n}\n";
                let got = analyzed(&[(PATH, outer), ("spec/b.hozo", "/** 後 */\nnamespace n { }\n"), ("spec/c.hozo", "/** 先 */\nnamespace n { }\n")], &[]).program;
                let found = |name: &str| {
                    got.namespaces.iter().find(|space| space.name == name).and_then(|space| space.description.clone())
                };
                assert_eq!(found("b.c").map(|doc| doc.see), Some(vec!["b.X".to_string(), MISSING_DECL.to_string()]));
                assert_eq!(found("n").map(|doc| doc.summary), Some("後".to_string()));
            },
        );
    t.case(
            "どの種類の宣言も、model のフィールド、union のアームと、名前だけのメンバー、classify のケースも、前のコメントを持つ。開いた union のメンバーは、この union に書いたメンバーのコメント",
            || {
                let got = clean_ir(concat!(
                    "namespace a {\n",
                    "  /** scalar */ scalar S extends string;\n",
                    "  /** model */ model M { /** フィールド */ f: string; g: string; }\n",
                    "  /** union */ union U { /** アーム */ A: M; B: S; }\n",
                    "  /** 状態 */ state rows: list<M>;\n",
                    "  /** 例外 */ exception E;\n",
                    "  exception F;\n",
                    "  /** 効果 */ effect fn e(m: M): effects rows.post;\n",
                    "  /** 名前だけ */ union N { /** メンバー */ E; F; }\n",
                    "  /** 開く */ union O { /** 開いた */ N; }\n",
                    "  /** 読み取り */ read fn r(): M[] reads rows;\n",
                    "  /** 分類 */ classify C of M { /** ケース */ X; Y; }\n",
                    "  /** デコレータ */ decorator fn d();\n",
                    "  /** 付け先 */ decorator k for model;\n",
                    "  /** 別名 */ decorator al = d();\n",
                    "  /** op */ fn o();\n",
                    "  /** ambient */ ambient now: string;\n",
                    "}\n",
                ));
                let found: Vec<(&str, Option<&str>)> =
                    descriptions(&got, "a").into_iter().map(|(name, doc)| (name, summary(doc))).collect();
                assert_eq!(
                    found,
                    [
                        ("a.S", Some("scalar")),
                        ("a.M", Some("model")),
                        ("a.U", Some("union")),
                        ("a.rows", Some("状態")),
                        ("a.E", Some("例外")),
                        ("a.F", None),
                        ("a.e", Some("効果")),
                        ("a.N", Some("名前だけ")),
                        ("a.O", Some("開く")),
                        ("a.r", Some("読み取り")),
                        ("a.C", Some("分類")),
                        ("a.d", Some("デコレータ")),
                        ("a.k", Some("付け先")),
                        ("a.al", Some("別名")),
                        ("a.o", Some("op")),
                        ("a.now", Some("ambient")),
                    ]
                );
                let fields: Vec<Option<&str>> =
                    models(&got, "a")[0].fields.iter().map(|field| summary(field.description.as_ref())).collect();
                assert_eq!(fields, [Some("フィールド"), None]);
                let arms: Vec<Option<&str>> =
                    union_named(&got, "a.U").arms.iter().map(|arm| summary(arm.description.as_ref())).collect();
                assert_eq!(arms, [Some("アーム"), None]);
                let members = |name| -> Vec<Option<&str>> {
                    union_named(&got, name).members.iter().map(|member| summary(member.description.as_ref())).collect()
                };
                assert_eq!(members("a.N"), [Some("メンバー"), None]);
                assert_eq!(members("a.O"), [Some("開いた"), Some("開いた")]);
                let cases: Vec<Option<&str>> = classify_named(&got, "a.C")
                    .cases
                    .iter()
                    .map(|case| summary(case.description.as_ref()))
                    .collect();
                assert_eq!(cases, [Some("ケース"), None]);
            },
        );
    t.case(
            "名前空間は、コメントを付けたブロックのうち、仕様のファイル、語彙のファイルの順で、最初のもの。グローバルと、コメントを付けない名前空間は、持たない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "namespace a { }\n/** 二つ目 */\nnamespace a { }\n/** 三つ目 */\nnamespace a { }\n/** 外 */\nnamespace b { /** 内 */ namespace c { } namespace e { } }\n",
                    )],
                    &[(HTTP, "/** 語彙 */\nnamespace a { }\n/** 語彙だけ */\nnamespace v { }\n")],
                );
                let found: Vec<(&str, Option<&str>)> = got
                    .program
                    .namespaces
                    .iter()
                    .map(|space| (space.name.as_str(), summary(space.description.as_ref())))
                    .collect();
                assert_eq!(
                    found,
                    [
                        ("", None),
                        ("a", Some("二つ目")),
                        ("b", Some("外")),
                        ("b.c", Some("内")),
                        ("b.e", None),
                        ("v", Some("語彙だけ")),
                    ]
                );
            },
        );
    t.case(
            "元から写したフィールドは、元のフィールドのコメント。コメントを付けた `override` は、替える",
            || {
                let got = clean_ir(concat!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n",
                    "model B { /** 元 a */ a: string; /** 元 b */ b: string; c: string; }\n",
                    "model D extends B {\n",
                    "  /** 替えた */ @tag() override a;\n",
                    "  @tag() override b;\n",
                    "  /** 足した */ d: string;\n",
                    "}\n",
                ));
                let fields: Vec<(&str, Option<&str>)> = models(&got, "")[1]
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), summary(field.description.as_ref())))
                    .collect();
                assert_eq!(
                    fields,
                    [("a", Some("替えた")), ("b", Some("元 b")), ("c", None), ("d", Some("足した"))]
                );
            },
        );
}
