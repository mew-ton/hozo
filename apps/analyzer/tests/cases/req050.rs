//! `Requirement.ANALYZER_REQ50` のケース。

use super::*;

pub(super) fn analyzer_req50(t: &mut Suite) {
    type Lines = Vec<i64>;
    let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "値の分類: `S` は、対象の型",
                "classify A of M? { Has: M? as M; }\n  classify B of M { Other: M as N; }",
                vec![20],
            ),
            (
                "op の分類: `S` は、戻り値の型",
                "classify A of find { Hit: find as M; }\n  classify B of find { Hit: find as N; }",
                vec![20],
            ),
            (
                "状態の分類: `S` は、`X` の指す state の型",
                "classify A of token { In: token as string; }\n  classify B of token { In: token as int; }\n  classify C of p, token { A: p as M, token as string; B: p as string, token as M; }",
                vec![20, 21, 21],
            ),
            (
                "対象でない `X` でも、値の分類の `S` は、対象の型",
                "classify A of M { X: N as N; }",
                vec![19],
            ),
            (
                "`S` が代わり: 状態の分類の、state を指さない `X`。値を返さない `fn` が対象の、op の分類",
                "classify A of p, token { X: M as N; }\n  classify B of quiet { X: quiet as N; }",
                vec![],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`。`as else` と `as none` は、型を持たない",
                "classify A of never { X: M as N; }\n  classify B of any exception { X: any exception as Failed; }\n  classify C of M? { Has: M? as M; Rest: M? as else; }\n  classify D of M? { Has: M? as M; Gone: M? as none; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(lines_of(&classified(written), NARROWED), want);
        });
    }
    t.case(
        "位置は、`T` の型の式の、最初の字句。重さは error",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    &classified("classify C of M { Other: M as string[]; }"),
                )],
                &[],
            );
            let found: Vec<_> = got.iter().filter(|d| d.code == NARROWED).collect();
            assert_eq!(found.len(), 1, "{got:?}");
            let range = found[0].range.as_ref().expect("a range");
            assert_eq!(
                (range.start.line, range.start.col, range.end.col),
                (19, 33, 39)
            );
            assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
        },
    );
    t.case("語彙のファイルの classify も見る", || {
        let got = parse_with(
            &[],
            &[(
                PATH,
                "model M { }\nmodel N { }\nclassify C of M { Other: M as N; }\n",
            )],
        );
        assert_eq!(
            got.iter().filter(|d| d.code == NARROWED).count(),
            1,
            "{got:?}"
        );
    });
    t.case("並び: `CLS_REQ5` の後ろ、`CLS_REQ7` の前。一つの classify の中は、`CLS_REQ11` と合わせて、書いた順", || {
            let got = parse_with(
                &[(
                    PATH,
                    &classified("classify R of M { B; Rest: M as else; }\n  classify C of string { A: N as \"abc\", string as 1; B: string as \"x\"; }"),
                )],
                &[],
            );
            let codes: Vec<(&str, i64)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(
                codes,
                [(STRAY, 20), (UNDIVIDED, 20), (NARROWED, 20), (UNDIVIDED, 20), (REST, 19)]
            );
        });
}
