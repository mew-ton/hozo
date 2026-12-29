use super::*;

pub(super) fn cases(t: &mut Suite) {
    // 仕様の宣言と、語彙の宣言。同じスコープに書くには、仕様が、語彙の名前空間のブロックを書く
    // ので、そのブロックの名前に、RES_REQ8 も出る（`Requirement.ANALYZER_REQ18`）。
    let http = (HTTP, "namespace http {\n  decorator get for state;\n  model Request { path: string; }\n}\nmodel Global { id: string; }\n");
    t.case(
        "語彙の宣言と、同じスコープの、同じ名前の、仕様の宣言は、仕様の宣言の名前",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  model Request { id: string; }\n}\n",
                )],
                &[http],
                &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 9, 7)],
            );
        },
    );
    t.case(
        "語彙の宣言と、宣言の種類が違っても、当たる",
        || {
            assert_with(
                &[(PATH, "namespace http {\n  fn get();\n}\n")],
                &[http],
                &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 6, 3)],
            );
        },
    );
    t.case(
        "語彙の、グローバルの宣言と、同じ名前の、グローバルの宣言",
        || {
            assert_with(
                &[(PATH, "state Global: int;\n")],
                &[http],
                &[spans(DUP, 1, 7, 6)],
            );
        },
    );
    t.case("語彙の宣言と、別のスコープの、同じ名前の宣言は、RES_REQ6 にならない", || {
            assert_with(
                &[(PATH, "model Request { id: string; }\nnamespace http.sub {\n  model Request { id: string; }\n}\nnamespace a {\n  model Global { id: string; }\n  fn get();\n}\n")],
                &[http],
                &[spans(CLAIM, 2, 11, 8)],
            );
        });
    t.case(
        "語彙の宣言と、名前の重ならない、同じスコープの宣言は、RES_REQ6 にならない",
        || {
            assert_with(
                &[(PATH, "namespace http {\n  model Mine { id: string; }\n}\n")],
                &[http],
                &[spans(CLAIM, 1, 11, 4)],
            );
        },
    );
    t.case(
        "語彙の宣言と、名前の重なる仕様の宣言が、二つあれば、どちらも",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  model Request { id: string; }\n  fn Request();\n}\n",
                )],
                &[http],
                &[
                    spans(CLAIM, 1, 11, 4),
                    spans(DUP, 2, 9, 7),
                    spans(DUP, 3, 6, 7),
                ],
            );
        },
    );
    t.case(
        "語彙の宣言と、名前の重なる仕様の宣言が、二つのファイルにあれば、どちらも",
        || {
            assert_with(
                &[
                    (
                        "spec/a.hozo",
                        "namespace http {\n  model Request { id: string; }\n}\n",
                    ),
                    ("spec/b.hozo", "namespace http {\n  fn Request();\n}\n"),
                ],
                &[http],
                &[
                    in_file(spans(CLAIM, 1, 11, 4), "spec/a.hozo"),
                    in_file(spans(DUP, 2, 9, 7), "spec/a.hozo"),
                    in_file(spans(CLAIM, 1, 11, 4), "spec/b.hozo"),
                    in_file(spans(DUP, 2, 6, 7), "spec/b.hozo"),
                ],
            );
        },
    );
    t.case(
        "仕様の宣言どうしの重なりは、語彙のファイルを渡しても、後の宣言だけ",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                )],
                &[http],
                &[spans(DUP, 3, 9, 1)],
            );
        },
    );
    t.case(
        "頭に誤りのある語彙の宣言も、名前が読めれば、仕様の宣言と当たる",
        || {
            assert_with(
                &[(PATH, "namespace web {\n  model Page { id: string; }\n}\n")],
                &[(WEB, "namespace web {\n  model Page extends { }\n}\n")],
                &[
                    in_file(spans(SYN, 2, 22, 1), WEB),
                    spans(CLAIM, 1, 11, 3),
                    spans(DUP, 2, 9, 4),
                ],
            );
        },
    );
    t.case(
        "語彙のファイルが二つあれば、どちらの宣言とも、比べる",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  fn get();\n}\nnamespace web {\n  fn Page();\n}\n",
                )],
                &[
                    http,
                    (WEB, "namespace web {\n  model Page { id: string; }\n}\n"),
                ],
                &[
                    spans(CLAIM, 1, 11, 4),
                    spans(DUP, 2, 6, 3),
                    spans(CLAIM, 4, 11, 3),
                    spans(DUP, 5, 6, 4),
                ],
            );
        },
    );
    t.case(
            "返す並びは、宣言の表の順: 渡したファイルの順、その中で、書いた順",
            || {
                let got = parse_with(
                    &[
                        (
                            "spec/z.hozo",
                            "namespace b {\n  model Y { id: string; }\n  model Y { id: string; }\n}\n",
                        ),
                        (
                            PATH,
                            "namespace b {\n  model Y { id: string; }\n}\nnamespace a {\n  model X { id: string; }\n}\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace a {\n  model X { id: string; }\n}\n",
                        ),
                    ],
                    &[],
                );
                let got: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| {
                        let line = d.range.as_ref().map_or(0, |range| range.start.line);
                        (d.code.as_str(), d.file.as_deref(), line)
                    })
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some("spec/z.hozo"), 3),
                        (DUP, Some(PATH), 2),
                        (DUP, Some("spec/b.hozo"), 2),
                    ]
                );
            },
        );
    t.case(
        "語彙の宣言と重なる宣言と、仕様の宣言どうしで重なる宣言を、宣言の表の順に返す",
        || {
            let got = parse_with(
                &[
                    (
                        "spec/z.hozo",
                        "namespace a {\n  model X { id: string; }\n}\n",
                    ),
                    ("spec/y.hozo", "namespace http {\n  fn get();\n}\n"),
                    (
                        "spec/x.hozo",
                        "namespace a {\n  model X { id: string; }\n}\n",
                    ),
                ],
                &[(HTTP, "namespace http {\n  decorator get for state;\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = got
                .iter()
                .filter(|d| d.code == DUP)
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                got,
                vec![(DUP, Some("spec/y.hozo")), (DUP, Some("spec/x.hozo"))]
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、後の宣言のファイル",
        || {
            let got = parse_with(&[(PATH, "model X { id: string; }\nfn X();\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, DUP);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}
