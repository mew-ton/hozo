//! `Requirement.ANALYZER_REQ48` のケース。

use super::*;

pub(super) fn analyzer_req48(t: &mut Suite) {
    type Lines = Vec<i64>;
    let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "書ける classify: 値か op の分類で、ほかのケースが、どれも `presence`",
                "classify A of M? { Has: M? as M; Gone: M? as none; }\n  classify B of find { Gone: find as none; Has: find as M; }\n  classify D of M? { D1: M? as M; D2: M? as M; Gone: M? as none; }",
                vec![],
            ),
            (
                "状態の分類",
                "classify C of token { In: token as string; Out: token as none; }",
                vec![19],
            ),
            (
                "対象の型が、`OptionalType` でなく、ほかのケースが、`presence` にならない",
                "classify C of M { Has: M as M; Gone: M as none; }",
                vec![19],
            ),
            (
                "ほかのケースが、一つもない。残りのケースと、`as none` のケースは、ほかのケースに数えない",
                "classify C of M? { Gone: M? as none; }\n  classify D of M? { Rest: M? as else; Gone: M? as none; }\n  classify E of M? { G1: M? as none; G2: M? as none; }",
                vec![19, 20, 21, 21],
            ),
            (
                "ほかのケースに、`as T` を持たないものか、`by` が `presence` でない `as T` がある",
                "classify C of M? { Has; Gone: M? as none; }\n  classify D of M? { A: M? as N; Gone: M? as none; }\n  classify E of boolean? { Y: boolean? as true; N: boolean? as false; Gone: boolean? as none; }",
                vec![19, 20, 21],
            ),
            (
                "残りのケースがあっても、ほかのケースが、どれも `presence` なら、書ける",
                "classify C of M? { Has: M? as M; Gone: M? as none; Rest: M? as else; }",
                vec![],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`、代わりを含む型、対象を分けられないリテラルの型",
                "classify C of never { A: M as none; }\n  classify D of any exception { A: M as none; }\n  classify E of quiet { Gone: quiet as none; }\n  classify F of M? { A: M? as Nope; Gone: M? as none; }\n  classify G of string? { A: string? as \"abc\"; Gone: string? as none; }\n  union V { A: M; B: Nope; }\n  classify H of V { A: V as M; Gone: V as none; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(lines_of(&classified(written), NONE_CASE), want);
        });
    }
    t.case("位置は、`none`。重さは error", || {
        let got = parse_with(
            &[(PATH, &classified("classify C of M? { Gone: M? as none; }"))],
            &[],
        );
        let found: Vec<_> = got.iter().filter(|d| d.code == NONE_CASE).collect();
        assert_eq!(found.len(), 1, "{got:?}");
        let range = found[0].range.as_ref().expect("a range");
        assert_eq!(
            (range.start.line, range.start.col, range.end.col),
            (19, 34, 38)
        );
        assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
    });
    t.case("語彙のファイルの classify も見る", || {
        let got = parse_with(
            &[],
            &[(PATH, "model M { }\nclassify C of M { Gone: M as none; }\n")],
        );
        assert_eq!(
            got.iter().filter(|d| d.code == NONE_CASE).count(),
            1,
            "{got:?}"
        );
    });
}
