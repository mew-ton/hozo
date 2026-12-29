//! `Requirement.ANALYZER_REQ47` のケース。

use super::*;

pub(super) fn analyzer_req47(t: &mut Suite) {
    type Lines = Vec<i64>;
    let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "書ける classify: ない側、残りのアーム、同じ型の `presence` を二度、`boolean` の片方",
                "classify A of M? { Has: M? as M; Lacks: M? as else; }\n  classify B of find { Has: find as M; Lacks: find as else; }\n  classify D of token { In: token as string; Out: token as else; }\n  classify E of Page { R: Page as M; Rest: Page as else; }\n  classify F of Page { Rest: Page as else; R: Page as M; S: Page as N; }\n  classify G of M? { D1: M? as M; D2: M? as M; Rest: M? as else; }\n  classify H of find { D1: find as M; D2: find as M; Rest: find as else; }\n  classify I of boolean { Yes: boolean as true; Rest: boolean as else; }\n  classify L of boolean { No: boolean as false; Rest: boolean as else; }\n  classify J of boolean? { Yes: boolean? as true; No: boolean? as false; Rest: boolean? as else; }\n  classify K of p { R: p as M; Rest: p as else; }",
                vec![],
            ),
            (
                "対象の型の式が、二つ以上の、状態の分類",
                "classify C of token, other { A: token as string, other as string; B: token as else; }",
                vec![19],
            ),
            (
                "ほかのケースが、一つもない。残りのケースは、ほかのケースに数えない",
                "classify C of M? { Rest: M? as else; }\n  classify D of M? { R1: M? as else; R2: M? as else; }",
                vec![19, 20, 20],
            ),
            (
                "`as none` を書いたケースがある",
                "classify C of M? { Has: M? as M; Gone: M? as none; Rest: M? as else; }",
                vec![19],
            ),
            (
                "ほかのケースに、`as` を一つも持たないものがある",
                "classify C of M? { Has; Rest: M? as else; }\n  classify D of M? { Has: M? as M; Odd; Rest: M? as else; }",
                vec![19, 20],
            ),
            (
                "ほかのケースの `as T` に、`by` が `predicate` のものがある",
                "classify C of M? { A: M? as N; Rest: M? as else; }\n  classify D of M { A: M as M; Rest: M as else; }",
                vec![19, 20],
            ),
            (
                "ほかのケースの二つが、等しい型の `as T` を持つ: `variant` と、状態の分類の `presence`",
                "classify C of Page { A: Page as M; B: Page as M; Rest: Page as else; }\n  classify D of token { A: token as string; B: token as string; Rest: token as else; }",
                vec![19, 20],
            ),
            (
                "union の、どのアームの型も、ほかのケースが書いている",
                "classify C of Page { A: Page as M; B: Page as N; D: Page as O; Rest: Page as else; }\n  classify D of p { A: p as M; B: p as N; D: p as O; Rest: p as else; }",
                vec![19, 20],
            ),
            (
                "`boolean` の対象で、`true` と `false` を、どちらも書いている",
                "classify C of boolean { Y: boolean as true; N: boolean as false; Rest: boolean as else; }",
                vec![19],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`",
                "classify C of never { A: M as else; }\n  classify D of any exception { A: M as else; }",
                vec![],
            ),
            (
                "見ない classify: 対象の型か、`as T` の型が、代わりを含む",
                "classify C of Nope? { Rest: Nope? as else; }\n  classify D of M? { A: M? as Nope; Rest: M? as else; }\n  classify E of quiet { Rest: quiet as else; }\n  classify F of token, M { A: token as else; }",
                vec![],
            ),
            (
                "見ない classify: `as else` の型（残りの型）が、代わりを含む",
                "union U { A: Nope; }\n  classify C of U { Rest: U as else; }\n  classify D of token { Rest: M as else; }",
                vec![],
            ),
            (
                "二つ以上の行に当たっても、診断は一つ",
                "classify C of M? { Gone: M? as none; Rest: M? as else; }",
                vec![19],
            ),
            (
                "見ない classify: 対象を分けられないリテラルの型の `as T` を持つ",
                "classify C of string { A: string as \"abc\"; Rest: string as else; }\n  classify D of boolean { A: boolean as 1; Rest: boolean as else; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(lines_of(&classified(written), REST), want);
        });
    }
    t.case("位置は、`else`。重さは error", || {
        let got = parse_with(
            &[(PATH, &classified("classify C of M? { Rest: M? as else; }"))],
            &[],
        );
        let found: Vec<_> = got.iter().filter(|d| d.code == REST).collect();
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
            &[(
                PATH,
                "model M { }\nclassify C of M? { Rest: M? as else; }\n",
            )],
        );
        assert_eq!(got.iter().filter(|d| d.code == REST).count(), 1, "{got:?}");
    });
    t.case("診断の並び: `CLS_REQ5`、`CLS_REQ6`、`CLS_REQ11` の後ろ。一つの classify の中は、`CLS_REQ8` と合わせて、書いた順", || {
            let got = parse_with(
                &[(PATH, "model M { }\nmodel N { }\nclassify A of M { R: M as else; G: M as none; R2: M as else; }\nclassify B of M? { R: M? as else; X: N as N; }\n")],
                &[],
            );
            let found: Vec<(&str, i64)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(
                found,
                [(STRAY, 4), (NARROWED, 4), (REST, 3), (NONE_CASE, 3), (REST, 3), (REST, 4)]
            );
        });
}
