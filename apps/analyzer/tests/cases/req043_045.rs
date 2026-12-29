//! `Requirement.ANALYZER_REQ43` から `Requirement.ANALYZER_REQ45` までのケース。

use super::*;

pub(super) fn analyzer_req43(t: &mut Suite) {
    let missing = || ref_type(MISSING_TYPE);
    let m = || ref_type("a.M");
    t.case(
            "classify: `name`、`span`、`exported`、`subject`、`cases`、`decidedBy`、`absent`。`project` は、持たない",
            || {
                let classify = "@tag()\n  export classify Life of M? {\n    /** あり */\n    @tag() Has: M? as M;\n    Lacks: M? as none;\n  }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {classify}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    classify_named(&got, "a.Life"),
                    &Classify { uses: Vec::new(),
                        name: "a.Life".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, classify)],
                        span: span_of(PATH, &content, classify),
                        project: None,
                        exported: true,
                        subject: ClassifySubject::Type(TypeSubject { type_: optional_type(m()) }),
                        cases: vec![
                            ClassifyCase {
                                name: "Has".to_string(),
                                description: Some(prose("あり", "あり")),
                                decorators: vec![tagged("tag", &content, "@tag() Has: M? as M;")],
                                as_: vec![CaseTyping {
                                    state: None,
                                    type_: m(),
                                    by: NarrowBy::Presence,
                                    span: span_of(PATH, &content, "M? as M"),
                                }],
                                exceptions: None,
                                rest: None,
                                span: span_of(PATH, &content, "@tag() Has: M? as M;"),
                            },
                            ClassifyCase {
                                name: "Lacks".to_string(),
                                description: None,
                                decorators: vec![],
                                as_: vec![CaseTyping {
                                    state: None,
                                    type_: optional_type(m()),
                                    by: NarrowBy::None,
                                    span: span_of(PATH, &content, "M? as none"),
                                }],
                                exceptions: None,
                                rest: None,
                                span: span_of(PATH, &content, "Lacks: M? as none;"),
                            },
                        ],
                        decided_by: DecidedBy::Type,
                        absent: Some("Lacks".to_string()),
                    }
                );
            },
        );
    t.case(
        "`export` のない classify: `exported` は、偽。`span` は、`classify` から",
        || {
            let content = "/** 説明 */\nclassify Kind of string { A; B; }\n";
            let got = ir(content);
            let found = classify_named(&got, "Kind");
            assert!(!found.exported);
            assert_eq!(
                found.span,
                span_of(PATH, content, "classify Kind of string { A; B; }")
            );
            assert_eq!(found.cases[0].span, span_of(PATH, content, "A;"));
        },
    );
    let states = |names: &[&str]| {
        ClassifySubject::States(StatesSubject {
            states: names.iter().map(|name| name.to_string()).collect(),
        })
    };
    let op = |name: &str, type_: Type| {
        ClassifySubject::Op(OpSubject {
            op: name.to_string(),
            type_,
        })
    };
    let of_type = |type_: Type| ClassifySubject::Type(TypeSubject { type_ });
    let subjects: Vec<(&str, ClassifySubject)> = vec![
        ("never", of_type(Type::Never(NeverType {}))),
        (
            "any exception",
            ClassifySubject::Exception(ExceptionSubject {}),
        ),
        ("find", op("a.find", optional_type(m()))),
        ("b.lookup", op("b.lookup", m())),
        ("quiet", op("a.quiet", missing())),
        ("gone", op("a.gone", missing())),
        ("token", states(&["a.token"])),
        ("carts, token", states(&["a.carts", "a.token"])),
        (
            "carts, M, Nope, token?",
            states(&["a.carts", MISSING_STATE, MISSING_STATE, MISSING_STATE]),
        ),
        ("M, N", states(&[MISSING_STATE, MISSING_STATE])),
        ("M", of_type(m())),
        ("M[]", of_type(array_type(m()))),
        ("string", of_type(core_type(CoreName::String))),
        ("Nope", of_type(missing())),
        ("token?", of_type(optional_type(missing()))),
        ("find?", of_type(optional_type(missing()))),
        ("peek", of_type(missing())),
        ("Failed", of_type(missing())),
    ];
    for (written, subject) in subjects {
        t.case(&format!("`subject`: classify C of {written}"), || {
            let got = ir(&classified(&format!("classify C of {written} {{ A; B; }}")));
            assert_eq!(classify_named(&got, "a.C").subject, subject);
        });
    }
    t.case(
            "同じ名前の宣言が、いくつもあれば、対象の名前の指す宣言は、種類を問わず、先頭に書いたもの",
            || {
                let got = ir("model M { }\nstate s: single<M>;\nfn s(): M;\nfn f(): M;\nstate f: single<M>;\nmodel t { }\nstate t: single<M>;\nclassify A of s { X; }\nclassify B of f { X; }\nclassify C of t { X; }\n");
                assert_eq!(classify_named(&got, "A").subject, states(&["s"]));
                assert_eq!(classify_named(&got, "B").subject, op("f", ref_type("M")));
                assert_eq!(classify_named(&got, "C").subject, of_type(ref_type("t")));
            },
        );
    let page = || ref_type("a.Page");
    let string = || core_type(CoreName::String);
    let flag = |value: bool| literal_type(Literal::Boolean(BooleanLiteral { value }));
    type Typings = Vec<Vec<(Option<&'static str>, NarrowBy, Type)>>;
    let narrowed: Vec<(&str, &str, Typings)> = vec![
            (
                "`presence`: `S` が `OptionalType` で、中の型が `T` と等しい",
                "classify C of M? { A: M? as M; B: M? as N; }",
                vec![vec![(None, NarrowBy::Presence, m())], vec![(None, NarrowBy::Predicate, ref_type("a.N"))]],
            ),
            (
                "`variant`: `S` が、アームを持つ union を指し、`T` が、アームの型と等しい",
                "classify C of Page { A: Page as M; B: Page as string; }",
                vec![vec![(None, NarrowBy::Variant, m())], vec![(None, NarrowBy::Predicate, string())]],
            ),
            (
                "`variant` の、型の等しさは、`CaseType` の `cases` の順によらない",
                "classify K of M { P; Q; }\n  union Tag { Hot: M on K.P | K.Q; Cold: N; }\n  classify C of Tag { A: Tag as M on K.Q | K.P; }",
                vec![vec![(None, NarrowBy::Variant, case_type("a.K", &["Q", "P"], m()))]],
            ),
            (
                "`OptionalType` の中が union でも、`variant` には、ならない",
                "classify C of Page? { A: Page? as M; B: Page? as Page; }",
                vec![vec![(None, NarrowBy::Predicate, m())], vec![(None, NarrowBy::Presence, page())]],
            ),
            (
                "`variant`: `OptionalType` の中が union で、`T` が、アームの型と等しいリテラルの型。残りの型は、`S`",
                "union Lv { Lo: \"low\"; Hi: \"high\"; }\n  classify C of Lv? { A: Lv? as \"low\"; R: Lv? as else; }",
                vec![
                    vec![(None, NarrowBy::Variant, string_literal("low"))],
                    vec![(None, NarrowBy::Else, optional_type(ref_type("a.Lv")))],
                ],
            ),
            (
                "`literal`: `S` が `boolean` で、`T` が `true` か `false`",
                "classify C of boolean { A: boolean as true; B: boolean as false; D: boolean as \"x\"; }",
                vec![
                    vec![(None, NarrowBy::Literal, flag(true))],
                    vec![(None, NarrowBy::Literal, flag(false))],
                    vec![(None, NarrowBy::Predicate, string_literal("x"))],
                ],
            ),
            (
                "`literal`: `S` が `boolean?` でも、なる",
                "classify C of boolean? { A: boolean? as true; }",
                vec![vec![(None, NarrowBy::Literal, flag(true))]],
            ),
            (
                "`literal`: `boolean` でない `S` は、ならない",
                "classify C of string { A: string as true; }",
                vec![vec![(None, NarrowBy::Predicate, flag(true))]],
            ),
            (
                "`predicate`: `OptionalType` でない `S` を、同じ型に絞る",
                "classify C of M { A: M as M; }",
                vec![vec![(None, NarrowBy::Predicate, m())]],
            ),
            (
                "代わりを含む型は、どの型とも、等しいとしない",
                "classify C of Nope? { A: Nope? as Nope; }",
                vec![vec![(None, NarrowBy::Predicate, missing())]],
            ),
            (
                "op の分類の `S` は、op の戻り値の型。`X` は、見ない",
                "classify C of find { A: find as M; B: N as M; }",
                vec![vec![(None, NarrowBy::Presence, m())], vec![(None, NarrowBy::Presence, m())]],
            ),
            (
                "戻り値を書かない op の分類の `S` は、代わり",
                "classify C of quiet { A: quiet as M; B: quiet as else; }",
                vec![vec![(None, NarrowBy::Predicate, m())], vec![(None, NarrowBy::Else, missing())]],
            ),
            (
                "戻り値が `never` の op の分類の `S` は、代わり",
                "classify C of gone { A: gone as else; }",
                vec![vec![(None, NarrowBy::Else, missing())]],
            ),
            (
                "対象のない分類の `S` は、代わり",
                "classify C of never { A: M? as M; B: M as else; }",
                vec![
                    vec![(None, NarrowBy::Predicate, m())],
                    vec![(None, NarrowBy::Else, missing())],
                ],
            ),
            (
                "例外の分類の `S` は、代わり。`any exception as …` は、`as` に入らない",
                "classify C of any exception { A: M? as M, any exception as Failed; B: any exception as else; D: M as else; }",
                vec![
                    vec![(None, NarrowBy::Predicate, m())],
                    vec![],
                    vec![(None, NarrowBy::Else, missing())],
                ],
            ),
            (
                "状態の分類: `state` は、`X` の指す state。`S` は、その state の `type`。`subject` にない state も入り、state を指さない `X` は、代わり",
                "classify C of token { A: token as string; B: other as string, Nope as string, token? as string; D: p as M; }",
                vec![
                    vec![(Some("a.token"), NarrowBy::Presence, string())],
                    vec![
                        (Some("a.other"), NarrowBy::Presence, string()),
                        (Some(MISSING_STATE), NarrowBy::Predicate, string()),
                        (Some(MISSING_STATE), NarrowBy::Predicate, string()),
                    ],
                    vec![(Some("a.p"), NarrowBy::Variant, m())],
                ],
            ),
            (
                "残りの型: 残りのアームが、ちょうど一つなら、そのアームの型",
                "classify C of Page { A: Page as M; B: Page as N; R: Page as else; }",
                vec![
                    vec![(None, NarrowBy::Variant, m())],
                    vec![(None, NarrowBy::Variant, ref_type("a.N"))],
                    vec![(None, NarrowBy::Else, ref_type("a.O"))],
                ],
            ),
            (
                "残りの型: 残りのアームが、二つ以上なら、`S`",
                "classify C of Page { A: Page as M; R: Page as else; }",
                vec![vec![(None, NarrowBy::Variant, m())], vec![(None, NarrowBy::Else, page())]],
            ),
            (
                "残りの型: `as none` も、残りのアームが、ちょうど一つなら、そのアームの型。残りのケースを、先に書いてもよい",
                "classify C of Page { R: Page as none; A: Page as M; B: Page as O; }",
                vec![
                    vec![(None, NarrowBy::None, ref_type("a.N"))],
                    vec![(None, NarrowBy::Variant, m())],
                    vec![(None, NarrowBy::Variant, ref_type("a.O"))],
                ],
            ),
            (
                "残りの型: `variant` でない `as` があっても、残りのアームは、`variant` の `as` で数える",
                "classify C of Page { A: Page as M; B: Page as N; D: Page as string; R: Page as else; }",
                vec![
                    vec![(None, NarrowBy::Variant, m())],
                    vec![(None, NarrowBy::Variant, ref_type("a.N"))],
                    vec![(None, NarrowBy::Predicate, string())],
                    vec![(None, NarrowBy::Else, ref_type("a.O"))],
                ],
            ),
            (
                "残りの型: 状態の分類の、残りのアームは、`state` が同じ `as` だけで数える",
                "classify C of p, q { A: p as M, q as M; B: p as N; R: p as else, q as else; }",
                vec![
                    vec![(Some("a.p"), NarrowBy::Variant, m()), (Some("a.q"), NarrowBy::Variant, m())],
                    vec![(Some("a.p"), NarrowBy::Variant, ref_type("a.N"))],
                    vec![(Some("a.p"), NarrowBy::Else, ref_type("a.O")), (Some("a.q"), NarrowBy::Else, page())],
                ],
            ),
        ];
    t.case(
        "残りの型: `as else` の `type` は、アームを減らさない",
        || {
            let got = ir(&classified(
                "union Rec { Again: Rec; Other: M; }\n  classify C of Rec { R: Rec as else; }",
            ));
            assert_eq!(
                typings(classify_named(&got, "a.C")),
                [[(None, NarrowBy::Else, ref_type("a.Rec"))]]
            );
        },
    );
    for (name, written, want) in narrowed {
        t.case(name, || {
            let got = ir(&classified(written));
            assert_eq!(typings(classify_named(&got, "a.C")), want);
        });
    }
    t.case("`presence` の、型の等しさは、`CaseType` の `cases` の順によらない", || {
            let got = ir(&classified("classify K of M { P; Q; }\n  classify D of nullable<M on K.P | K.Q> { A: nullable<M on K.P | K.Q> as M on K.Q | K.P; }"));
            assert_eq!(
                typings(classify_named(&got, "a.D")),
                [[(None, NarrowBy::Presence, case_type("a.K", &["Q", "P"], m()))]]
            );
        });
    t.case("残りの型: `S` が union でないか、残りのアームがなければ、`S`", || {
            let got = ir(&classified("classify D of M? { A: M? as M; R: M? as else; }\n  classify E of Page { A: Page as M, Page as N, Page as O; R: Page as none; }"));
            assert_eq!(typings(classify_named(&got, "a.D"))[1], [(None, NarrowBy::Else, optional_type(m()))]);
            assert_eq!(typings(classify_named(&got, "a.E"))[1], [(None, NarrowBy::None, page())]);
        });
    t.case(
        "`as` の `span` は、`X` の最初の字句から、`T`、`else`、`none` の終わりまで",
        || {
            let content =
                classified("classify C of token { A: token as string?[], other as else; }");
            let got = ir(&content);
            let found = &classify_named(&got, "a.C").cases[0].as_;
            assert_eq!(found[0].span, span_of(PATH, &content, "token as string?[]"));
            assert_eq!(found[1].span, span_of(PATH, &content, "other as else"));
        },
    );
    type Thrown = Vec<(Vec<&'static str>, bool)>;
    let thrown: Vec<(&str, &str, Thrown)> = vec![
            (
                "`exceptions`: 例外の `name` を、書いた順に。名前だけの union は、メンバーを辿る。`rest` は、`as else` を書いたか",
                "classify C of any exception { Soft: any exception as Failed; Hard: any exception as Transport | Failed; Rest: any exception as else; }",
                vec![(vec!["a.Failed"], false), (vec!["a.Broken", "a.Lost", "a.Failed"], false), (vec![], true)],
            ),
            (
                "`exceptions`: 例外も、名前だけの union も指さない名前は、代わり",
                "classify C of any exception { A: any exception as Nope | M | Page | Failed | find; B; }",
                vec![
                    (vec![MISSING_EXCEPTION, MISSING_EXCEPTION, MISSING_EXCEPTION, "a.Failed", MISSING_EXCEPTION], false),
                    (vec![], false),
                ],
            ),
            (
                "`exceptions`: union の `members` の順。同じ union は、書いた名前一つにつき、一度だけ辿る。例外でないメンバー（効果と、指す先の決まらないもの）は、代わり",
                "effect fn put(x: M): effects carts.post;\n  union U1 { U2; Failed; Nope; put; }\n  union U2 { U1; Lost; }\n  classify C of any exception { A: any exception as U1 | U1; }",
                vec![(
                    vec![
                        "a.Lost", "a.Failed", MISSING_EXCEPTION, MISSING_EXCEPTION,
                        "a.Lost", "a.Failed", MISSING_EXCEPTION, MISSING_EXCEPTION,
                    ],
                    false,
                )],
            ),
            (
                "`exceptions`: 一つのケースの、いくつもの `any exception as …` は、書いた順に続ける",
                "classify C of any exception { A: any exception as Failed, any exception as else, any exception as Lost; }",
                vec![(vec!["a.Failed", "a.Lost"], true)],
            ),
        ];
    t.case("`exceptions`: メンバーのない、名前だけの union は、何も足さない。同じ名前の宣言が、いくつもあれば、先頭に書いたものを指す", || {
            let got = ir("union Empty { }\nexception E;\nmodel E { }\nmodel F { }\nexception F;\nunion U { E; }\nmodel U { }\nunion U { Empty; }\nclassify C of any exception { A: any exception as Empty | E | F | U; }\n");
            assert_eq!(
                classify_named(&got, "C").cases[0].exceptions.as_deref(),
                Some(&["E".to_string(), MISSING_EXCEPTION.to_string(), "E".to_string()][..])
            );
        });
    for (name, written, want) in thrown {
        t.case(name, || {
            let got = ir(&classified(written));
            let found: Vec<(Vec<&str>, bool)> = classify_named(&got, "a.C")
                .cases
                .iter()
                .map(|case| {
                    let exceptions = case.exceptions.as_ref().expect("exceptions");
                    (
                        exceptions.iter().map(String::as_str).collect(),
                        case.rest.expect("rest"),
                    )
                })
                .collect();
            assert_eq!(found, want);
        });
    }
    t.case("例外の分類でないケースは、`exceptions` と `rest` を持たない。`any exception as …` を書いても、持たない", || {
            let got = ir(&classified("classify C of M { A: any exception as Failed; B; }"));
            let found = classify_named(&got, "a.C");
            assert!(found.cases.iter().all(|case| case.exceptions.is_none() && case.rest.is_none()));
            assert!(found.cases[0].as_.is_empty());
        });
    let decided: Vec<(&str, DecidedBy, Option<&str>)> = vec![
        ("classify C of never { A; B; }", DecidedBy::None, None),
        (
            "classify C of never { A: M? as M; B: M? as none; }",
            DecidedBy::None,
            Some("B"),
        ),
        (
            "classify C of any exception { A; B: M as M; }",
            DecidedBy::Type,
            None,
        ),
        (
            "classify C of M? { Has: M? as M; Lacks: M? as none; }",
            DecidedBy::Type,
            Some("Lacks"),
        ),
        (
            "classify C of M? { Has: M? as M; Lacks: M? as else; }",
            DecidedBy::Type,
            Some("Lacks"),
        ),
        (
            "classify C of Page { A: Page as M; B: Page as N; D: Page as O; }",
            DecidedBy::Type,
            None,
        ),
        (
            "classify C of Page { A: Page as M, Page as M; B: Page as N; }",
            DecidedBy::Type,
            None,
        ),
        (
            "classify C of find { Found: find as M; NotFound: find as else; }",
            DecidedBy::Type,
            Some("NotFound"),
        ),
        (
            "classify C of token { In: token as string; Out: token as else; }",
            DecidedBy::Type,
            Some("Out"),
        ),
        (
            "classify C of boolean { Yes: boolean as true; No: boolean as false; }",
            DecidedBy::Type,
            None,
        ),
        ("classify C of M { A; B; }", DecidedBy::Predicate, None),
        (
            "classify C of M? { Has: M? as M; Odd; Lacks: M? as none; }",
            DecidedBy::Predicate,
            Some("Lacks"),
        ),
        (
            "classify C of M? { Has: M? as M, M? as N; Lacks: M? as none; }",
            DecidedBy::Predicate,
            Some("Lacks"),
        ),
        (
            "classify C of Page { A: Page as M; B: Page as M; }",
            DecidedBy::Predicate,
            None,
        ),
        (
            "classify C of Page { A: Page as M; B: Page as N; D: Page as M; }",
            DecidedBy::Predicate,
            None,
        ),
        (
            "classify C of p, q { A: p as M; B: p as else; }",
            DecidedBy::Predicate,
            None,
        ),
        (
            "classify C of carts, Nope { A: carts as else; }",
            DecidedBy::Predicate,
            None,
        ),
        (
            "classify C of M? { A: M? as M; Rest: M? as else; B: M? as M; }",
            DecidedBy::Predicate,
            Some("Rest"),
        ),
        (
            "classify C of Page { A: Page as M; R: Page as else; }",
            DecidedBy::Type,
            None,
        ),
        (
            "classify C of M? { Has: M? as M; Odd; Lacks: M? as else; }",
            DecidedBy::Predicate,
            None,
        ),
        (
            "classify C of M? { Lacks: M? as else; }",
            DecidedBy::Type,
            None,
        ),
        (
            "classify C of token, other { In: token as string; Out: token as else; }",
            DecidedBy::Predicate,
            None,
        ),
        (
            "classify C of M? { A: M? as none; B: M? as none; }",
            DecidedBy::Type,
            Some("A"),
        ),
        (
            "classify C of token { A: token as string; B: other as string; }",
            DecidedBy::Predicate,
            None,
        ),
    ];
    t.case("`decidedBy`: 等しいかを比べるのは、`as T` の `type` だけ。`as else` の `type` は、比べない", || {
            let got = ir(&classified("union Rec { Again: Rec; Other: M; More: N; }\n  classify C of Rec { A: Rec as Rec; R: Rec as else; }\n  classify D of Rec { R: Rec as else; A: Rec as Rec; }"));
            assert_eq!(typings(classify_named(&got, "a.C"))[1], [(None, NarrowBy::Else, ref_type("a.Rec"))]);
            assert_eq!(classify_named(&got, "a.C").decided_by, DecidedBy::Type);
            assert_eq!(classify_named(&got, "a.D").decided_by, DecidedBy::Type);
        });
    t.case("同じ名前の宣言が、いくつもあれば、`S` の指す宣言は、先頭に書いたもの: 先頭が model なら、後ろの union のアームは、見ない", || {
            let got = ir("model M { }\nmodel N { }\nmodel Page { }\nunion Page { Ready: M; Missing: N; }\nclassify C of Page { A: Page as M; R: Page as else; }\n");
            assert_eq!(
                typings(classify_named(&got, "C")),
                [
                    [(None, NarrowBy::Predicate, ref_type("M"))],
                    [(None, NarrowBy::Else, ref_type("Page"))]
                ]
            );
        });
    t.case("`export` だけを書いた classify の `span` は、`export` から。`X as none` の `span` は、`none` まで", || {
            let content = "model M { }\nexport classify C of M? { A: M? as none; }\n";
            let got = ir(content);
            let found = classify_named(&got, "C");
            assert_eq!(found.span, span_of(PATH, content, "export classify C of M? { A: M? as none; }"));
            assert_eq!(found.cases[0].as_[0].span, span_of(PATH, content, "M? as none"));
        });
    t.case("同じ名前の state が、いくつもあれば、`S` は、先頭に書いたものの `type`", || {
            let got = ir("model M { }\nstate s: nullable<string>;\nstate s: single<M>;\nclassify C of s { A: s as string; }\n");
            assert_eq!(
                typings(classify_named(&got, "C")),
                [[(Some("s"), NarrowBy::Presence, core_type(CoreName::String))]]
            );
        });
    let labels = [
        "対象のない分類は、`none`",
        "対象のない分類は、`as` を書いても、`none`",
        "例外の分類は、`type`",
        "三つの条件を満たす（`presence` と `none`）",
        "三つの条件を満たす（`presence` と `else`）",
        "三つの条件を満たす（`variant`）",
        "一つのケースの中の、等しい `type` は、かまわない",
        "三つの条件を満たす（op の分類）",
        "三つの条件を満たす（state が一つの、状態の分類）",
        "三つの条件を満たす（`literal`）",
        "どのケースにも、`as` がない",
        "`as` のないケースが、一つある",
        "`predicate` の `as` がある",
        "別のケースに、等しい `type` がある",
        "離れたケースに、等しい `type` がある",
        "対象の state が、二つ",
        "対象が、二つ（一つは、代わり）",
        "`absent`: ほかのケース（前も、後ろも）が、どれも `presence` の `as else`",
        "`absent`: ほかのケースに、`variant` の `as` があれば、持たない",
        "`absent`: ほかのケースに、`as` のないものがあれば、持たない",
        "`absent`: `as else` のケースだけなら、持たない",
        "`absent`: 対象の state が、二つなら、持たない",
        "`as none` が二つ: `absent` は、最初のケース",
        "`state` が違っても、別のケースに、等しい `type` がある",
    ];
    assert_eq!(decided.len(), labels.len());
    for ((written, decided_by, absent), label) in decided.into_iter().zip(labels) {
        t.case(
            &format!("`decidedBy` と `absent`: {label}: {written}"),
            || {
                let got = ir(&classified(written));
                let found = classify_named(&got, "a.C");
                assert_eq!(found.decided_by, decided_by);
                assert_eq!(found.absent.as_deref(), absent);
            },
        );
    }
    t.case(
        "同じ名前のケースは、どちらも入る。ケースは、書いた順",
        || {
            let got = ir("classify C of string { B; A; B; }\n");
            let names: Vec<&str> = classify_named(&got, "C")
                .cases
                .iter()
                .map(|case| case.name.as_str())
                .collect();
            assert_eq!(names, ["B", "A", "B"]);
        },
    );
    t.case(
        "classify は、`decls` に、書いた順に入る。語彙のファイルの classify も、入る",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    "model M { }\nclassify Kind of M { A; }\nexception E;\n",
                )],
                &[(
                    HTTP,
                    "namespace http { classify Status of int { Ok; Bad; } }\n",
                )],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(decl_names(&got.program, ""), ["M", "Kind", "E"]);
            assert_eq!(decl_names(&got.program, "http"), ["http.Status"]);
            assert_eq!(classify_named(&got.program, "http.Status").span.file, HTTP);
        },
    );
}

