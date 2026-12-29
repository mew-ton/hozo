//! `Requirement.ANALYZER_REQ35` のケース。

use super::*;

pub(super) fn analyzer_req35(t: &mut Suite) {
    t.case(
            "同じ名前のアームが、前にあるアーム: 位置は、そのアームの名前。後ろのアームそれぞれが、診断",
            || {
                assert_diagnostics(
                    "union Dup {\n  Ready: string;\n  Ready: int;\n  Other: int;\n  Ready: { x: int; };\n}\n",
                    &[spans(MEMBER, 3, 3, 5), spans(MEMBER, 5, 3, 5)],
                );
            },
        );
    t.case(
            "アームと、名前だけのメンバーが、混ざる union: 位置は、union の名前。名前だけのメンバーが、自分を指しても、循環にしない",
            || {
                assert_diagnostics(
                    "exception E;\nunion Mixed {\n  Ready: string;\n  E;\n  Mixed;\n}\n",
                    &[spans(MEMBER, 2, 7, 5)],
                );
            },
        );
    t.case(
            "名前だけの union の、メンバーを辿った先に、例外と効果の、両方がある: 位置は、union の名前",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion Mix { E; e; }\nunion ExcOnly { E; }\nunion Deep { ExcOnly; e; }\nunion Fine { ExcOnly; E; }\nunion Effs { e; e; }\nunion Empty { }\n",
                    &[spans(MEMBER, 5, 7, 3), spans(MEMBER, 7, 7, 4)],
                );
            },
        );
    t.case(
            "メンバーを辿ると、自分に戻るメンバー: 循環の中の union それぞれが、診断。位置は、そのメンバーの名前。循環の外の union は、誤りでない",
            || {
                assert_diagnostics(
                    "exception E;\nunion A { B; E; }\nunion B { A; }\nunion Self { Self; }\nunion Out { A; }\nnamespace n {\n  union C1 { C2; }\n  union C2 { n.C3; }\n  union C3 { C1; E; }\n}\n",
                    &[
                        spans(MEMBER, 2, 11, 1),
                        spans(MEMBER, 3, 11, 1),
                        spans(MEMBER, 4, 14, 4),
                        spans(MEMBER, 7, 14, 2),
                        spans(MEMBER, 8, 14, 4),
                        spans(MEMBER, 9, 14, 2),
                    ],
                );
            },
        );
    t.case(
            "循環を辿っても、例外と効果は、数える",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion A { B; E; }\nunion B { A; e; }\nunion Out { A; }\n",
                    &[
                        spans(MEMBER, 5, 7, 1),
                        spans(MEMBER, 5, 11, 1),
                        spans(MEMBER, 6, 7, 1),
                        spans(MEMBER, 6, 11, 1),
                        spans(MEMBER, 7, 7, 3),
                    ],
                );
            },
        );
    t.case(
            "一つの union の中は、アームの名前、union の名前、メンバーの名前の順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion U { A: string; E; A: int; }\nunion\n  Loop { Loop; E; e; }\n")],
                    &[],
                );
                let found: Vec<(i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (start.line, start.col)
                    })
                    .collect();
                assert_eq!(codes(&got), [MEMBER, MEMBER, MEMBER, MEMBER]);
                assert_eq!(found, [(5, 25), (5, 7), (7, 3), (7, 10)]);
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、メンバーが指すのは、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion U { E; }\nunion U { e; }\nunion V { U; e; }\nunion W { U; E; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [DUP, MEMBER]);
                assert_eq!(got[1].range.as_ref().expect("a range").start.line, 7);
            },
        );
    t.case(
            "指す宣言が決まらないメンバーと、例外でも、効果でも、名前だけの union でもない宣言を指すメンバーは、辿らず、例外にも、効果にも、数えない",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion Arms { A: string; }\nunion Gone { Nope; e; }\nunion Rejected { Arms; M; E; }\nunion Both { Nope; E; e; }\nunion Armed { A: string; Back; }\nunion Back { Armed; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING, REJECTED, REJECTED, REJECTED, MEMBER, MEMBER]);
                let members: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == MEMBER)
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(members, [8, 9]);
            },
        );
    t.case(
            "語彙のファイルの union も、見る。診断の並びは、足したフィールドの診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { union X { A: string; A: int; } }\nmodel B { id: int; }\nmodel D extends B { id: int; }\nunion U { A: string; A: int; }\nunion L { X: 1; Y: 1; }\n"),
                        ("spec/b.hozo", "union W { A: string; A: int; }\n"),
                    ],
                    &[(HTTP, "namespace http { union V { A: string; A: int; } union K { X: 1; Y: 1; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (ADDED, Some(PATH), 3),
                        (MEMBER, Some(PATH), 4),
                        (MEMBER, Some(PATH), 1),
                        (MEMBER, Some("spec/b.hozo"), 1),
                        (MEMBER, Some(HTTP), 1),
                        (LITERAL, Some(PATH), 5),
                        (LITERAL, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "union U { A: string; A: int; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, MEMBER);
            assert!(!got[0].message.is_empty());
        },
    );
}
