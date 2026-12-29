//! `Requirement.ANALYZER_REQ36` のケース。

use super::*;

pub(super) fn analyzer_req36(t: &mut Suite) {
    t.case(
            "前のアームと、種類も値も等しいリテラルの型: 位置は、後ろのアームの、型の式の最初の字句。後ろのアームそれぞれが、診断",
            || {
                assert_diagnostics(
                    "union Severity {\n  Error: \"error\";\n  Fatal: \"error\";\n}\nunion Count { Zero: 0; None: 0; Also: 0; }\nunion Flag { On: true; Yes: true; }\nunion Ratio { Half: 0.5; Same: 0.50; }\nunion Gap { A: 1; B: 2; C: 1; }\n",
                    &[
                        spans(LITERAL, 3, 10, 7),
                        spans(LITERAL, 5, 30, 1),
                        spans(LITERAL, 5, 39, 1),
                        spans(LITERAL, 6, 29, 4),
                        spans(LITERAL, 7, 32, 4),
                        spans(LITERAL, 8, 28, 1),
                    ],
                );
            },
        );
    t.case(
            "値か、種類が違えば、誤りでない: 整数の `1` と、小数の `1.0` は、種類が違う。リテラルでない型は、比べない",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nunion Mixed { One: 1; OneAndZero: 1.0; Text: \"1\"; Yes: true; No: false; }\nunion Page { Ready: M; Stale: M; Raw: string; Text: string; }\n",
                    &[],
                );
            },
        );
    t.case(
            "`?` や `[]`、`on` の付いた型の式は、比べない",
            || {
                assert_diagnostics(
                    "classify C of string { X; Y; }\nunion L { A: \"x\"; B: \"x\"?; C: \"x\"?; D: \"x\"[]; E: \"x\"[]; F: \"x\" on C.X; G: \"x\" on C.X; }\n",
                    &[],
                );
            },
        );
    t.case(
        "比べるのは、読んだ値: 書き方が違っても、値が等しければ、誤り",
        || {
            assert_diagnostics(
                "union E {\n  A: \"a\";\n  B: \"\\u{61}\";\n}\n",
                &[spans(LITERAL, 3, 6, 8)],
            );
        },
    );
    t.case(
        "名前だけのメンバーが混ざった union のアームも、比べる。別の union のアームとは、比べない",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "exception E;\nunion Mixed { A: 1; E; B: 1; }\nunion Other { C: 1; }\n",
                )],
                &[],
            );
            assert_eq!(codes(&got), [MEMBER, LITERAL]);
        },
    );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "union L { X: 1; Y: 1; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, LITERAL);
            assert!(!got[0].message.is_empty());
        },
    );
}