pub(super) fn analyzer_req44(t: &mut Suite) {
    // 行ごとの、`code` の診断の、始まりの桁と、長さ
    fn found(content: &str, code: &str) -> Vec<(i64, i64, i64)> {
        parse_with(&[(PATH, content)], &[])
            .iter()
            .filter(|d| d.code == code)
            .map(|d| {
                let range = d.range.as_ref().expect("a range");
                (
                    range.start.line,
                    range.start.col,
                    range.end.col - range.start.col,
                )
            })
            .collect()
    }
    type Spots = Vec<(i64, i64, i64)>;
    let cases: Vec<(&str, &str, Spots)> = vec![
            (
                "対象が二つ以上: state を指さない型の式それぞれ。位置は、最初の字句",
                "classify C of carts, M, find, M[], list<M>, token { A; }",
                vec![(19, 24, 1), (19, 27, 4), (19, 33, 1), (19, 38, 4)],
            ),
            (
                "対象が二つ以上: 前に書いた型の式と、同じ state を指すもの",
                "classify C of carts, token, carts, a.carts { A; }",
                vec![(19, 31, 5), (19, 38, 7)],
            ),
            (
                "対象が一つ: 名前だけで、状態の分類を指すもの。値の分類と、op の分類を指すものは、`CLS_REQ3` にしない",
                "classify V of M { A; }\n  classify S of carts { A; }\n  classify C of V { A; }\n  classify D of S { A; }\n  classify E of V? { A; }\n  classify W of carts, token { A; }\n  classify F of W { A; }\n  classify O of find { A; }\n  classify G of O { A; }\n  classify P of M, N { A; }\n  classify H of P { A; }",
                vec![(22, 17, 1), (25, 17, 1), (28, 17, 1), (28, 20, 1), (29, 17, 1)],
            ),
            (
                "別の名前空間の state は、対象が一つでも、二つ以上でも",
                "classify C of b.far { A; }\n  classify D of carts, b.far { A; }",
                vec![(19, 17, 5), (20, 24, 5)],
            ),
            (
                "一つの型の式が、二つの行に当たっても、診断は一つ",
                "classify C of b.far, b.far { A; }",
                vec![(19, 17, 5), (19, 24, 5)],
            ),
            (
                "対象が一つなら、state、型、fn は、診断にしない。`never` と `any exception` も",
                "classify C of carts { A; }\n  classify D of M[] { A; }\n  classify E of find { A; }\n  classify F of never { A; }\n  classify G of any exception { A; }\n  classify H of carts, token { A; }",
                vec![],
            ),
            (
                "指す宣言が一つに決まらない名前だけの型の式は、診断にしない。名前だけでなければ、する",
                "classify C of carts, Nope, Nope[] { A; }",
                vec![(19, 30, 4)],
            ),
            (
                "名前空間を指す名前と、宣言の先を辿る名前は、どの宣言も指さない名前として、表に当てる",
                "classify C of carts, b, M.id { A; }",
                vec![(19, 24, 1), (19, 27, 4)],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(found(&classified(written), SUBJECT), want);
        });
    }
    t.case("頭に誤りのある宣言を指す名前だけの型の式は、診断にしない", || {
            assert_eq!(
                found("state ok: single<string>;\nstate broken single<string>;\nclassify C of ok, broken { A; }\n", SUBJECT),
                []
            );
        });
    t.case("値の分類、op の分類、`of never`、`of any exception` の classify を、名前だけで書いた対象は、`RES_REQ4`", || {
            let spec = "model M { }\nfn find(): M?;\nclassify V of M { A; }\nclassify O of find { A; }\nclassify N of never { A; }\nclassify X of any exception { A; }\nclassify C1 of V { A; }\nclassify C2 of O { A; }\nclassify C3 of N { A; }\nclassify C4 of X { A; }\n";
            assert_eq!(found(spec, REJECTED), [(7, 16, 1), (8, 16, 1), (9, 16, 1), (10, 16, 1)]);
            assert_eq!(found(spec, SUBJECT), []);
        });
    t.case(
        "頭に誤りのある classify を、名前だけで書いた対象は、診断にしない",
        || {
            let spec = "state s: single<string>;\nclassify B s { A; }\nclassify C of B { A; }\n";
            assert_eq!(found(spec, REJECTED), []);
            assert_eq!(found(spec, SUBJECT), []);
        },
    );
    t.case("同じ名前の classify が、いくつもあれば、状態の分類かは、先頭に書いたもので決まる", || {
            let spec = "state s: single<string>;\nmodel M { }\nclassify X of M { A; }\nclassify X of s { A; }\nclassify Y of s { A; }\nclassify Y of M { A; }\nclassify C of X { A; }\nclassify D of Y { A; }\n";
            assert_eq!(found(spec, REJECTED), [(7, 15, 1)]);
            assert_eq!(found(spec, SUBJECT), [(8, 15, 1)]);
        });
    t.case("`RES_REQ2` の診断のある名前だけの型の式は、診断にしない", || {
            let spec = "namespace a {\n  fn x(): void;\n  namespace x { state Y: single<string>; }\n}\nnamespace b {\n  state t: single<string>;\n  classify C of t, a.x.Y { A; }\n}\n";
            assert_eq!(found(spec, AMBIGUOUS), [(7, 20, 5)]);
            assert_eq!(found(spec, SUBJECT), []);
        });
    t.case("ファイルの直下の state は、名前空間の classify と、違う所に書いた state", || {
            assert_eq!(
                found("state top: single<string>;\nnamespace a {\n  classify C of top { A; }\n}\nclassify D of top { A; }\n", SUBJECT),
                [(3, 17, 3)]
            );
        });
    t.case("同じ名前の宣言が、いくつもあれば、名前の指す宣言は、先頭に書いたもの", || {
            assert_eq!(
                found("state s: single<string>;\nmodel s { }\nmodel t { }\nstate t: single<string>;\nstate u: single<string>;\nclassify C of u, s, t { A; }\n", SUBJECT),
                [(6, 21, 1)]
            );
        });
    t.case(
            "語彙のファイルの classify も、見る。診断の並びは、exception の形の診断の後ろで、ファイルの順、宣言の順、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nmodel N { }\nnamespace a { classify P of M, N { A; } }\nclassify Q of N, M { A; }\nexception X: string { return \"x\"; }\n")],
                    &[(HTTP, "namespace http { model R { } classify V of R, R { A; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.code.as_str(), d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (SHAPED, Some(PATH), 5, 14),
                        (SUBJECT, Some(PATH), 4, 15),
                        (SUBJECT, Some(PATH), 4, 18),
                        (SUBJECT, Some(PATH), 3, 29),
                        (SUBJECT, Some(PATH), 3, 32),
                        (SUBJECT, Some(HTTP), 1, 44),
                        (SUBJECT, Some(HTTP), 1, 47),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "model M { }\nmodel N { }\nclassify C of M, N { A; }\n",
                )],
                &[],
            );
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(got.iter().all(|d| d.severity == Severity::Error
                && d.code == SUBJECT
                && !d.message.is_empty()));
        },
    );
}

