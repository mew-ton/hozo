//! `Requirement.ANALYZER_REQ27` から `Requirement.ANALYZER_REQ29` までのケース。

use super::*;

pub(super) fn analyzer_req27(t: &mut Suite) {
    t.case(
        "ファイルのない入力: 版と、宣言のないグローバルだけを持つ",
        || {
            let got = analyzed(&[], &[]).program;
            assert_eq!(
                got,
                Program {
                    version: "0.43".to_string(),
                    namespaces: vec![Namespace {
                        name: String::new(),
                        description: None,
                        decls: vec![],
                    }],
                    binds: vec![],
                    projects: vec![],
                    vocabulary_owners: vec![],
                }
            );
        },
    );
    t.case(
        "名前空間の並び: グローバルが先頭。後ろは、名前の、前からの要素の並びが、最初に現れた順",
        || {
            let got = ir(
                "namespace b { }\nnamespace a.c { }\nnamespace a { }\nscalar S extends string;\n",
            );
            assert_eq!(spaces(&got), ["", "b", "a", "a.c"]);
        },
    );
    t.case(
        "ブロックに書いていない名前は、入らない",
        || {
            let got = ir("namespace b { }\nnamespace a.c.d { }\nnamespace a.c { }\n");
            assert_eq!(spaces(&got), ["", "b", "a.c", "a.c.d"]);
        },
    );
    t.case("入れ子のブロック: 外側が先", || {
        let got = ir("namespace a {\n  namespace b { }\n  namespace c.d { }\n}\nnamespace z { }\n");
        assert_eq!(spaces(&got), ["", "a", "a.b", "a.c.d", "z"]);
    });
    t.case(
            "同じ名前のブロックは、一つの名前空間になる",
            || {
                let got =
                    ir("namespace a { scalar X extends string; }\nnamespace b { }\nnamespace a { scalar Y extends string; }\n");
                assert_eq!(spaces(&got), ["", "a", "b"]);
                let names: Vec<&str> = scalars(&got, "a").iter().map(|s| s.name.as_str()).collect();
                assert_eq!(names, ["a.X", "a.Y"]);
            },
        );
    t.case(
            "ファイルの順: 仕様のファイルが、渡した順に先。語彙のファイルが、その後ろ",
            || {
                let got = analyzed(
                    &[
                        (
                            PATH,
                            "namespace s1 { scalar A extends string; }\nnamespace both { scalar B extends string; }\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace s2 { }\nnamespace both { scalar C extends string; }\nscalar G2 extends string;\n",
                        ),
                    ],
                    &[(
                        HTTP,
                        "namespace http { scalar V extends string; }\nscalar G3 extends string;\n",
                    )],
                );
                assert_eq!(got.diagnostics, []);
                let got = got.program;
                assert_eq!(spaces(&got), ["", "s1", "both", "s2", "http"]);
                let names = |namespace: &str| -> Vec<String> {
                    scalars(&got, namespace)
                        .iter()
                        .map(|s| s.name.clone())
                        .collect()
                };
                assert_eq!(names(""), ["G2", "G3"]);
                assert_eq!(names("both"), ["both.B", "both.C"]);
                assert_eq!(names("s2"), [] as [&str; 0]);
                assert_eq!(names("http"), ["http.V"]);
            },
        );
    t.case(
        "語彙のファイルだけにある名前空間も、入る",
        || {
            let got = analyzed(
                &[],
                &[(HTTP, "namespace http { scalar V extends string; }\n")],
            )
            .program;
            assert_eq!(spaces(&got), ["", "http"]);
            assert_eq!(scalars(&got, "http")[0].span.file, HTTP);
        },
    );
    t.case(
            "頭に誤りのある名前空間は、入らない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "namespace a. { scalar Z extends string; }\nnamespace b { scalar S extends string; }\n",
                    )],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [SYN]);
                assert_eq!(spaces(&got.program), ["", "b"]);
                assert!(scalars(&got.program, "").is_empty());
            },
        );
    t.case(
            "`decls` は、scalar と model と state と exception と union と op の宣言（`bind` は、入らない）。並びは、書いた順。その場で書いた model は、union のすぐ後ろ",
            || {
                let got = ir("model A { }\nscalar S extends string;\nexception E;\nunion Names { E; }\nstate all: A[];\nunion U { X: { x: int; }; Y: { y: int; }; }\nfn f(): void;\nbind all to f.*;\nmodel B { }\n");
                assert_eq!(decl_names(&got, ""), ["A", "S", "E", "Names", "all", "U", "U.X", "U.Y", "f", "B"]);
            },
        );
    t.case(
        "同じ名前の scalar の宣言は、どちらも入る",
        || {
            let got = analyzed(
                &[(PATH, "scalar D extends string;\nscalar D extends int;\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [DUP]);
            assert_eq!(
                bases("scalar D extends string;\nscalar D extends int;\n"),
                [
                    Some(core_type(CoreName::String)),
                    Some(core_type(CoreName::Int))
                ]
            );
        },
    );
    t.case(
        "`binds`、`projects`、`vocabularyOwners` は、空",
        || {
            let got = ir("namespace a {\n  scalar S extends string;\n}\n");
            assert!(got.binds.is_empty());
            assert!(got.projects.is_empty());
            assert!(got.vocabulary_owners.is_empty());
            assert_eq!(got.version, "0.43");
        },
    );
}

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

pub(super) fn analyzer_req29(t: &mut Suite) {
    t.case(
            "`ambient` でない scalar: 名前だけでない型の式は、TYPE_REQ9。位置は、型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar S extends string;\nclassify X of S { y; z; }\nscalar A extends \"fixed\";\nscalar B extends string[];\nscalar C extends S?;\nscalar D extends list<S>;\nscalar E extends S on X.y;\nscalar F extends 10;\nscalar G extends nullable<string>;\nscalar H extends single<string>;\n",
                    &[
                        spans(BASE, 3, 18, 7),
                        spans(BASE, 4, 18, 6),
                        spans(BASE, 5, 18, 1),
                        spans(BASE, 6, 18, 4),
                        spans(BASE, 7, 18, 1),
                        spans(BASE, 8, 18, 2),
                        spans(BASE, 9, 18, 8),
                        spans(BASE, 10, 18, 6),
                    ],
                );
            },
        );
    t.case("`ambient` でない scalar: `ambient` の scalar は、TYPE_REQ9", || {
            assert_diagnostics(
                "namespace a {\n  ambient scalar Element;\n  scalar Link extends Element;\n  scalar Far extends a.Element;\n}\n",
                &[spans(BASE, 3, 23, 7), spans(BASE, 4, 22, 9)],
            );
        });
    t.case(
            "`ambient` でない scalar: 核の型と、`ambient` でない scalar は、誤りでない",
            || {
                assert_diagnostics(
                    "scalar A extends string;\nscalar B extends A;\nscalar C extends B;\nscalar D extends string;\nscalar E extends datetime;\nnamespace n { scalar F extends A; scalar G extends n.F; }\n",
                    &[],
                );
            },
        );
    t.case(
        "`ambient` でない scalar の `extends unknown` は、この診断にせず、TYPE_REQ20",
        || {
            assert_diagnostics(
                "scalar U extends unknown;\n",
                &[spans("TYPE_REQ20", 1, 18, 7)],
            );
        },
    );
    t.case(
            "`ambient` の scalar: 名前だけでない型の式、核の型、`ambient` でない scalar は、TYPE_REQ9",
            || {
                assert_diagnostics(
                    "scalar Email extends string;\nambient scalar Text extends string;\nambient scalar Address extends Email;\nambient scalar Many extends Text[];\nambient scalar Any extends unknown;\nambient scalar Lit extends \"x\";\n",
                    &[
                        spans(BASE, 2, 29, 6),
                        spans(BASE, 3, 32, 5),
                        spans(BASE, 4, 29, 4),
                        spans(BASE, 5, 28, 7),
                        spans(BASE, 6, 28, 3),
                    ],
                );
            },
        );
    t.case("`ambient` の scalar: `ambient` の scalar と、`extends` のないものは、誤りでない", || {
            assert_diagnostics(
                "ambient scalar Node;\nambient scalar Element extends Node;\nambient scalar Button extends Element;\n",
                &[],
            );
        });
    t.case(
            "継承の循環: 辿っている途中の scalar に戻る `extends` を書いた宣言が、TYPE_REQ9。循環一つにつき、一つ",
            || {
                assert_diagnostics(
                    "scalar A extends B;\nscalar B extends A;\nscalar C extends C;\nscalar D1 extends D2;\nscalar D2 extends D3;\nscalar D3 extends D1;\nambient scalar Head extends Tail;\nambient scalar Tail extends Head;\n",
                    &[
                        spans(BASE, 2, 18, 1),
                        spans(BASE, 3, 18, 1),
                        spans(BASE, 6, 19, 2),
                        spans(BASE, 8, 29, 4),
                    ],
                );
            },
        );
    t.case(
            "継承の循環: 循環に入るだけの scalar が、循環の前にあっても、後ろにあっても、診断は、循環を閉じる宣言一つ",
            || {
                assert_diagnostics(
                    "scalar In extends L1;\nscalar L1 extends L2;\nscalar L2 extends L1;\nscalar After extends In;\n",
                    &[spans(BASE, 3, 19, 2)],
                );
                assert_diagnostics(
                    "scalar L2 extends L1;\nscalar L1 extends L2;\nscalar In extends L1;\n",
                    &[spans(BASE, 2, 19, 2)],
                );
            },
        );
    t.case(
        "継承の循環: 名前空間をまたぐ循環は、名前空間の並び（グローバルが先）の順に辿る",
        || {
            assert_diagnostics(
                "namespace a { scalar X extends Y; }\nscalar Y extends a.X;\n",
                &[spans(BASE, 1, 32, 1)],
            );
        },
    );
    t.case(
            "継承の循環: ファイルをまたいでも、名前空間の並び（グローバルが先）の順に辿る。診断の並びは、ファイルの順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { scalar X extends Y; scalar L extends string[]; }\n"),
                        ("spec/b.hozo", "\nscalar Y extends a.X;\n\nscalar K extends int?;\n"),
                    ],
                    &[],
                );
                let found: Vec<(Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        assert_eq!(d.code, BASE);
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (Some(PATH), 1, 32),
                        (Some(PATH), 1, 52),
                        (Some("spec/b.hozo"), 4, 18),
                    ]
                );
            },
        );
    t.case(
        "継承の循環: 名前だけでない `extends` の先は、辿らない",
        || {
            assert_diagnostics(
                "scalar A extends B;\nscalar B extends C[];\nscalar C extends A;\n",
                &[spans(BASE, 2, 18, 1)],
            );
        },
    );
    t.case(
        "`ambient` と、そうでない scalar の循環: 診断は、宣言一つにつき、一つ",
        || {
            assert_diagnostics(
                "scalar A extends B;\nambient scalar B extends A;\n",
                &[spans(BASE, 1, 18, 1), spans(BASE, 2, 26, 1)],
            );
        },
    );
    t.case(
            "名前だけを書いた `extends` の先が、代わりに写るなら、診断にしない",
            || {
                let content = "model M { id: string; }\nexception B(;\nscalar P extends Nope;\nscalar Q extends P;\nscalar R extends M;\nscalar S extends B;\nambient scalar T extends Nope;\n";
                let got = parse_with(&[(PATH, content)], &[]);
                assert_eq!(codes(&got), [SYN, MISSING, MISSING, REJECTED]);
            },
        );
    t.case(
        "同じ名前の宣言の、後ろのものは、名前の指す先にならない: 自分の名前を書いても、循環でない",
        || {
            let got = parse_with(
                &[(PATH, "scalar D extends string;\nscalar D extends D;\n")],
                &[],
            );
            assert_eq!(codes(&got), [DUP]);
        },
    );
    t.case(
        "語彙のファイルの scalar も、見る。ファイルは、宣言を書いたファイル",
        || {
            let got = parse_with(
                &[(PATH, "scalar S extends http.V;\n")],
                &[(
                    HTTP,
                    "namespace http {\n  scalar V extends string[];\n  ambient scalar W;\n}\n",
                )],
            );
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].code, BASE);
            assert_eq!(got[0].file.as_deref(), Some(HTTP));
            assert_eq!(
                got[0].range.as_ref().map(|r| (r.start.line, r.start.col)),
                Some((2, 20))
            );
        },
    );
    t.case(
            "診断の並びは、名前の誤りの後ろ。その中は、op `trees` と同じ順（ファイルの直下が先）",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a { scalar X extends string[]; }\nscalar Y extends int?;\nmodel M { n: Nope; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, BASE, BASE]);
                assert_eq!(got[1].range.as_ref().map(|r| r.start.line), Some(2));
                assert_eq!(got[2].range.as_ref().map(|r| r.start.line), Some(1));
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "scalar L extends string[];\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, BASE);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}
