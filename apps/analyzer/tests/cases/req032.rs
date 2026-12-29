//! `Requirement.ANALYZER_REQ32` のケース。

use super::*;

pub(super) fn analyzer_req32(t: &mut Suite) {
    t.case(
            "キーの型が、`string` か、元を辿ると `string` に着く scalar なら、誤りでない",
            || {
                assert_diagnostics(
                    "scalar Key extends string;\nscalar Sub extends Key;\nnamespace n { scalar Far extends Sub; }\nmodel A { [k: string]: int; }\nmodel B { [k: Key]: int?; }\nmodel C { [k: n.Far]: int; }\n",
                    &[],
                );
            },
        );
    t.case(
            "`string` でない核の型、`string` に着かない scalar、scalar でない宣言、名前だけでない型の式は、TYPE_REQ11。位置は、キーの型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar Num extends int;\nscalar Sub extends Num;\nambient scalar Amb;\nmodel M { id: string; }\nmodel A { [k: int]: int; }\nmodel B { [k: Sub]: int; }\nmodel C { [k: Amb]: int; }\nmodel D { [k: M]: int; }\nmodel E { [k: string?]: int; }\nmodel F { [k: list<string>]: int; }\nmodel G { [k: \"a\"]: int; }\n",
                    &[
                        spans(KEY, 5, 15, 3),
                        spans(KEY, 6, 15, 3),
                        spans(KEY, 7, 15, 3),
                        spans(KEY, 8, 15, 1),
                        spans(KEY, 9, 15, 6),
                        spans(KEY, 10, 15, 4),
                        spans(KEY, 11, 15, 3),
                    ],
                );
            },
        );
    t.case(
            "辿った先が、循環か、名前だけでない型の式か、`ambient` の scalar なら、TYPE_REQ11",
            || {
                let got = parse_with(
                    &[(PATH, "scalar X1 extends X2;\nscalar X2 extends X1;\nscalar Y extends string[];\nscalar Y2 extends Y;\nambient scalar Amb extends string;\nmodel A { [k: X1]: int; }\nmodel B { [k: Y2]: int; }\nmodel C { [k: Amb]: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [BASE, BASE, BASE, KEY, KEY, KEY]);
            },
        );
    t.case(
            "キーの型か、辿った先が、代わりに写る名前なら、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar Z extends Nope;\nscalar Z2 extends Z;\nmodel A { [k: Gone]: int; }\nmodel B { [k: Z2]: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING]);
            },
        );
    t.case(
        "語彙のファイルの model も、見る。診断の並びは、model の継承の診断の後ろ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "model A { [k: int]: int; }\nmodel B { override x: never; }\n",
                )],
                &[(HTTP, "namespace http { model V { [k: int]: int; } }\n")],
            );
            let found: Vec<(&str, Option<&str>)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                found,
                [(INHERIT, Some(PATH)), (KEY, Some(PATH)), (KEY, Some(HTTP))]
            );
            assert_eq!(got[1].severity, Severity::Error);
            assert!(!got[1].message.is_empty());
        },
    );
}
