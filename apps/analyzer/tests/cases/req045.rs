//! `Requirement.ANALYZER_REQ45` のケース。

use super::*;

pub(super) fn analyzer_req45(t: &mut Suite) {
    t.case("戻り値を書かない fn、戻り値が `void`、`never` の fn を対象にした classify: 位置は、対象の名前", || {
            assert_diagnostics(
                "exception E;\nfn run();\nfn run2(): void;\nfn fail(): never throws E;\nfn find(): string;\nnamespace b { fn quiet(); }\nclassify A1 of run { X; }\nclassify A2 of run2 { X; }\nclassify A3 of fail { X; }\nclassify A4 of b.quiet { X; }\nclassify A5 of find { X; }\n",
                &[
                    spans(VALUELESS, 7, 16, 3),
                    spans(VALUELESS, 8, 16, 4),
                    spans(VALUELESS, 9, 16, 4),
                    spans(VALUELESS, 10, 16, 7),
                ],
            );
        });
    t.case("fn を、名前だけで、一つ書いた対象だけを見る", || {
            let got = parse_with(
                &[(PATH, "state s: single<string>;\nfn run();\nread fn peek(): void reads s;\nclassify A of run, s { X; }\nclassify B of run? { X; }\nclassify D of peek { X; }\n")],
                &[],
            );
            assert!(got.iter().all(|d| d.code != "SYN_REQ3"), "{got:?}");
            assert!(got.iter().all(|d| d.code != VALUELESS), "{got:?}");
        });
    t.case(
        "頭に誤りのある fn を指す対象は、診断にしない",
        || {
            let got = parse_with(
                &[(PATH, "fn broken(: ;\nclassify A of broken { X; }\n")],
                &[],
            );
            assert!(got.iter().any(|d| d.code == "SYN_REQ3"), "{got:?}");
            assert!(got.iter().all(|d| d.code != VALUELESS), "{got:?}");
        },
    );
    t.case("同じ名前の宣言が、いくつもあれば、名前の指す宣言は、先頭に書いたもの", || {
            let got = parse_with(
                &[(PATH, "fn f(): string;\nfn f();\nfn g();\nfn g(): string;\nclassify A of f { X; }\nclassify B of g { X; }\n")],
                &[],
            );
            let lines: Vec<i64> = got
                .iter()
                .filter(|d| d.code == VALUELESS)
                .map(|d| d.range.as_ref().expect("a range").start.line)
                .collect();
            assert_eq!(lines, [6]);
        });
    t.case(
        "診断の並びは、対象の診断の後ろ。重さは error で、メッセージを持つ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "fn run();\nmodel M { }\nclassify A of run { X; }\nclassify B of M, M { X; }\n",
                )],
                &[],
            );
            assert_eq!(codes(&got), [SUBJECT, SUBJECT, VALUELESS]);
            assert_eq!(got[2].severity, Severity::Error);
            assert!(!got[2].message.is_empty());
        },
    );
}
