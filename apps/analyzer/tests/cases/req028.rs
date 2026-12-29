//! `Requirement.ANALYZER_REQ28` のケース。

use super::*;

pub(super) fn analyzer_req28(t: &mut Suite) {
    t.case(
            "`name`: 名前空間の名前と、宣言の名前を `.` でつなぐ。ファイルの直下は、宣言の名前",
            || {
                let got =
                    ir("scalar G extends string;\nnamespace a {\n  scalar S extends string;\n  namespace b.c { scalar T extends string; }\n}\n");
                assert_eq!(scalars(&got, "")[0].name, "G");
                assert_eq!(scalars(&got, "a")[0].name, "a.S");
                assert_eq!(scalars(&got, "a.b.c")[0].name, "a.b.c.T");
            },
        );
    t.case(
        "`span`: 頭の語から、終わりの `;` まで。ファイルは、宣言を書いたファイル",
        || {
            let content = "\n  scalar S extends\n    string;\n";
            let got = ir(content);
            assert_eq!(
                scalars(&got, "")[0].span,
                Span {
                    file: PATH.to_string(),
                    start: Pos { line: 2, col: 3 },
                    end: Pos { line: 3, col: 12 },
                }
            );
        },
    );
    t.case(
            "`span`: 最初のデコレータか、`export`、`ambient` から。説明のコメントは、入らない",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n@tag()\nexport scalar S extends string;\n/** 説明 */ export ambient scalar A;\n/** 説明 */\n  ambient scalar C;\n";
                let got = ir(content);
                let found = scalars(&got, "");
                assert_eq!(found[0].span, span_of(PATH, content, "@tag()\nexport scalar S extends string;"));
                assert_eq!(found[1].span, span_of(PATH, content, "export ambient scalar A;"));
                assert_eq!(found[2].span, span_of(PATH, content, "ambient scalar C;"));
            },
        );
    t.case("`exported` と `ambient`", || {
            let got =
                ir("scalar A extends string;\nexport scalar B extends string;\nambient scalar C;\nexport ambient scalar D;\n");
            let found: Vec<(bool, Option<bool>)> = scalars(&got, "")
                .iter()
                .map(|s| (s.exported, s.ambient))
                .collect();
            assert_eq!(
                found,
                [
                    (false, None),
                    (true, None),
                    (false, Some(true)),
                    (true, Some(true))
                ]
            );
        });
    t.case(
            "`extends` を書かなければ、`base` を持たない。`project` は、持たない",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n@tag()\nambient scalar S;\n";
                let got = ir(content);
                assert_eq!(
                    scalars(&got, ""),
                    [&Scalar {
                        ambient: Some(true),
                        decorators: vec![tagged("tag", content, "@tag()\nambient scalar S;")],
                        description: Some(prose("説明", "説明")),
                        ..plain_scalar(
                            "S",
                            span_of(PATH, content, "@tag()\nambient scalar S;"),
                            None
                        )
                    }]
                );
            },
        );
    t.case("核の型の名前は、`CoreType`", || {
        let cores = [
            ("string", CoreName::String),
            ("boolean", CoreName::Boolean),
            ("int", CoreName::Int),
            ("float", CoreName::Float),
            ("datetime", CoreName::Datetime),
            ("date", CoreName::Date),
            ("time", CoreName::Time),
            ("duration", CoreName::Duration),
            ("unknown", CoreName::Unknown),
        ];
        for (text, name) in cores {
            assert_eq!(
                bases(&format!("scalar S extends {text};\n")),
                [Some(core_type(name))],
                "{text}"
            );
        }
    });
    t.case(
            "宣言を指す名前は、`RefType`。`target` は、指す宣言の、`name` と同じ作りの名前",
            || {
                let got = ir("scalar G extends string;\nscalar G2 extends G;\nscalar G3 extends a.S;\nnamespace a {\n  scalar S extends string;\n  scalar T extends S;\n  scalar U extends G;\n  scalar V extends a.b.W;\n  namespace b { scalar W extends string; scalar X extends W; }\n}\n");
                let base = |namespace: &str, at: usize| scalars(&got, namespace)[at].base.clone();
                assert_eq!(base("", 1), Some(ref_type("G")));
                assert_eq!(base("", 2), Some(ref_type("a.S")));
                assert_eq!(base("a", 1), Some(ref_type("a.S")));
                assert_eq!(base("a", 2), Some(ref_type("G")));
                assert_eq!(base("a", 3), Some(ref_type("a.b.W")));
                assert_eq!(base("a.b", 1), Some(ref_type("a.b.W")));
            },
        );
    t.case("語彙の宣言を指す名前も、`RefType`", || {
        let got = analyzed(
            &[(PATH, "scalar S extends http.V;\n")],
            &[(HTTP, "namespace http { scalar V extends string; }\n")],
        );
        assert_eq!(got.diagnostics, []);
        assert_eq!(scalars(&got.program, "")[0].base, Some(ref_type("http.V")));
    });
    t.case(
            "`extends` の先に名前だけを書いた、指す宣言が一つに決まらない名前は、`$missing:scalar`",
            || {
                let content = "namespace n {\n  scalar S extends string;\n  model X { id: string; }\n  namespace X { scalar Y extends string; }\n}\nmodel M { id: string; }\nscalar A extends Nope;\nscalar B extends n.X.Y;\nscalar C extends M;\nscalar D extends n;\nscalar E extends n.S.x;\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [MISSING, AMBIGUOUS, REJECTED, REACH]);
                let found: Vec<Option<Type>> = scalars(&got.program, "")
                    .iter()
                    .map(|s| s.base.clone())
                    .collect();
                assert_eq!(found, vec![Some(ref_type(MISSING_SCALAR)); 5]);
            },
        );
    t.case(
            "名前だけでない型の式の中の、指す宣言が一つに決まらない名前は、`$missing:type`",
            || {
                assert_eq!(
                    bases("scalar A extends Nope[];\nscalar B extends list<Nope>;\nscalar C extends Nope?;\n"),
                    [
                        Some(array_type(ref_type(MISSING_TYPE))),
                        Some(array_type(ref_type(MISSING_TYPE))),
                        Some(optional_type(ref_type(MISSING_TYPE))),
                    ]
                );
            },
        );
    t.case(
            "名前だけでない型の式の中の名前: 型の式が受け付ける種類の宣言は、`RefType`。受け付けない種類は、診断がなくても、`$missing:type`",
            || {
                let content = "model M { id: string; }\nunion V { Ready: M; }\nexception E;\nfn f(): void;\nscalar A extends M[];\nscalar B extends V[];\nscalar C extends E[];\nscalar D extends f[];\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [BASE, BASE, BASE, BASE]);
                let found: Vec<Option<Type>> = scalars(&got.program, "")
                    .iter()
                    .map(|s| s.base.clone())
                    .collect();
                assert_eq!(
                    found,
                    [
                        Some(array_type(ref_type("M"))),
                        Some(array_type(ref_type("V"))),
                        Some(array_type(ref_type(MISSING_TYPE))),
                        Some(array_type(ref_type(MISSING_TYPE))),
                    ]
                );
            },
        );
    t.case(
        "頭に誤りのある宣言を指す名前は、`RES_REQ4` の診断がなくても、代わりに写す",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    "exception B(;\nscalar S extends B;\nscalar T extends B[];\n",
                )],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [SYN, BASE]);
            let found = scalars(&got.program, "");
            assert_eq!(found[0].base, Some(ref_type(MISSING_SCALAR)));
            assert_eq!(found[1].base, Some(array_type(ref_type(MISSING_TYPE))));
        },
    );
    t.case(
            "代わりは、宣言にならず、仕様の宣言の名前と重ならない",
            || {
                let content = "scalar missing extends string;\nmodel MissingScalar { id: string; }\nnamespace missing { scalar Scalar extends string; }\nscalar A extends missing;\nscalar B extends missing.Scalar;\nscalar C extends Nope;\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [MISSING]);
                let found = scalars(&got.program, "");
                assert_eq!(found[1].base, Some(ref_type("missing")));
                assert_eq!(found[2].base, Some(ref_type("missing.Scalar")));
                assert_eq!(found[3].base, Some(ref_type(MISSING_SCALAR)));
                let declared: Vec<&str> = got
                    .program
                    .namespaces
                    .iter()
                    .flat_map(|space| scalars(&got.program, &space.name))
                    .map(|s| s.name.as_str())
                    .collect();
                assert_eq!(declared, ["missing", "A", "B", "C", "missing.Scalar"]);
            },
        );
    t.case(
        "代わりの名前は、仕様に書けない: 書いた宣言は、構文の誤りで、IR に入らない",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    "scalar A extends $missing:scalar;\nscalar B extends string;\n",
                )],
                &[],
            );
            assert!(
                got.diagnostics.iter().all(|found| found.code == SYN),
                "{:?}",
                got.diagnostics
            );
            assert!(!got.diagnostics.is_empty());
            let names: Vec<&str> = scalars(&got.program, "")
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            assert_eq!(names, ["B"]);
        },
    );
    t.case("リテラルは、`LiteralType`", || {
            assert_eq!(
                bases("scalar A extends \"fixed\";\nscalar B extends 10;\nscalar C extends -3;\nscalar D extends 1.5;\nscalar E extends true;\nscalar F extends false;\nscalar Z extends \"\";\nscalar G extends \"a\\n\\t\\r\\\"\\\\\\u{3042}b\";\nscalar H extends \"\"\"\n    一行目\n  \n      二行目\\n\r\n    \"\"\";\n"),
                [
                    Some(string_literal("fixed")),
                    Some(literal_type(Literal::Int(IntLiteral { value: 10 }))),
                    Some(literal_type(Literal::Int(IntLiteral { value: -3 }))),
                    Some(literal_type(Literal::Float(FloatLiteral { value: 1.5 }))),
                    Some(literal_type(Literal::Boolean(BooleanLiteral { value: true }))),
                    Some(literal_type(Literal::Boolean(BooleanLiteral { value: false }))),
                    Some(string_literal("")),
                    Some(string_literal("a\n\t\r\"\\あb")),
                    Some(string_literal("一行目\n\n  二行目\n")),
                ]
            );
        });
    t.case("`T[]`、`list<T>` は、`ArrayType`。`T?`、`nullable<T>` は、`OptionalType`。`single<T>` は、`T`", || {
            let string = || core_type(CoreName::String);
            assert_eq!(
                bases("scalar S extends string;\nscalar A extends string[];\nscalar B extends list<S>;\nscalar C extends string?;\nscalar D extends nullable<S>;\nscalar E extends single<string>;\nscalar F extends string[]?;\nscalar G extends string?[];\nscalar H extends list<string[]>[];\nscalar I extends single<S>[];\n")[1..],
                [
                    Some(array_type(string())),
                    Some(array_type(ref_type("S"))),
                    Some(optional_type(string())),
                    Some(optional_type(ref_type("S"))),
                    Some(string()),
                    Some(optional_type(array_type(string()))),
                    Some(array_type(optional_type(string()))),
                    Some(array_type(array_type(array_type(string())))),
                    Some(array_type(ref_type("S"))),
                ]
            );
        });
    t.case("`OptionalType` は、重ねない", || {
            let once = || Some(optional_type(core_type(CoreName::String)));
            assert_eq!(
                bases("scalar A extends string??;\nscalar B extends nullable<string?>;\nscalar C extends nullable<string>?;\nscalar D extends nullable<nullable<string>>;\nscalar E extends single<string?>?;\n"),
                [once(), once(), once(), once(), once()]
            );
        });
    let s = || ref_type("S");
    t.case(
            "`on` の付いた型の式は、`CaseType`: `of` は、`on` の前の型の式。`cases` は、最後の要素を、書いた順に。形の中の型の式も",
            || {
                assert_eq!(
                    bases("scalar S extends string;\nclassify X of S { y; z; }\nscalar A extends S on X.y;\nscalar B extends S[] on X.z | X.y;\nscalar C extends list<S on X.y>?;\n")[1..],
                    [
                        Some(case_type("X", &["y"], s())),
                        Some(case_type("X", &["z", "y"], array_type(s()))),
                        Some(optional_type(array_type(case_type("X", &["y"], s())))),
                    ]
                );
            },
        );
    t.case(
            "`classify` は、最初のケースの、最後の要素の前までの名前が指す、値か op を対象にした classify の `name`。名前は、名前そのものと同じに探す",
            || {
                let got = ir("namespace a {\n  scalar S extends string;\n  fn find(): S?;\n  classify X of S { y; z; }\n  classify F of find { Hit; Miss; }\n  classify N of never { p; }\n  scalar A extends S on X.y;\n  scalar B extends S on F.Hit;\n  scalar C extends S on a.X.y;\n  scalar D extends S on N.p;\n}\nnamespace b { scalar E extends a.S on a.X.z | a.F.Hit; }\n");
                let s = || ref_type("a.S");
                let found: Vec<Option<Type>> =
                    scalars(&got, "a")[1..].iter().map(|scalar| scalar.base.clone()).collect();
                assert_eq!(
                    found,
                    [
                        Some(case_type("a.X", &["y"], s())),
                        Some(case_type("a.F", &["Hit"], s())),
                        Some(case_type("a.X", &["y"], s())),
                        Some(case_type("a.N", &["p"], s())),
                    ]
                );
                assert_eq!(scalars(&got, "b")[0].base, Some(case_type("a.X", &["z", "Hit"], s())));
            },
        );
    t.case(
            "`classify` が、代わり: 何も指さない名前、状態の分類、例外の分類、classify でない宣言、頭に誤りのある classify。決めるのは、最初のケースだけ。`cases` は、書いたまま",
            || {
                assert_eq!(
                    bases("scalar S extends string;\nstate rows: list<S>;\nexception Gone;\nclassify X of S { y; z; }\nclassify Rows of rows { Empty; Full; }\nclassify Failure of any exception { Soft: any exception as Gone; }\nclassify Broken of { q; }\nscalar A extends S on Nope.y;\nscalar B extends S on Rows.Full;\nscalar C extends S on Failure.Soft;\nscalar D extends S on S.y;\nscalar E extends S on Broken.q;\nscalar F extends S on Nope.a | X.y;\nscalar G extends S on X.y | Nope.a;\nscalar H extends S on X.nope | X.nope;\n")[1..],
                    [
                        Some(case_type(MISSING_CLASSIFY, &["y"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["Full"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["Soft"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["y"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["q"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["a", "y"], s())),
                        Some(case_type("X", &["y", "a"], s())),
                        Some(case_type("X", &["nope", "nope"], s())),
                    ]
                );
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、指すのは、先頭に書いたもの",
            || {
                assert_eq!(
                    bases("scalar S extends string;\nmodel X { }\nclassify X of S { y; }\nclassify Y of S { y; }\nmodel Y { }\nscalar A extends S on X.y;\nscalar B extends S on Y.y;\n")[1..],
                    [
                        Some(case_type(MISSING_CLASSIFY, &["y"], s())),
                        Some(case_type("Y", &["y"], s())),
                    ]
                );
            },
        );
    t.case("`TYPE_REQ9` の誤りのある `extends` の先も、同じに写す", || {
            let got = analyzed(
                &[(PATH, "scalar A extends B;\nscalar B extends A;\nambient scalar T extends string;\nscalar L extends string[];\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [BASE, BASE, BASE]);
            let found: Vec<Option<Type>> = scalars(&got.program, "")
                .iter()
                .map(|s| s.base.clone())
                .collect();
            assert_eq!(
                found,
                [
                    Some(ref_type("B")),
                    Some(ref_type("A")),
                    Some(core_type(CoreName::String)),
                    Some(array_type(core_type(CoreName::String))),
                ]
            );
        });
}
