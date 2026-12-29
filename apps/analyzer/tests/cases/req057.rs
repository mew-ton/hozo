//! `Requirement.ANALYZER_REQ57` のケース。

use super::*;

pub(super) fn analyzer_req57(t: &mut Suite) {
    t.case(
            "状態の分類のケースでない名前: 位置は、その名前。`any` は、見ない",
            || {
                assert_diagnostics(
                    "state carts: list<string>;\nstate orders: list<string>;\nclassify Checkout of carts, orders { Shopping; Ordered; }\neffect fn a(): effects Checkout as Browsing, Shopping -> Ordered;\neffect fn b(): effects Checkout as Shopping -> Ordered, Paid;\neffect fn c(): effects Checkout as Empty -> any;\neffect fn fine(): effects Checkout as any -> Shopping, Ordered;\n",
                    &[
                        spans(TRANSITION, 4, 36, 8),
                        spans(TRANSITION, 5, 57, 4),
                        spans(TRANSITION, 6, 36, 5),
                    ],
                );
            },
        );
    t.case(
            "state のケースは、形で決まる: `list` は `Empty` と `HasItems`、`nullable` は `None` と `Some`。状態の分類のケースは、state の遷移に書けない",
            || {
                assert_diagnostics(
                    "state carts: list<string>;\nstate token: nullable<string>;\nclassify Session of token { Anonymous; LoggedIn; }\neffect fn a(): effects carts as None -> Empty;\neffect fn b(): effects token as Empty -> HasItems;\neffect fn c(): effects token as Anonymous -> Some;\neffect fn fine(): effects carts as Empty -> HasItems;\neffect fn fine2(): effects token as None, Some -> None;\n",
                    &[
                        spans(TRANSITION, 4, 33, 4),
                        spans(TRANSITION, 5, 33, 5),
                        spans(TRANSITION, 5, 42, 8),
                        spans(TRANSITION, 6, 33, 9),
                    ],
                );
            },
        );
    t.case(
            "`single` の state: 位置は、`X`。`A` と `B` は、見ない",
            || {
                assert_diagnostics(
                    "namespace a {\n  state title: single<string>;\n  effect fn x(): effects title as any -> any;\n  effect fn y(): effects a.title as Nope, Nope -> Nope;\n}\n",
                    &[spans(TRANSITION, 3, 26, 5), spans(TRANSITION, 4, 26, 7)],
                );
            },
        );
    t.case(
            "前に書いた名前を、もう一度書いた: 後ろに書いた名前ごとに。前と後に同じ名前は、誤りでない。ケースでない名前を二度書けば、どちらも、ケースでない誤り",
            || {
                let got = parse_with(
                    &[(PATH, "state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn a(): effects C as A, A, A -> B;\neffect fn b(): effects carts as any -> Empty, HasItems, Empty;\neffect fn c(): effects C as Nope, Nope -> A;\neffect fn fine(): effects C as A, B -> B, A;\n")],
                    &[],
                );
                let found: Vec<(&str, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (d.code.as_str(), range.start.line, range.start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (TRANSITION, 3, 32),
                        (TRANSITION, 3, 35),
                        (TRANSITION, 4, 57),
                        (TRANSITION, 5, 29),
                        (TRANSITION, 5, 35),
                    ]
                );
            },
        );
    t.case(
            "`of` が、代わりの宛先と、型が、代わりの state を指す宛先と、組み込みの効果は、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nstate s: list<M>;\nclassify K of M { A; B; }\neffect fn a(): effects K as Nope -> Nope;\neffect fn b(): effects Gone as Nope -> Nope;\neffect fn c(m: M): effects s.post;\nstate lost: Nope;\neffect fn d(): effects lost as Nope -> any;\n")],
                    &[],
                );
                assert!(got.iter().all(|d| d.code != TRANSITION));
            },
        );
    t.case(
            "同じ名前の分類か state が、いくつもあれば、ケースは、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "state s: list<string>;\nclassify C of s { A; }\nclassify C of s { B; }\neffect fn a(): effects C as A -> B;\nstate s: nullable<string>;\neffect fn b(): effects s as Empty -> None;\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == TRANSITION)
                    .map(|d| d.range.as_ref().expect("a range").start.col)
                    .collect();
                assert_eq!(found, [34, 38]);
            },
        );
    t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、`ANALYZER_REQ54` の診断の後ろ。一つの効果の中は、`A` の名前、`B` の名前の順",
            || {
                let got = parse_with(
                    &[(PATH, "state s: list<string>;\neffect fn a(): effects s as X -> Y;\nread fn r(): void reads s;\neffect fn b(): effects s as Z -> Empty;\n")],
                    &[(HTTP, "state t: single<string>;\neffect fn z(): effects t as any -> any;\n")],
                );
                let found: Vec<(&str, &str, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (
                            d.code.as_str(),
                            d.file.as_deref().unwrap_or(""),
                            range.start.line,
                            range.start.col,
                        )
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (RESULT, PATH, 3, 14),
                        (TRANSITION, PATH, 2, 29),
                        (TRANSITION, PATH, 2, 34),
                        (TRANSITION, PATH, 4, 29),
                        (TRANSITION, HTTP, 2, 24),
                    ]
                );
            },
        );
}
