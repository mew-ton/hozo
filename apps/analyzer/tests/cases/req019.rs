//! `Requirement.ANALYZER_REQ19` のケース。

use super::*;

pub(super) fn analyzer_req19(t: &mut Suite) {
    t.case(
        "大文字と小文字だけが違う名前の、後の宣言の名前に、診断一つ",
        || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model order { x: int; }\n}\n",
                &[spans(ALIKE, 3, 9, 5)],
            );
        },
    );
    t.case("_ だけが違う名前", || {
        assert_diagnostics(
            "namespace a {\n  fn get_user();\n  fn getUser();\n}\n",
            &[spans(ALIKE, 3, 6, 7)],
        );
    });
    t.case("似た名前のない仕様に、診断はない", || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model OrderItem { x: int; }\n  fn place();\n}\n",
                &[],
            );
        });
    t.case(
            "組の違う宣言は、比べない: 型の位置に書く名前と、呼ぶ、付ける、読む名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  fn order();\n  exception Gone;\n  state gone: int;\n}\n",
                    &[],
                );
            },
        );
    t.case(
            "同じ組なら、宣言の種類が違っても、比べる",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  exception ORDER;\n  state users: list<string>;\n  fn Users();\n  decorator u_sers for state;\n}\n",
                    &[
                        spans(ALIKE, 3, 13, 5),
                        spans(ALIKE, 5, 6, 5),
                        spans(ALIKE, 6, 13, 6),
                    ],
                );
            },
        );
    t.case(
            "別のスコープの、似た名前に、診断はない",
            || {
                assert_diagnostics(
                    "model ORDER { x: int; }\nnamespace a {\n  model Order { x: int; }\n  namespace sub {\n    model order { x: int; }\n  }\n}\nnamespace b {\n  model Order_ { x: int; }\n}\n",
                    &[],
                );
            },
        );
    t.case("グローバルの、似た名前", || {
        assert_diagnostics(
            "decorator gMark for state;\ndecorator g_mark for state;\n",
            &[spans(ALIKE, 2, 11, 6)],
        );
    });
    t.case(
            "二つに分けて書いた、同じ名前空間の宣言は、一つのスコープ",
            || {
                assert_diagnostics(
                    "namespace a.b {\n  model Order { x: int; }\n}\nnamespace a {\n  namespace b {\n    model order { x: int; }\n  }\n}\n",
                    &[spans(ALIKE, 6, 11, 5)],
                );
            },
        );
    t.case(
        "二つのファイルの、似た名前は、後のファイルの宣言",
        || {
            assert_files(
                &[
                    (
                        "spec/z.hozo",
                        "namespace a {\n  model Order { x: int; }\n}\n",
                    ),
                    (PATH, "namespace a {\n\n  model order { x: int; }\n}\n"),
                ],
                &[spans(ALIKE, 3, 9, 5)],
            );
        },
    );
    t.case("三つあれば、二つ目と、三つ目", || {
        assert_diagnostics(
            "namespace a {\n  fn a_b();\n  fn aB();\n  fn AB();\n}\n",
            &[spans(ALIKE, 3, 6, 2), spans(ALIKE, 4, 6, 2)],
        );
    });
    t.case(
        "同じ名前の宣言は、RES_REQ6 だけ: RES_REQ11 を、重ねない",
        || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model Order { y: int; }\n}\n",
                &[spans(DUP, 3, 9, 5)],
            );
        },
    );
    t.case(
            "同じ名前の、前の宣言がある宣言は、似た名前の、前の宣言もあっても、RES_REQ6 だけ",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  model order { x: int; }\n  model order { y: int; }\n}\n",
                    &[spans(ALIKE, 3, 9, 5), spans(DUP, 4, 9, 5)],
                );
            },
        );
    t.case(
        "RES_REQ6 になった宣言も、比べる相手になる",
        || {
            // fn Order は、model Order と同じ名前で RES_REQ6。fn ORDER は、fn Order と、似た名前。
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  fn Order();\n  fn ORDER();\n}\n",
                &[spans(DUP, 3, 6, 5), spans(ALIKE, 4, 6, 5)],
            );
        },
    );
    let marks = (
        WEB,
        "decorator gMark for state;\nnamespace web {\n  model Page { x: int; }\n}\n",
    );
    t.case(
        "語彙の宣言と、似た名前の、仕様の宣言は、仕様の宣言の名前",
        || {
            assert_with(
                &[(PATH, "\ndecorator g_mark for state;\n")],
                &[marks],
                &[spans(ALIKE, 2, 11, 6)],
            );
        },
    );
    t.case(
        "語彙の宣言と、似た名前の、仕様の宣言は、ファイルの、最初の宣言でも、当たる",
        || {
            assert_with(
                &[(PATH, "namespace web {\n  exception page;\n}\n")],
                &[marks],
                &[spans(CLAIM, 1, 11, 3), spans(ALIKE, 2, 13, 4)],
            );
        },
    );
    t.case(
        "語彙の宣言と、組の違う、似た名前の、仕様の宣言に、診断はない",
        || {
            assert_with(&[(PATH, "model g_mark { x: int; }\n")], &[marks], &[]);
        },
    );
    t.case(
        "語彙の宣言と同じ名前の宣言が、同じ仕様にあっても、似た名前の宣言は、診断になる",
        || {
            assert_with(
                &[(
                    PATH,
                    "model gMark { x: int; }\ndecorator g_mark for state;\n",
                )],
                &[marks],
                &[spans(DUP, 1, 7, 5), spans(ALIKE, 2, 11, 6)],
            );
        },
    );
    t.case(
        "語彙の宣言どうしの、似た名前は、後の語彙の宣言の名前。仕様の宣言とは、比べない",
        || {
            assert_with(
                &[(PATH, "decorator G_MARK for state;\n")],
                &[marks, (HTTP, "\ndecorator gmark for state;\n")],
                &[
                    in_file(spans(ALIKE, 2, 11, 5), HTTP),
                    spans(ALIKE, 1, 11, 6),
                ],
            );
        },
    );
    t.case(
        "一つの語彙のファイルの中の、似た名前は、後の宣言",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  fn get();\n  decorator GET for state;\n}\n",
                )],
                &[in_file(spans(ALIKE, 3, 13, 3), HTTP)],
            );
        },
    );
    t.case(
        "語彙の宣言どうしの、同じ名前は、NS_REQ3 だけ: RES_REQ11 を、重ねない",
        || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  fn get();\n  fn get();\n}\n")],
                &[in_file(spans(VOC, 3, 6, 3), HTTP)],
            );
        },
    );
    t.case(
            "返す並びは、問いごとに、仕様、語彙の順: 同じ名前、語彙の同じ名前、核の名前、似た名前",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model list { x: int; }\nmodel A { x: int; }\nmodel a { x: int; }\nmodel A { y: int; }\n",
                    )],
                    &[(
                        HTTP,
                        "namespace http {\n  model time { x: int; }\n  fn b();\n  fn B();\n  fn b();\n}\n",
                    )],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some(PATH)),
                        (VOC, Some(HTTP)),
                        (CORE, Some(PATH)),
                        (CORE, Some(HTTP)),
                        (ALIKE, Some(PATH)),
                        (ALIKE, Some(HTTP)),
                    ]
                );
            },
        );
    t.case(
            "畳んで比べる: 大文字を小文字にし、すべての _ を除く",
            || {
                assert_diagnostics(
                    "namespace a {\n  fn __a__B_();\n  fn ab();\n  fn a_1B2();\n  fn a1b2();\n  fn _();\n  fn __();\n}\n",
                    &[
                        spans(ALIKE, 3, 6, 2),
                        spans(ALIKE, 5, 6, 4),
                        spans(ALIKE, 7, 6, 2),
                    ],
                );
            },
        );
    t.case(
        "前後と間の _ だけが違う、三つ目の名前",
        || {
            assert_diagnostics(
                "namespace a {\n  fn get_user();\n  fn getUser();\n  fn _get__user_();\n}\n",
                &[spans(ALIKE, 3, 6, 7), spans(ALIKE, 4, 6, 11)],
            );
        },
    );
    t.case(
            "型の位置に書く名前の組: model、scalar、union、exception、classify",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  scalar Email extends string;\n  union Result { Failed: Order; }\n  exception Gone;\n  classify Size of Order { Small; }\n  exception ORDER;\n  model e_mail { x: int; }\n  model result_ { x: int; }\n  scalar gone extends string;\n  exception SIZE;\n}\n",
                    &[
                        spans(ALIKE, 7, 13, 5),
                        spans(ALIKE, 8, 9, 6),
                        spans(ALIKE, 9, 9, 7),
                        spans(ALIKE, 10, 10, 4),
                        spans(ALIKE, 11, 13, 4),
                    ],
                );
            },
        );
    t.case(
            "呼ぶ、付ける、読む名前の組: state、ambient、fn、read fn、effect fn、decorator",
            || {
                assert_diagnostics(
                    "namespace a {\n  model User { x: int; }\n  state users: list<User>;\n  ambient label: string;\n  fn ping();\n  read fn all(): User[] reads users;\n  effect fn add(user: User): effects users.post;\n  decorator mark for model;\n  decorator Users for state;\n  fn LABEL();\n  state p_ing: int;\n  ambient A_LL: int;\n  decorator a_d_d for state;\n  fn MARK();\n}\n",
                    &[
                        spans(ALIKE, 9, 13, 5),
                        spans(ALIKE, 10, 6, 5),
                        spans(ALIKE, 11, 9, 5),
                        spans(ALIKE, 12, 11, 4),
                        spans(ALIKE, 13, 13, 5),
                        spans(ALIKE, 14, 6, 4),
                    ],
                );
            },
        );
    t.case(
        "語彙に、同じ名前の宣言と、似た名前の宣言があれば、仕様の宣言は、RES_REQ6 だけ",
        || {
            assert_with(
                &[(PATH, "namespace a {\n  model X { y: int; }\n}\n")],
                &[(
                    HTTP,
                    "namespace a {\n  model X { x: int; }\n  model x { x: int; }\n}\n",
                )],
                &[
                    in_file(spans(ALIKE, 3, 9, 1), HTTP),
                    spans(CLAIM, 1, 11, 1),
                    spans(DUP, 2, 9, 1),
                ],
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、宣言のファイル",
        || {
            let got = parse_with(&[(PATH, "fn gMark();\nfn g_mark();\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, ALIKE);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}
