//! `Requirement.ANALYZER_REQ29` のケース。

use super::*;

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
