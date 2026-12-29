use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
