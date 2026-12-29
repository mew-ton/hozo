//! `Requirement.ANALYZER_REQ42` のケース。

use super::*;

pub(super) fn analyzer_req42(t: &mut Suite) {
    t.case(
            "model への参照でない形: 位置は、形の型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nscalar S extends string;\nunion U { A: M; }\nexception A(id: string): M { return { id: id }; }\nexception B(id: string): S { return id; }\nexception C(id: string): M? { return none; }\nexception D(id: string): M[] { return []; }\nexception E: string { return \"x\"; }\nexception F: single<M> { return { id: \"x\" }; }\nexception G: U { return { id: \"x\" }; }\nexception H;\nexception I(id: string);\n",
                    &[
                        spans(SHAPED, 5, 26, 1),
                        spans(SHAPED, 6, 26, 1),
                        spans(SHAPED, 7, 26, 1),
                        spans(SHAPED, 8, 14, 6),
                        spans(SHAPED, 9, 14, 6),
                        spans(SHAPED, 10, 14, 1),
                    ],
                );
            },
        );
    t.case(
            "名前だけの型の式が、代わりに写るなら、診断にしない。名前だけでない型の式は、中の名前が見つからなくても、診断にする",
            || {
                let got = parse_with(
                    &[(PATH, "exception Other;\nexception X: Nope { return { }; }\nexception Y: Other { return { }; }\nexception Z: Nope2[] { return []; }\nexception W: single<Nope3> { return { }; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (MISSING, 2),
                        (MISSING, 4),
                        (MISSING, 5),
                        (REJECTED, 3),
                        (SHAPED, 4),
                        (SHAPED, 5),
                    ]
                );
            },
        );
    t.case(
            "`on` の付いた形は、名前だけでない。修飾した名前の形は、位置が、修飾した名前の全体",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nclassify K of M { A; B; }\nnamespace n { scalar S extends string; }\nexception X: M on K.A { return { }; }\nexception Y: n.S { return \"x\"; }\n")],
                    &[],
                );
                let found: Vec<(i64, i64, i64)> = got
                    .iter()
                    .filter(|d| d.code == SHAPED)
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (range.start.line, range.start.col, range.end.col)
                    })
                    .collect();
                assert_eq!(found, [(4, 14, 15), (5, 14, 17)]);
            },
        );
    t.case(
            "一つのファイルの中の、診断の並びは、ファイルの直下の宣言、名前空間の中の宣言の順",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a { exception P: string { return \"x\"; } }\nexception Q: int { return 1; }\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(found, [2, 1]);
            },
        );
    t.case("同じ名前の宣言が、いくつもあれば、形の名前の指す宣言は、先頭に書いたもの", || {
            let got = parse_with(
                &[(PATH, "union M { A: int; }\nmodel M { }\nexception X: M { return { }; }\nmodel N { }\nunion N { A: int; }\nexception Y: N { return { }; }\n")],
                &[],
            );
            let found: Vec<(&str, i64)> = got
                .iter()
                .filter(|d| d.code == SHAPED)
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(found, [(SHAPED, 3)]);
        });
    t.case(
            "語彙のファイルの exception も、見る。診断の並びは、値を作れない宣言の診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[(PATH, "exception A: string { return \"x\"; }\nmodel Loop { me: Loop; }\nexception B: int { return 1; }\n")],
                    &[(HTTP, "namespace http { exception V: string { return \"x\"; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (FINITE, Some(PATH), 2),
                        (SHAPED, Some(PATH), 1),
                        (SHAPED, Some(PATH), 3),
                        (SHAPED, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "仕様のファイルが、いくつもあれば、診断の並びは、渡した順",
        || {
            let got = parse_with(
                &[
                    (
                        PATH,
                        "namespace a { exception P: string { return \"x\"; } }\n",
                    ),
                    ("spec/b.hozo", "exception Q: int { return 1; }\n"),
                ],
                &[],
            );
            let found: Vec<Option<&str>> = got.iter().map(|d| d.file.as_deref()).collect();
            assert_eq!(found, [Some(PATH), Some("spec/b.hozo")]);
        },
    );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "exception A: string { return \"x\"; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, SHAPED);
            assert!(!got[0].message.is_empty());
        },
    );
}
