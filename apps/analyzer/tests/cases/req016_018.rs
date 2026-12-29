//! `Requirement.ANALYZER_REQ16` から `Requirement.ANALYZER_REQ18` までのケース。

use super::*;

pub(super) fn analyzer_req16(t: &mut Suite) {
    let first = (
        HTTP,
        "namespace http {\n  decorator get for state;\n  model Request { path: string; }\n}\n",
    );
    let second = (WEB, "namespace http {\n\n  fn get();\n}\n");
    t.case(
        "二つの語彙のファイルの、同じスコープの、同じ名前の宣言は、後のファイルの宣言の名前",
        || {
            assert_with(&[], &[first, second], &[in_file(spans(VOC, 3, 6, 3), WEB)]);
        },
    );
    t.case(
        "宣言の順は、渡した語彙のファイルの順",
        || {
            assert_with(
                &[],
                &[second, first],
                &[in_file(spans(VOC, 2, 13, 3), HTTP)],
            );
        },
    );
    t.case("一つの語彙のファイルの中の、同じ名前の宣言は、後の宣言", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model Request { path: string; }\n  exception Request;\n}\n")],
                &[in_file(spans(VOC, 3, 13, 7), HTTP)],
            );
        });
    t.case("三つ目の宣言も、当たる", || {
        assert_with(
            &[],
            &[
                first,
                second,
                (
                    "hozo:plugin/x/spec/x.hozo",
                    "namespace http {\n  state get: int;\n}\n",
                ),
            ],
            &[
                in_file(spans(VOC, 3, 6, 3), WEB),
                in_file(spans(VOC, 2, 9, 3), "hozo:plugin/x/spec/x.hozo"),
            ],
        );
    });
    t.case("グローバルの、同じ名前の宣言", || {
        assert_with(
            &[],
            &[
                (HTTP, "decorator mark for exception;\n"),
                (WEB, "model mark { x: int; }\n"),
            ],
            &[in_file(spans(VOC, 1, 7, 4), WEB)],
        );
    });
    t.case("別のスコープの、同じ名前の宣言に、診断はない", || {
            assert_with(
                &[],
                &[
                    first,
                    (WEB, "namespace web {\n  fn get();\n}\nnamespace http.sub {\n  fn get();\n}\nfn get();\n"),
                ],
                &[],
            );
        });
    t.case(
            "入れ子で書いた名前空間と、「.」でつないで書いた名前空間は、一つのスコープ",
            || {
                assert_with(
                    &[],
                    &[
                        (HTTP, "namespace browser {\n  namespace page {\n    model Route { path: string; }\n  }\n}\n"),
                        (WEB, "namespace browser.page {\n  fn Route();\n}\n"),
                    ],
                    &[in_file(spans(VOC, 2, 6, 5), WEB)],
                );
            },
        );
    t.case("bind は、表に入らない", || {
        assert_with(
            &[],
            &[(
                HTTP,
                "namespace http {\n  state orders: int;\n  bind orders to store.*;\n}\n",
            )],
            &[],
        );
    });
    t.case(
        "頭に誤りのある語彙の宣言も、名前が読めれば、当たる",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  model X extends { }\n  model X { id: string; }\n}\n",
                )],
                &[
                    in_file(spans(SYN, 2, 19, 1), HTTP),
                    in_file(spans(VOC, 3, 9, 1), HTTP),
                ],
            );
        },
    );
    t.case(
            "仕様の宣言と重なる語彙の宣言は、NS_REQ3 にならない: 診断は、仕様のブロックの RES_REQ8 と、仕様の宣言の RES_REQ6",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  fn get();\n}\n")],
                    &[first],
                    &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 6, 3)],
                );
            },
        );
    t.case(
            "語彙どうしで重なる名前を、仕様も宣言すれば、語彙の後の宣言に NS_REQ3、仕様の宣言に RES_REQ6 が、一つずつ",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  model get { id: string; }\n}\n")],
                    &[first, second],
                    &[
                        in_file(spans(VOC, 3, 6, 3), WEB),
                        spans(CLAIM, 1, 11, 4),
                        spans(DUP, 2, 9, 3),
                    ],
                );
            },
        );
    t.case(
        "仕様の宣言どうしの重なりは、NS_REQ3 にならない",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                )],
                &[first],
                &[spans(DUP, 3, 9, 1)],
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、後の宣言の語彙のファイル",
        || {
            let got = parse_with(&[], &[first, second]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, VOC);
            assert_eq!(got[0].file.as_deref(), Some(WEB));
            assert!(!got[0].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req17(t: &mut Suite) {
    t.case("誤りのない語彙のファイルに、診断はない", || {
            assert_with(
                &[],
                &[(HTTP, "/** 語彙 */\nnamespace http {\n  @repeatable\n  export decorator get(path: string) for state;\n  export exception BadRequest(message: string?);\n}\n")],
                &[],
            );
        });
    t.case(
        "語彙のファイルの、順序の誤りは、SYN_REQ3。ファイルは、渡したパス",
        || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model Request extends { }\n}\n")],
                &[in_file(spans(SYN, 2, 25, 1), HTTP)],
            );
        },
    );
    t.case("語彙のファイルの、読めない文字", || {
        assert_with(
            &[],
            &[(HTTP, "namespace http {\n  model $ { }\n}\n")],
            &[in_file(spans(SYN, 2, 9, 1), HTTP)],
        );
    });
    t.case("語彙のファイルの、範囲を超えるリテラル", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  effect fn add(n: 9223372036854775808): effects users.post;\n}\n")],
                &[in_file(spans(LIT, 2, 20, 19), HTTP)],
            );
        });
    t.case(
        "語彙のファイルの、名前空間の頭の誤り",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace a.namespace {\n  model X { id: string; }\n}\n",
                )],
                &[in_file(spans(SYN, 1, 11, 11), HTTP)],
            );
        },
    );
    t.case(
        "語彙のファイルの、本体の中の要素の誤り",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  model X { first second: int; }\n}\n",
                )],
                &[in_file(spans(SYN, 2, 19, 6), HTTP)],
            );
        },
    );
    t.case(
        "語彙のファイルごとに、そのファイルの診断",
        || {
            assert_with(
                &[(PATH, "model A extends { }\n")],
                &[
                    (HTTP, "namespace http {\n  model B extends { }\n}\n"),
                    (WEB, "scalar S int;\n"),
                ],
                &[
                    in_file(spans(SYN, 2, 19, 1), HTTP),
                    in_file(spans(SYN, 1, 10, 3), WEB),
                    spans(SYN, 1, 17, 1),
                ],
            );
        },
    );
    t.case(
        "返す並びは、仕様の構文の誤り、語彙の構文の誤り、名前の誤り（問いごとに、仕様、語彙の順）",
        || {
            let got = parse_with(
                &[(PATH, "model list extends { }\nmodel list { x: int; }\n")],
                &[
                    (HTTP, "namespace http {\n  model time extends { }\n}\n"),
                    (WEB, "namespace http {\n  model time { x: int; }\n}\n"),
                ],
            );
            let got: Vec<(&str, Option<&str>)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                got,
                vec![
                    (SYN, Some(PATH)),
                    (SYN, Some(HTTP)),
                    (DUP, Some(PATH)),
                    (VOC, Some(WEB)),
                    (CORE, Some(PATH)),
                    (CORE, Some(PATH)),
                    (CORE, Some(HTTP)),
                    (CORE, Some(WEB)),
                ]
            );
        },
    );
}

