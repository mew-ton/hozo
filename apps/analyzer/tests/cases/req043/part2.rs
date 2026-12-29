use super::*;

pub(super) fn cases(t: &mut Suite) {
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
