//! `Requirement.ANALYZER_REQ17` のケース。

use super::*;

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