pub(super) fn analyzer_req45(t: &mut Suite) {
    t.case("戻り値を書かない fn、戻り値が `void`、`never` の fn を対象にした classify: 位置は、対象の名前", || {
            assert_diagnostics(
                "exception E;\nfn run();\nfn run2(): void;\nfn fail(): never throws E;\nfn find(): string;\nnamespace b { fn quiet(); }\nclassify A1 of run { X; }\nclassify A2 of run2 { X; }\nclassify A3 of fail { X; }\nclassify A4 of b.quiet { X; }\nclassify A5 of find { X; }\n",
                &[
                    spans(VALUELESS, 7, 16, 3),
                    spans(VALUELESS, 8, 16, 4),
                    spans(VALUELESS, 9, 16, 4),
                    spans(VALUELESS, 10, 16, 7),
                ],
            );
        });
    t.case("fn を、名前だけで、一つ書いた対象だけを見る", || {
            let got = parse_with(
                &[(PATH, "state s: single<string>;\nfn run();\nread fn peek(): void reads s;\nclassify A of run, s { X; }\nclassify B of run? { X; }\nclassify D of peek { X; }\n")],
                &[],
            );
            assert!(got.iter().all(|d| d.code != "SYN_REQ3"), "{got:?}");
            assert!(got.iter().all(|d| d.code != VALUELESS), "{got:?}");
        });
    t.case(
        "頭に誤りのある fn を指す対象は、診断にしない",
        || {
            let got = parse_with(
                &[(PATH, "fn broken(: ;\nclassify A of broken { X; }\n")],
                &[],
            );
            assert!(got.iter().any(|d| d.code == "SYN_REQ3"), "{got:?}");
            assert!(got.iter().all(|d| d.code != VALUELESS), "{got:?}");
        },
    );
    t.case("同じ名前の宣言が、いくつもあれば、名前の指す宣言は、先頭に書いたもの", || {
            let got = parse_with(
                &[(PATH, "fn f(): string;\nfn f();\nfn g();\nfn g(): string;\nclassify A of f { X; }\nclassify B of g { X; }\n")],
                &[],
            );
            let lines: Vec<i64> = got
                .iter()
                .filter(|d| d.code == VALUELESS)
                .map(|d| d.range.as_ref().expect("a range").start.line)
                .collect();
            assert_eq!(lines, [6]);
        });
    t.case(
        "診断の並びは、対象の診断の後ろ。重さは error で、メッセージを持つ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "fn run();\nmodel M { }\nclassify A of run { X; }\nclassify B of M, M { X; }\n",
                )],
                &[],
            );
            assert_eq!(codes(&got), [SUBJECT, SUBJECT, VALUELESS]);
            assert_eq!(got[2].severity, Severity::Error);
            assert!(!got[2].message.is_empty());
        },
    );
}