pub(super) fn analyzer_req18(t: &mut Suite) {
    let http = (
        HTTP,
        "namespace http {\n  model Request { path: string; }\n}\n",
    );
    let auth = (WEB, "namespace acme.auth { }\n");
    t.case(
        "語彙の名前空間と同じ名前の、仕様のブロックは、ブロックの名前に、診断一つ",
        || {
            assert_with(
                &[(PATH, "namespace http {\n  fn f();\n}\n")],
                &[http],
                &[spans(CLAIM, 1, 11, 4)],
            );
        },
    );
    t.case(
        "語彙の名前空間の下の、仕様のブロック: 位置は、書いた名前の字句",
        || {
            assert_with(
                &[(PATH, "\nnamespace  http.sub.deep {\n  fn f();\n}\n")],
                &[http],
                &[spans(CLAIM, 2, 12, 13)],
            );
        },
    );
    t.case(
        "語彙のファイルがなければ、診断はない",
        || {
            assert_with(&[(PATH, "namespace http {\n  fn f();\n}\n")], &[], &[]);
        },
    );
    t.case(
            "語彙の名前空間でも、その下でもないブロックに、診断はない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace app { }\nnamespace httpx { }\nnamespace app.http { }\nnamespace app {\n  namespace http { }\n}\n",
                    )],
                    &[http],
                    &[],
                );
            },
        );
    t.case(
        "語彙の名前空間の、上のブロックと、要素の文字の前が同じだけのブロックに、診断はない",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace acme { }\nnamespace acme.authx { }\nnamespace acme.other { }\n",
                )],
                &[auth],
                &[],
            );
        },
    );
    t.case(
            "語彙の名前空間と、要素の並びの、途中や、後ろが同じだけのブロックに、診断はない",
            || {
                assert_with(
                    &[(PATH, "namespace x.acme.auth { }\nnamespace auth { }\nnamespace x {\n  namespace acme.auth { }\n}\n")],
                    &[auth],
                    &[],
                );
            },
        );
    t.case(
        "名前空間のないファイルに、診断はない",
        || {
            assert_with(&[(PATH, "model M { x: int; }\nfn f();\n")], &[http], &[]);
            assert_with(&[(PATH, "")], &[http], &[]);
        },
    );
    t.case("中身が空のブロックも、診断になる", || {
        assert_with(
            &[(PATH, "namespace http { }\n")],
            &[http],
            &[spans(CLAIM, 1, 11, 4)],
        );
    });
    t.case(
        "語彙の、中身が空のブロックの名前も、語彙の名前空間",
        || {
            assert_with(
                &[(PATH, "namespace acme.auth.x {\n  fn f();\n}\n")],
                &[auth],
                &[spans(CLAIM, 1, 11, 11)],
            );
        },
    );
    t.case(
        "語彙の、入れ子のブロックの名前も、語彙の名前空間",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace outer.inner { }\nnamespace outer.other { }\nnamespace outer { }\n",
                )],
                &[(WEB, "namespace outer {\n  namespace inner { }\n}\n")],
                &[
                    spans(CLAIM, 1, 11, 11),
                    spans(CLAIM, 2, 11, 11),
                    spans(CLAIM, 3, 11, 5),
                ],
            );
        },
    );
    t.case(
            "診断は、いちばん外側のブロックだけ: 中のブロックには、重ねない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  namespace sub {\n    namespace deep { }\n  }\n  namespace other { }\n}\n",
                    )],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4)],
                );
            },
        );
    t.case(
            "外側のブロックが、語彙の名前空間でなければ、中のブロックに、診断: 位置は、中のブロックに書いた名前",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace acme {\n  fn f();\n  namespace auth {\n    namespace x { }\n  }\n}\n",
                    )],
                    &[auth],
                    &[spans(CLAIM, 3, 13, 4)],
                );
            },
        );
    t.case(
            "外側のブロックの中に、「.」でつないだ名前のブロック: 名前は、外側の名前につないだもの。位置は、中のブロックに書いた名前",
            || {
                assert_with(
                    &[(PATH, "namespace acme {\n  namespace auth.x { }\n}\n")],
                    &[auth],
                    &[spans(CLAIM, 2, 13, 6)],
                );
            },
        );
    t.case(
        "同じ名前のブロックが、二つあれば、ブロックごとに、一つ",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  fn f();\n}\nnamespace http {\n  fn g();\n}\n",
                )],
                &[http],
                &[spans(CLAIM, 1, 11, 4), spans(CLAIM, 4, 11, 4)],
            );
        },
    );
    t.case(
        "二つの仕様のファイルのブロックは、それぞれのファイルに、診断",
        || {
            assert_with(
                &[
                    ("spec/z.hozo", "namespace http.z { }\n"),
                    (PATH, "\nnamespace http { }\n"),
                ],
                &[http],
                &[
                    spans(CLAIM, 2, 11, 4),
                    in_file(spans(CLAIM, 1, 11, 6), "spec/z.hozo"),
                ],
            );
        },
    );
    t.case(
        "診断は、ブロックごとに、一つ: 中の宣言の数に、よらない",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  fn f();\n  fn g();\n  model M { x: int; }\n}\n",
                )],
                &[http],
                &[spans(CLAIM, 1, 11, 4)],
            );
        },
    );
    t.case(
            "中の宣言は、宣言の表に入る: 語彙の宣言と、同じ名前なら RES_REQ6、似た名前なら RES_REQ11 も出る",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  exception Request;\n  model request { x: int; }\n}\n",
                    )],
                    &[http],
                    &[
                        spans(CLAIM, 1, 11, 4),
                        spans(DUP, 2, 13, 7),
                        spans(ALIKE, 3, 9, 7),
                    ],
                );
            },
        );
    t.case(
            "語彙のファイルのブロックは、診断にならない: 二つの語彙のファイルが、同じ名前空間を書いても",
            || {
                assert_with(
                    &[],
                    &[http, (WEB, "namespace http {\n  fn get();\n}\nnamespace http.sub { }\n")],
                    &[],
                );
            },
        );
    t.case(
        "頭に違反のある、仕様のブロックは、頭の違反だけ",
        || {
            assert_with(
                &[(PATH, "export namespace http {\n  fn f();\n}\n")],
                &[http],
                &[anywhere(SYN)],
            );
        },
    );
    t.case(
        "頭に違反のある、仕様のブロックの中のブロックも、頭の違反だけ",
        || {
            assert_with(
                &[(PATH, "export namespace c {\n  namespace inner { }\n}\n")],
                &[(WEB, "namespace c.inner { }\nnamespace inner { }\n")],
                &[spans(SYN, 1, 1, 6)],
            );
        },
    );
    t.case(
        "対の「}」のない、仕様のブロックは、ファイルの終わりの違反だけ",
        || {
            assert_with(
                &[(PATH, "namespace http {\n  fn f();\n")],
                &[http],
                &[spans(SYN, 3, 1, 0)],
            );
        },
    );
    t.case(
        "対の「}」のない、仕様のブロックの中のブロックも、ファイルの終わりの違反だけ",
        || {
            assert_with(
                &[(PATH, "namespace acme {\n  fn f();\n  namespace auth { }\n")],
                &[auth],
                &[spans(SYN, 4, 1, 0)],
            );
        },
    );
    t.case(
        "頭に違反のある、語彙のブロックの名前は、語彙の名前空間にならない",
        || {
            assert_with(
                &[(PATH, "namespace web {\n  fn f();\n}\n")],
                &[(WEB, "export namespace web {\n  fn get();\n}\n")],
                &[in_file(anywhere(SYN), WEB)],
            );
        },
    );
    t.case(
            "返す並びは、名前の誤りの問いの順: 同じ名前、語彙の同じ名前、核の名前、語彙の名前空間、似た名前",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "namespace http {\n  exception Request;\n  model request { x: int; }\n  model list { x: int; }\n}\n",
                    )],
                    &[http, (WEB, "namespace http {\n  fn Request();\n}\n")],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some(PATH)),
                        (VOC, Some(WEB)),
                        (CORE, Some(PATH)),
                        (CLAIM, Some(PATH)),
                        (ALIKE, Some(PATH)),
                    ]
                );
            },
        );
    t.case(
        "返す並びは、渡した仕様のファイルの順、ファイルの中は、ブロックの始まりの順",
        || {
            let got = parse_with(
                &[
                    ("spec/z.hozo", "namespace http.z {\n  namespace in { }\n}\n"),
                    (PATH, "namespace app { }\nnamespace acme.auth { }\n"),
                    ("spec/b.hozo", "namespace http.z { }\nnamespace http { }\n"),
                ],
                &[
                    (HTTP, "namespace http {\n  fn get();\n}\n"),
                    (WEB, "namespace acme.auth {\n  fn login();\n}\n"),
                ],
            );
            let got: Vec<(&str, Option<&str>, i64)> = got
                .iter()
                .map(|d| {
                    (
                        d.code.as_str(),
                        d.file.as_deref(),
                        d.range.as_ref().map_or(0, |range| range.start.line),
                    )
                })
                .collect();
            assert_eq!(
                got,
                vec![
                    (CLAIM, Some("spec/z.hozo"), 1),
                    (CLAIM, Some(PATH), 2),
                    (CLAIM, Some("spec/b.hozo"), 1),
                    (CLAIM, Some("spec/b.hozo"), 2),
                ]
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、ブロックのファイル",
        || {
            let got = parse_with(
                &[(PATH, "namespace http { }\n")],
                &[(HTTP, "namespace http {\n  fn get();\n}\n")],
            );
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, CLAIM);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}
