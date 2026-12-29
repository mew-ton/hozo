//! `Requirement.ANALYZER_REQ6` のケース。

use super::*;

pub(super) fn analyzer_req6(t: &mut Suite) {
    for name in CORE_NAMES {
        t.case(&format!("model {name}"), || {
            let content = format!("namespace a {{\n  model {name} {{ x: int; }}\n}}\n");
            let len = i64::try_from(name.len()).unwrap();
            assert_diagnostics(&content, &[spans(CORE, 2, 9, len)]);
        });
    }
    t.case("型と分類の宣言の、五つの種類", || {
            assert_diagnostics(
                "namespace a {\n  model time { at: string; }\n  scalar date extends string;\n  union list { One: P; Two: Q; }\n  exception void;\n  classify nullable of U {\n    One: U as P;\n  }\n}\n",
                &[
                    spans(CORE, 2, 9, 4),
                    spans(CORE, 3, 10, 4),
                    spans(CORE, 4, 9, 4),
                    spans(MISSING, 4, 21, 1),
                    spans(MISSING, 4, 29, 1),
                    spans(CORE, 5, 13, 4),
                    spans(CORE, 6, 12, 8),
                    spans(MISSING, 6, 24, 1),
                    spans(MISSING, 7, 10, 1),
                    spans(MISSING, 7, 15, 1),
                ],
            );
        });
    t.case("ambient の scalar も、型の宣言", || {
        assert_diagnostics(
            "namespace a {\n  ambient scalar duration;\n  ambient unknown: int;\n}\n",
            &[spans(CORE, 2, 18, 8)],
        );
    });
    t.case("ほかの種類の宣言と、名前空間の名前に、診断はない", || {
            assert_diagnostics(
                "namespace a {\n  state items: int;\n  state single: int;\n  fn string(int: int): string;\n  fn void(): void;\n  read fn list(): int reads items;\n  decorator date for model;\n}\nnamespace a.time {\n}\n",
                &[],
            );
        });
    t.case(
        "核の型と形の名前でない名前に、診断はない",
        || {
            assert_diagnostics(
                "namespace a {\n  model String { x: int; }\n  model integer { x: int; }\n}\n",
                &[],
            );
        },
    );
    t.case("グローバルでも、同じ", || {
        assert_diagnostics("model string { text: int; }\n", &[spans(CORE, 1, 7, 6)]);
    });
    t.case(
        "ファイルごとに、そのファイルの診断",
        || {
            assert_files(
                &[
                    ("spec/a.hozo", "model string { text: int; }\n"),
                    (
                        "spec/b.hozo",
                        "namespace b {\n  scalar int extends float;\n}\n",
                    ),
                ],
                &[
                    in_file(spans(CORE, 1, 7, 6), "spec/a.hozo"),
                    in_file(spans(CORE, 2, 10, 3), "spec/b.hozo"),
                ],
            );
        },
    );
    t.case(
        "頭に構文の誤りのある宣言も、名前が読めれば、当たる",
        || {
            assert_diagnostics(
                "model time extends { }\n",
                &[spans(CORE, 1, 7, 4), spans(SYN, 1, 20, 1)],
            );
        },
    );
    t.case(
        "同じ名前の宣言にも当たれば、両方の診断",
        || {
            assert_diagnostics(
                "model int { x: string; }\nmodel int { y: string; }\n",
                &[
                    spans(CORE, 1, 7, 3),
                    spans(DUP, 2, 7, 3),
                    spans(CORE, 2, 7, 3),
                ],
            );
        },
    );
    t.case(
        "修飾に誤りのある宣言も、名前が読めれば、当たる",
        || {
            assert_diagnostics(
                "export export model int { x: string; }\n",
                &[spans(SYN, 1, 8, 6), spans(CORE, 1, 21, 3)],
            );
        },
    );
    t.case("本体に誤りのある宣言も、当たる", || {
        assert_diagnostics(
            "union list { B C: M; }\n",
            &[spans(CORE, 1, 7, 4), on_line(SYN, 1)],
        );
    });
    t.case(
        "名前の後ろに誤りのある classify も、当たる",
        || {
            assert_diagnostics(
                "classify time M { A; }\n",
                &[spans(CORE, 1, 10, 4), spans(SYN, 1, 15, 1)],
            );
        },
    );
    t.case("語彙の宣言にも、当たる。ファイルは、語彙のファイル", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model list { x: string; }\n  decorator string for model;\n}\n")],
                &[in_file(spans(CORE, 2, 9, 4), HTTP)],
            );
        });
    t.case(
        "仕様の宣言と、語彙の宣言の、どちらにも当たれば、両方",
        || {
            assert_with(
                &[(PATH, "scalar date extends string;\n")],
                &[(HTTP, "namespace http {\n  exception time;\n}\n")],
                &[in_file(spans(CORE, 2, 13, 4), HTTP), spans(CORE, 1, 8, 4)],
            );
        },
    );
    t.case(
        "ほかの種類の宣言に、診断はない: effect",
        || {
            assert_diagnostics(
                "state items: int;\neffect fn time(): effects items.post;\n",
                &[],
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、宣言のファイル",
        || {
            let got = parse_with(&[(PATH, "model time { at: string; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, CORE);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}
