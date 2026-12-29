//! `Requirement.ANALYZER_REQ46` のケース。

use super::*;

pub(super) fn analyzer_req46(t: &mut Suite) {
    // `CLS_REQ5` の診断の、行と、始まりの桁と、長さ
    fn found(content: &str) -> Vec<(i64, i64, i64)> {
        parse_with(&[(PATH, content)], &[])
            .iter()
            .filter(|d| d.code == STRAY)
            .map(|d| {
                let range = d.range.as_ref().expect("a range");
                (
                    range.start.line,
                    range.start.col,
                    range.end.col - range.start.col,
                )
            })
            .collect()
    }
    type Spots = Vec<(i64, i64, i64)>;
    let cases: Vec<(&str, &str, Spots)> = vec![
            (
                "値の分類: `X` を写した型が、対象の型と等しくなければ、診断。位置は、`X` の最初の字句",
                "classify C of M? { A: M as M; B: M? as M; D: nullable<M> as M; E: find as M; F: list<M> as M; }",
                vec![(19, 25, 1), (19, 69, 4), (19, 83, 4)],
            ),
            (
                "op の分類: `X` が、名前だけで、その op を指さなければ、診断",
                "classify C of find { A: find as M; B: quiet as M; D: M? as M; E: a.find as M; F: find? as M; }",
                vec![(19, 41, 5), (19, 56, 1), (19, 84, 4)],
            ),
            (
                "状態の分類: `X` が、名前だけで、対象の state のどれかを指さなければ、診断",
                "classify C of token, p { A: token as string, p as M; B: other as string; D: string? as string; E: a.p as M; F: token? as string; }",
                vec![(19, 59, 5), (19, 79, 6), (19, 114, 5)],
            ),
            (
                "`X` を写した型と、対象の型の等しさは、`CaseType` の `cases` の順によらない",
                "classify K of M { P; Q; }\n  classify C of M on K.P | K.Q { A: M on K.Q | K.P as M on K.P; B: M on K.P as M on K.P; }",
                vec![(20, 68, 1)],
            ),
            (
                "`as else` と `as none` の `X` も、見る",
                "classify C of find { A: find as M; B: quiet as else; }\n  classify D of M? { A: M? as M; B: M as none; }",
                vec![(19, 41, 5), (20, 37, 1)],
            ),
            (
                "同じケースの、前の、対象である `X` と、同じ対象なら、診断。別のケースは、数えない",
                "classify C of find { A: find as M, find as M, find as else; B: find as M; }\n  classify D of M? { A: M? as M, nullable<M> as none; }",
                vec![(19, 38, 4), (19, 49, 4), (20, 34, 8)],
            ),
            (
                "状態の分類では、同じ state を指す `X` が、同じ対象",
                "classify C of token, p { A: token as string, p as M, token as else, a.p as M; }",
                vec![(19, 56, 5), (19, 71, 3)],
            ),
            (
                "対象でない `X` は、前の `X` に数えない",
                "classify C of find { A: quiet as M, find as M; }",
                vec![(19, 27, 5)],
            ),
            (
                "指す宣言が一つに決まらない名前の `X` は、診断にせず、前の `X` にも数えない",
                "classify C of find { A: Nope as M, find as M; }\n  classify D of M? { A: Nope? as M, nullable<Nope> as M; }\n  classify E of token { A: Nope as string; }",
                vec![],
            ),
            (
                "対象の型が、代わりを含む値の分類の `X` は、診断にしない",
                "classify C of Nope? { A: M as M; }\n  classify D of Failed { A: M as M; }",
                vec![],
            ),
            (
                "対象の state に、代わりのある状態の分類の `X` は、診断にしない",
                "classify C of carts, M { A: M as M, find as M; }",
                vec![],
            ),
            (
                "名前空間を指す名前と、宣言の先を辿る名前の `X` は、対象でない",
                "classify C of carts { A: M.id as M, b as M; }\n  classify D of M? { A: M.id as M; }",
                vec![(19, 28, 4), (19, 39, 1), (20, 25, 4)],
            ),
            (
                "対象が `never` か `any exception` の classify の `X` は、見ない",
                "classify C of never { A: M as M; }\n  classify D of any exception { A: M as M; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(found(&classified(written)), want);
        });
    }
    t.case("頭に誤りのある宣言を指す名前の `X` は、診断にしない", || {
            assert_eq!(
                found("state ok: single<string>;\nstate broken single<string>;\nclassify C of ok { A: broken as string; }\n"),
                []
            );
        });
    t.case("診断の並びは、対象の fn の診断の後ろで、宣言の順、書いた順。重さは error で、メッセージを持つ", || {
            let got = parse_with(
                &[(PATH, "fn run();\nmodel M { }\nnamespace a { classify P of M { A: string as M; } }\nclassify A of run { X: M as M, string as M; }\n")],
                &[],
            );
            let found: Vec<(&str, i64, i64)> = got
                .iter()
                .map(|d| {
                    let start = &d.range.as_ref().expect("a range").start;
                    (d.code.as_str(), start.line, start.col)
                })
                .collect();
            assert_eq!(
                found,
                [(VALUELESS, 4, 15), (STRAY, 4, 24), (STRAY, 4, 32), (STRAY, 3, 36)]
            );
            assert!(got.iter().all(|d| d.severity == Severity::Error && !d.message.is_empty()));
        });
}
