//! `Requirement.ANALYZER_REQ16` のケース。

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
