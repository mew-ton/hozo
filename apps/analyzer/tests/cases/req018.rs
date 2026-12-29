//! `Requirement.ANALYZER_REQ18` のケース。

use super::*;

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
